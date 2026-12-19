//! Orquestador de la separación de stems: lanza el worker Python
//! (`worker/mgh_worker.py`) como proceso hijo, traduce su protocolo JSON por
//! stdout, actualiza el estado del trabajo y guarda los stems en la biblioteca.

use crate::{stem_kind_order, Library, StemInfo};
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct StemConfig {
    /// Intérprete Python con `worker/requirements.txt` instalado (p. ej. worker/.venv/bin/python).
    pub python: PathBuf,
    /// Ruta a `worker/mgh_worker.py`.
    pub script: PathBuf,
    /// Carpeta donde el worker descarga/guarda los modelos.
    pub models_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StemJobStatus {
    pub status: String,
    pub pct: f32,
    pub stage: String,
    pub error: Option<String>,
    pub model_id: Option<String>,
    pub stems: Vec<StemInfo>,
}

struct JobRuntime {
    status: String,
    pct: f32,
    stage: String,
    error: Option<String>,
    model_id: Option<String>,
}

type Jobs = Arc<Mutex<HashMap<String, JobRuntime>>>;
type Children = Arc<Mutex<HashMap<String, Arc<Mutex<Option<Child>>>>>>;
type Cancels = Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>;

fn model_filename(model_id: &str) -> Option<&'static str> {
    match model_id {
        "htdemucs_6s" => Some("htdemucs_6s.yaml"),
        "htdemucs" => Some("htdemucs.yaml"),
        _ => None,
    }
}

fn set_job(jobs: &Jobs, song_id: &str, f: impl FnOnce(&mut JobRuntime)) {
    if let Ok(mut map) = jobs.lock() {
        if let Some(job) = map.get_mut(song_id) {
            f(job);
        }
    }
}

fn fail_job(jobs: &Jobs, song_id: &str, message: String) {
    set_job(jobs, song_id, |job| {
        job.status = "error".into();
        job.stage = "Error".into();
        job.error = Some(message);
    });
}

fn is_cancelled(jobs: &Jobs, song_id: &str) -> bool {
    jobs.lock()
        .ok()
        .and_then(|map| map.get(song_id).map(|j| j.status == "cancelled"))
        .unwrap_or(false)
}

fn process_line(
    jobs: &Jobs,
    song_id: &str,
    line: &str,
    done: &mut Option<HashMap<String, String>>,
    worker_error: &mut Option<String>,
) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
        return;
    };
    match value.get("event").and_then(|v| v.as_str()) {
        Some("progress") => {
            let pct = value.get("pct").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let stage = value
                .get("stage")
                .and_then(|v| v.as_str())
                .unwrap_or("Separando…")
                .to_string();
            set_job(jobs, song_id, |job| {
                if job.status == "processing" {
                    job.pct = pct.clamp(0.0, 99.0);
                    job.stage = stage;
                }
            });
        }
        Some("done") => {
            if let Some(stems_val) = value.get("stems") {
                if let Ok(map) =
                    serde_json::from_value::<HashMap<String, String>>(stems_val.clone())
                {
                    *done = Some(map);
                }
            }
        }
        Some("error") => {
            *worker_error = Some(
                value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Error en el worker")
                    .to_string(),
            );
        }
        _ => {}
    }
}

pub struct StemManager {
    library: Library,
    config: StemConfig,
    jobs: Jobs,
    children: Children,
    cancels: Cancels,
}

impl StemManager {
    pub fn new(library: Library, config: StemConfig) -> Self {
        cleanup_stale_staging(library.data_dir());
        Self {
            library,
            config,
            jobs: Arc::new(Mutex::new(HashMap::new())),
            children: Arc::new(Mutex::new(HashMap::new())),
            cancels: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn status(&self, song_id: &str) -> Result<StemJobStatus, String> {
        {
            let jobs = self
                .jobs
                .lock()
                .map_err(|_| "Estado de trabajos bloqueado".to_string())?;
            if let Some(job) = jobs.get(song_id) {
                if job.status != "ready" {
                    return Ok(StemJobStatus {
                        status: job.status.clone(),
                        pct: job.pct,
                        stage: job.stage.clone(),
                        error: job.error.clone(),
                        model_id: job.model_id.clone(),
                        stems: Vec::new(),
                    });
                }
            }
        }
        if let Some(stored) = self.library.stem_set(song_id)? {
            return Ok(StemJobStatus {
                status: "ready".into(),
                pct: 100.0,
                stage: "Stems listos".into(),
                error: None,
                model_id: Some(stored.model_id),
                stems: stored.stems,
            });
        }
        Ok(StemJobStatus {
            status: "none".into(),
            pct: 0.0,
            stage: String::new(),
            error: None,
            model_id: None,
            stems: Vec::new(),
        })
    }

    pub fn start(&self, song_id: &str, model_id: &str) -> Result<(), String> {
        let Some(model_file) = model_filename(model_id) else {
            return Err(format!("Modelo no soportado: {model_id}"));
        };
        {
            let jobs = self
                .jobs
                .lock()
                .map_err(|_| "Estado de trabajos bloqueado".to_string())?;
            if let Some(job) = jobs.get(song_id) {
                if job.status == "processing" {
                    return Err("Ya hay una separación en curso para esta canción.".into());
                }
            }
        }
        let Some(work_wav) = self.library.audio_work_path(song_id)? else {
            return Err(
                "Esta canción no tiene audio vinculado. Añade un archivo de audio primero.".into(),
            );
        };
        if !work_wav.exists() {
            return Err(
                "No se encontró el WAV de trabajo del audio. Vuelve a añadir el audio.".into(),
            );
        }
        if !self.config.python.exists() {
            return Err(format!(
                "No se encontró el entorno del worker ({}). Ejecuta worker/setup.sh para instalarlo.",
                self.config.python.display()
            ));
        }
        if !self.config.script.exists() {
            return Err(format!(
                "No se encontró el script del worker ({}).",
                self.config.script.display()
            ));
        }
        fs::create_dir_all(&self.config.models_dir)
            .map_err(|e| format!("No se pudo crear la carpeta de modelos: {e}"))?;

        let song_stems_dir = self.library.data_dir().join("stems").join(song_id);
        fs::create_dir_all(&song_stems_dir).map_err(|e| e.to_string())?;
        let tag = &uuid::Uuid::new_v4().to_string()[..8];
        let staging_dir = song_stems_dir.join(format!(".work-{model_id}-{tag}"));
        fs::create_dir_all(&staging_dir)
            .map_err(|e| format!("No se pudo crear la carpeta de trabajo de stems: {e}"))?;
        let log_path = song_stems_dir.join(format!("worker-{model_id}.log"));
        let log_file = File::create(&log_path)
            .map_err(|e| format!("No se pudo crear el log del worker: {e}"))?;

        let mut command = Command::new(&self.config.python);
        command
            .arg("-u")
            .arg(&self.config.script)
            .arg("--input")
            .arg(&work_wav)
            .arg("--out-dir")
            .arg(&staging_dir)
            .arg("--model-dir")
            .arg(&self.config.models_dir)
            .arg("--model-filename")
            .arg(model_file)
            .arg("--model-id")
            .arg(model_id)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(log_file));

        let mut child = command
            .spawn()
            .map_err(|e| format!("No se pudo lanzar el worker de stems: {e}"))?;
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            return Err("El worker no expuso su salida estándar.".into());
        };
        let child_slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(Some(child)));
        {
            let mut jobs = self
                .jobs
                .lock()
                .map_err(|_| "Estado de trabajos bloqueado".to_string())?;
            jobs.insert(
                song_id.to_string(),
                JobRuntime {
                    status: "processing".into(),
                    pct: 1.0,
                    stage: "Iniciando worker…".into(),
                    error: None,
                    model_id: Some(model_id.to_string()),
                },
            );
        }
        if let Ok(mut children) = self.children.lock() {
            children.insert(song_id.to_string(), Arc::clone(&child_slot));
        }
        let cancel_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(song_id.to_string(), Arc::clone(&cancel_flag));
        }

        let library = self.library.clone();
        let jobs = Arc::clone(&self.jobs);
        let children = Arc::clone(&self.children);
        let cancel_flag_thread = Arc::clone(&cancel_flag);
        let song_id_owned = song_id.to_string();
        let model_owned = model_id.to_string();
        let rel_dir = format!("stems/{song_id}/{model_id}");
        let final_dir = song_stems_dir.join(model_id);

        let (line_tx, line_rx) = mpsc::channel::<String>();
        thread::Builder::new()
            .name("mgh-stems-stdout".into())
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if line_tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| format!("No se pudo leer la salida del worker: {e}"))?;

        thread::Builder::new()
            .name("mgh-stems-job".into())
            .spawn(move || {
                let mut done: Option<HashMap<String, String>> = None;
                let mut worker_error: Option<String> = None;
                loop {
                    while let Ok(line) = line_rx.try_recv() {
                        process_line(&jobs, &song_id_owned, &line, &mut done, &mut worker_error);
                    }
                    let exited = match child_slot.lock() {
                        Ok(mut guard) => match guard.as_mut() {
                            Some(child) => matches!(child.try_wait(), Ok(Some(_))),
                            None => true,
                        },
                        Err(_) => true,
                    };
                    if exited {
                        break;
                    }
                    thread::sleep(Duration::from_millis(80));
                }
                // Drena las últimas líneas que el lector alcance a entregar.
                while let Ok(line) = line_rx.recv_timeout(Duration::from_millis(350)) {
                    process_line(&jobs, &song_id_owned, &line, &mut done, &mut worker_error);
                }
                if let Ok(mut slot) = child_slot.lock() {
                    slot.take();
                }
                if let Ok(mut map) = children.lock() {
                    map.remove(&song_id_owned);
                }
                if cancel_flag_thread.load(Ordering::SeqCst) || is_cancelled(&jobs, &song_id_owned)
                {
                    let _ = fs::remove_dir_all(&staging_dir);
                    return;
                }
                let Some(raw_stems) = done else {
                    let _ = fs::remove_dir_all(&staging_dir);
                    let msg = worker_error.unwrap_or_else(|| {
                        let tail = fs::read_to_string(&log_path).unwrap_or_default();
                        let last = tail
                            .lines()
                            .rev()
                            .take(4)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<Vec<_>>()
                            .join(" | ");
                        if last.is_empty() {
                            "El worker de separación terminó inesperadamente.".to_string()
                        } else {
                            format!("Error del worker: {last}")
                        }
                    });
                    fail_job(&jobs, &song_id_owned, msg);
                    return;
                };
                set_job(&jobs, &song_id_owned, |j| {
                    j.pct = 96.0;
                    j.stage = "Guardando stems…".into();
                });
                let mut infos = Vec::new();
                let mut valid = true;
                for (kind, file_name) in &raw_stems {
                    let path = staging_dir.join(file_name);
                    if path.exists() && fs::metadata(&path).map(|m| m.len() > 44).unwrap_or(false) {
                        infos.push(StemInfo {
                            kind: kind.clone(),
                            file_name: file_name.clone(),
                        });
                    } else {
                        valid = false;
                    }
                }
                infos.sort_by_key(|s| stem_kind_order(&s.kind));
                if !valid || infos.is_empty() {
                    let _ = fs::remove_dir_all(&staging_dir);
                    fail_job(
                        &jobs,
                        &song_id_owned,
                        "El worker no generó todos los stems esperados.".into(),
                    );
                    return;
                }
                if cancel_flag_thread.load(Ordering::SeqCst) {
                    let _ = fs::remove_dir_all(&staging_dir);
                    return;
                }
                // Publica la nueva separación; solo entonces reemplaza la anterior.
                if let Err(err) = swap_dir(&staging_dir, &final_dir) {
                    let _ = fs::remove_dir_all(&staging_dir);
                    fail_job(&jobs, &song_id_owned, err);
                    return;
                }
                match library.save_stems(&song_id_owned, &model_owned, &rel_dir, &infos) {
                    Ok(()) => {
                        // Elimina separaciones de otros modelos para no acumular GB.
                        if let Ok(entries) = fs::read_dir(&song_stems_dir) {
                            for entry in entries.flatten() {
                                let path = entry.path();
                                if path != final_dir
                                    && entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
                                {
                                    let _ = fs::remove_dir_all(path);
                                }
                            }
                        }
                        set_job(&jobs, &song_id_owned, |j| {
                            j.status = "ready".into();
                            j.pct = 100.0;
                            j.stage = "Stems listos".into();
                            j.error = None;
                        });
                    }
                    Err(err) => fail_job(&jobs, &song_id_owned, err),
                }
            })
            .map_err(|e| format!("No se pudo lanzar el hilo de separación: {e}"))?;

        Ok(())
    }

    pub fn cancel(&self, song_id: &str) {
        let still_processing = self
            .jobs
            .lock()
            .ok()
            .and_then(|jobs| jobs.get(song_id).map(|j| j.status == "processing"))
            .unwrap_or(false);
        if !still_processing {
            return;
        }
        set_job(&self.jobs, song_id, |job| {
            job.status = "cancelled".into();
            job.pct = 0.0;
            job.stage = "Separación cancelada".into();
            job.error = None;
        });
        if let Ok(mut cancels) = self.cancels.lock() {
            if let Some(flag) = cancels.remove(song_id) {
                flag.store(true, Ordering::SeqCst);
            }
        }
        if let Ok(children) = self.children.lock() {
            if let Some(slot) = children.get(song_id) {
                if let Ok(mut guard) = slot.lock() {
                    if let Some(child) = guard.as_mut() {
                        let _ = child.kill();
                    }
                }
            }
        }
    }

    pub fn clear_stems(&self, song_id: &str) -> Result<(), String> {
        self.cancel(song_id);
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(song_id);
        }
        self.library.clear_stems(song_id)
    }

    /// Cancela y olvida cualquier trabajo de la canción (p. ej. al cambiar el audio).
    pub fn reset(&self, song_id: &str) {
        self.cancel(song_id);
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(song_id);
        }
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.remove(song_id);
        }
    }
}

/// Elimina carpetas de trabajo `.work-*` que hayan quedado de un cierre inesperado.
fn cleanup_stale_staging(data_dir: &Path) {
    let Ok(songs) = fs::read_dir(data_dir.join("stems")) else {
        return;
    };
    for song in songs.flatten() {
        if !song.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let Ok(entries) = fs::read_dir(song.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(".work-")
                && entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

impl Drop for StemManager {
    fn drop(&mut self) {
        // Si la app se cierra con una separación en curso, mata y recoge el
        // worker para no dejar procesos Python huérfanos consumiendo CPU/GPU.
        let slots: Vec<Arc<Mutex<Option<Child>>>> = self
            .children
            .lock()
            .map(|map| map.values().cloned().collect())
            .unwrap_or_default();
        for slot in slots {
            if let Ok(mut guard) = slot.lock() {
                if let Some(child) = guard.as_mut() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }
}

fn swap_dir(staging: &std::path::Path, final_dir: &std::path::Path) -> Result<(), String> {
    if final_dir.exists() {
        fs::remove_dir_all(final_dir)
            .map_err(|e| format!("No se pudo reemplazar la separación anterior: {e}"))?;
    }
    fs::rename(staging, final_dir)
        .map_err(|e| format!("No se pudieron guardar los stems generados: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportTabInput;

    /// Prueba lenta con el worker real y el modelo descargado. Se omite salvo
    /// que se defina MGH_RUN_WORKER_TEST=1.
    #[test]
    fn worker_separates_synthetic_audio() {
        if std::env::var_os("MGH_RUN_WORKER_TEST").is_none() {
            return;
        }
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let worker_dir = manifest.join("..").join("..").join("worker");
        let python = worker_dir.join(".venv").join("bin").join("python");
        let script = worker_dir.join("mgh_worker.py");
        if !python.exists() || !script.exists() {
            eprintln!("worker no instalado; prueba omitida");
            return;
        }
        let dir = std::env::temp_dir().join(format!("mgh-stems-test-{}", uuid::Uuid::new_v4()));
        let library = Library::new(dir.clone()).expect("library");
        let song = library
            .import_tab(ImportTabInput {
                file_name: "riff.musicxml".into(),
                data: vec![1, 2, 3],
                title: "Prueba".into(),
                artist: "".into(),
                tracks: vec![],
            })
            .expect("import");
        // 3 s de audio sintético estéreo a 44.1 kHz.
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let spec = hound::WavSpec {
                channels: 2,
                sample_rate: 44100,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut writer = hound::WavWriter::new(&mut cursor, spec).expect("wav");
            let n = 44100 * 3;
            let mut noise: u32 = 12345;
            for i in 0..n {
                let t = i as f32 / 44100.0;
                let kick = if (t % 0.5) < 0.15 {
                    (t * 40.0).sin() * 0.6
                } else {
                    0.0
                };
                let chord = (t * 2.0 * std::f32::consts::PI * 164.8).sin() * 0.25;
                noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let hiss = ((noise >> 16) as f32 / 32768.0) * 0.05;
                let v = ((kick + chord + hiss).clamp(-1.0, 1.0) * 24000.0) as i16;
                writer.write_sample(v).unwrap();
                writer.write_sample(v).unwrap();
            }
            writer.finalize().expect("finalize");
        }
        library
            .attach_audio(&song.id, "sintetica.wav", &cursor.into_inner())
            .expect("audio");
        let manager = StemManager::new(
            library.clone(),
            StemConfig {
                python,
                script,
                models_dir: worker_dir.join("models"),
            },
        );
        assert_eq!(manager.status(&song.id).unwrap().status, "none");
        manager.start(&song.id, "htdemucs_6s").expect("start");
        let started = std::time::Instant::now();
        let mut last_stage = String::new();
        loop {
            let st = manager.status(&song.id).expect("status");
            if st.stage != last_stage {
                last_stage = st.stage.clone();
                eprintln!("[stem test] {:.0}% {}", st.pct, st.stage);
            }
            if st.status == "ready" {
                assert_eq!(st.stems.len(), 6);
                let kinds: Vec<_> = st.stems.iter().map(|s| s.kind.clone()).collect();
                assert!(kinds.contains(&"guitar".to_string()));
                let stored = library.stem_set(&song.id).unwrap().expect("stored");
                let folder = dir.join(&stored.rel_dir);
                for stem in &stored.stems {
                    let meta = fs::metadata(folder.join(&stem.file_name)).expect("stem file");
                    assert!(meta.len() > 1000);
                }
                assert!(library.list_songs().unwrap()[0].has_stems);
                break;
            }
            if st.status == "error" {
                panic!("error del worker: {:?}", st.error);
            }
            assert!(
                started.elapsed() < Duration::from_secs(180),
                "timeout: {last_stage}"
            );
            thread::sleep(Duration::from_millis(200));
        }
        // Limpia y verifica que clear_stems borra registro y archivos.
        manager.clear_stems(&song.id).expect("clear");
        assert_eq!(manager.status(&song.id).unwrap().status, "none");
        assert!(library.stem_set(&song.id).unwrap().is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cleanup_stale_staging_removes_only_work_dirs() {
        let dir = std::env::temp_dir().join(format!("mgh-staging-test-{}", uuid::Uuid::new_v4()));
        let work = dir.join("stems").join("song1").join(".work-123");
        let keep = dir.join("stems").join("song1").join("set-1");
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&keep).unwrap();
        fs::write(work.join("partial.wav"), b"x").unwrap();
        cleanup_stale_staging(&dir);
        assert!(!work.exists());
        assert!(keep.exists());
        let _ = fs::remove_dir_all(dir);
    }
}
