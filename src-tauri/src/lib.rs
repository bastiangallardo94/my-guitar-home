use mgh_audio::{
    AudioEngine, EngineInfo, FxNodeSpec, Levels, LoadedExtra, PlayerInfo, TunerStatus,
};
use mgh_core::{
    export::{export_backing as core_export_backing, ExportResult, MixChannel},
    AudioInfo, CatalogSong, ImportTabInput, Library, PracticeStats, Song, StemConfig,
    StemJobStatus, StemManager,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{Manager, State};

struct AppState {
    library: Library,
    audio: Arc<AudioEngine>,
    stems: Arc<StemManager>,
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Localiza el entorno Python del worker de stems: en desarrollo vive en
/// `worker/.venv`; en builds empaquetados el script se busca en los recursos.
/// Se puede sobrescribir con MGH_WORKER_DIR, MGH_WORKER_PYTHON o MGH_MODELS_DIR.
fn resolve_worker_config(app: Option<&tauri::AppHandle>) -> StemConfig {
    let repo_worker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("worker");
    let resource_worker = app
        .and_then(|a| a.path().resource_dir().ok())
        .map(|dir| dir.join("worker"));
    let worker_dir = if let Some(dir) = std::env::var_os("MGH_WORKER_DIR") {
        PathBuf::from(dir)
    } else if repo_worker.join("mgh_worker.py").exists() {
        repo_worker
    } else {
        resource_worker.unwrap_or(repo_worker)
    };
    let script = worker_dir.join("mgh_worker.py");
    let default_python = if cfg!(windows) {
        worker_dir.join(".venv").join("Scripts").join("python.exe")
    } else {
        worker_dir.join(".venv").join("bin").join("python")
    };
    let python = std::env::var_os("MGH_WORKER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or(default_python);
    let models_dir = if let Some(dir) = std::env::var_os("MGH_MODELS_DIR") {
        PathBuf::from(dir)
    } else if let Some(repo) = worker_dir
        .join("models")
        .exists()
        .then(|| worker_dir.join("models"))
    {
        repo
    } else {
        app.and_then(|a| a.path().app_data_dir().ok())
            .map(|dir| dir.join("models"))
            .unwrap_or_else(|| worker_dir.join("models"))
    };
    StemConfig {
        python,
        script,
        models_dir,
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct StemModelStatus {
    id: String,
    name: String,
    license: String,
    installed: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkerStatus {
    python_path: String,
    python_ready: bool,
    script_path: String,
    script_ready: bool,
    models_dir: String,
    models: Vec<StemModelStatus>,
    hint: String,
}

#[tauri::command]
fn list_songs(state: State<AppState>) -> Result<Vec<Song>, String> {
    state.library.list_songs()
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportTabMeta {
    file_name: String,
    title: String,
    artist: String,
    tracks: Vec<mgh_core::ImportTrack>,
}

/// Importa una tab cuyo contenido llega como cuerpo binario (sin array JSON).
#[tauri::command]
async fn import_tab(state: State<'_, AppState>, request: Request<'_>) -> Result<Song, String> {
    let headers = request.headers();
    let meta_raw = headers
        .get("x-tab-meta")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .ok_or_else(|| "Falta la cabecera x-tab-meta.".to_string())?;
    let meta: ImportTabMeta =
        serde_json::from_str(&meta_raw).map_err(|e| format!("Metadatos de tab inválidos: {e}"))?;
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) => bytes.to_vec(),
        InvokeBody::Json(_) => {
            return Err("Se esperaba la tab como cuerpo binario de la petición.".into())
        }
    };
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || {
        library.import_tab(ImportTabInput {
            file_name: meta.file_name,
            data: bytes,
            title: meta.title,
            artist: meta.artist,
            tracks: meta.tracks,
        })
    })
    .await
    .map_err(|e| format!("No se pudo importar la tab: {e}"))?
}

/// Devuelve el archivo de la tab como bytes binarios (sin serializar a JSON).
#[tauri::command]
async fn get_tab_data(state: State<'_, AppState>, id: String) -> Result<Response, String> {
    let library = state.library.clone();
    let data =
        tauri::async_runtime::spawn_blocking(move || library.get_tab_data(&id).map(|tab| tab.data))
            .await
            .map_err(|e| format!("No se pudo leer la tab: {e}"))??;
    Ok(Response::new(data))
}

#[tauri::command]
async fn delete_song(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.stems.reset(&id);
    state.audio.clear_stems();
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.delete_song(&id))
        .await
        .map_err(|e| format!("No se pudo borrar la canción: {e}"))?
}

fn downloads_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .download_dir()
        .or_else(|_| app.path().home_dir().map(|home| home.join("Downloads")))
        .map_err(|e| format!("No se pudo localizar la carpeta de descargas: {e}"))
}

fn is_tab_file_name(name: &str) -> bool {
    matches!(
        name.rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "gp" | "gp3"
            | "gp4"
            | "gp5"
            | "gp6"
            | "gp7"
            | "gp8"
            | "gpx"
            | "musicxml"
            | "mxl"
            | "xml"
            | "capx"
            | "alphatex"
            | "tex"
    )
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadTabInfo {
    path: String,
    file_name: String,
    modified_ms: u64,
    size: u64,
}

/// Localiza la tab soportada más reciente en la carpeta de descargas del usuario.
/// La descarga en sí la hace el usuario manualmente (p. ej. botón Download de
/// Songsterr); la app solo lee el archivo ya descargado.
#[tauri::command]
fn latest_download_tab(app: tauri::AppHandle) -> Result<Option<DownloadTabInfo>, String> {
    let dir = downloads_dir(&app)?;
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(None);
    };
    let mut best: Option<(SystemTime, DownloadTabInfo)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 || meta.len() > 100 * 1024 * 1024 {
            continue;
        }
        let Some(file_name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        if !is_tab_file_name(&file_name) {
            continue;
        }
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        let modified_ms = modified
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let info = DownloadTabInfo {
            path: path.display().to_string(),
            file_name,
            modified_ms,
            size: meta.len(),
        };
        if best
            .as_ref()
            .map(|(time, _)| modified > *time)
            .unwrap_or(true)
        {
            best = Some((modified, info));
        }
    }
    Ok(best.map(|(_, info)| info))
}

/// Lee una tab de la carpeta de descargas (solo archivos dentro de ella).
#[tauri::command]
async fn read_download_tab(app: tauri::AppHandle, path: String) -> Result<Response, String> {
    let dir = downloads_dir(&app)?;
    let canonical_dir = std::fs::canonicalize(&dir)
        .map_err(|e| format!("No se pudo abrir la carpeta de descargas: {e}"))?;
    let canonical_file = std::fs::canonicalize(Path::new(&path))
        .map_err(|e| format!("No se encontró la descarga: {e}"))?;
    if canonical_file.parent() != Some(canonical_dir.as_path()) {
        return Err("Solo se pueden importar archivos de la carpeta de descargas.".into());
    }
    let name = canonical_file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if !is_tab_file_name(name) {
        return Err("La descarga no es un formato de tab soportado.".into());
    }
    let bytes = tauri::async_runtime::spawn_blocking(move || std::fs::read(canonical_file))
        .await
        .map_err(|e| format!("No se pudo leer la descarga: {e}"))?
        .map_err(|e| format!("No se pudo leer la descarga: {e}"))?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn search_catalog(
    query: String,
    inst: Option<String>,
    difficulty: Option<u8>,
) -> Result<Vec<CatalogSong>, String> {
    mgh_core::search_catalog(&query, inst.as_deref(), difficulty).await
}

#[tauri::command]
fn list_audio_devices(state: State<AppState>) -> mgh_audio::AudioDevices {
    state.audio.list_devices()
}

#[tauri::command]
fn start_audio(
    state: State<AppState>,
    input: Option<String>,
    output: Option<String>,
    input_gain: Option<f32>,
    master_gain: Option<f32>,
) -> Result<EngineInfo, String> {
    state
        .audio
        .start_processing(input, output, input_gain, master_gain)
}

#[tauri::command]
fn stop_audio(state: State<AppState>) {
    state.audio.stop_processing();
}

#[tauri::command]
fn audio_status(state: State<AppState>) -> EngineInfo {
    state.audio.info()
}

#[tauri::command]
fn audio_levels(state: State<AppState>) -> Levels {
    state.audio.levels()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AudioMeters {
    levels: Levels,
    tuner: TunerStatus,
    input_channel_levels: Vec<f32>,
}

/// Devuelve medidores y afinador en una sola llamada IPC para reducir el
/// tráfico de la vista Guitarra.
#[tauri::command]
fn audio_meters(state: State<AppState>) -> AudioMeters {
    AudioMeters {
        levels: state.audio.levels(),
        tuner: state.audio.tuner_status(),
        input_channel_levels: state.audio.input_channel_levels(),
    }
}

#[tauri::command]
fn set_input_channel(state: State<AppState>, channel: u32) {
    state.audio.set_input_channel(channel);
}

#[tauri::command]
fn set_tuner_enabled(state: State<AppState>, enabled: bool) {
    state.audio.set_tuner_enabled(enabled);
}

#[tauri::command]
fn audio_diagnostics(
    state: State<AppState>,
    input: Option<String>,
    output: Option<String>,
) -> mgh_audio::AudioDiagnostics {
    state.audio.diagnose(input.as_deref(), output.as_deref())
}

#[tauri::command]
fn set_test_tone(state: State<AppState>, enabled: bool) {
    state.audio.set_test_tone(enabled);
}

#[tauri::command]
fn set_audio_gains(state: State<AppState>, input_gain: f32, master_gain: f32) {
    state.audio.set_gains(input_gain, master_gain);
}

#[tauri::command]
fn set_fx_chain(state: State<AppState>, nodes: Vec<FxNodeSpec>) -> Result<(), String> {
    state.audio.set_fx_chain(&nodes)?;
    // Limpia en segundo plano los modelos NAM/IR de nodos que ya no están en
    // la cadena activa (p. ej. al cambiar de preset), sin bloquear la UI. La
    // lista se toma de la cadena vigente al ejecutar la limpieza, no de una
    // copia potencialmente antigua.
    let library = state.library.clone();
    let audio = Arc::clone(&state.audio);
    tauri::async_runtime::spawn_blocking(move || {
        let keep = audio.active_fx_node_ids();
        if let Err(err) = library.prune_fx_models_except(&keep) {
            eprintln!("[fx] no se pudieron limpiar modelos huérfanos: {err}");
        }
    });
    Ok(())
}

#[tauri::command]
fn set_fx_param(state: State<AppState>, id: String, key: String, value: f32) -> Result<(), String> {
    state.audio.set_fx_param(&id, &key, value)
}

#[tauri::command]
fn set_fx_bypass(state: State<AppState>, id: String, enabled: bool) -> Result<(), String> {
    state.audio.set_fx_bypass(&id, enabled)
}

#[tauri::command]
fn get_audio_info(state: State<AppState>, song_id: String) -> Result<Option<AudioInfo>, String> {
    state.library.audio_info(&song_id)
}

#[tauri::command]
async fn attach_audio(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<AudioInfo, String> {
    let headers = request.headers();
    let song_id = headers
        .get("x-song-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| "Falta la cabecera x-song-id.".to_string())?;
    let file_name = headers
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .ok_or_else(|| "Falta la cabecera x-file-name.".to_string())?;
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) => bytes.to_vec(),
        InvokeBody::Json(_) => {
            return Err("Se esperaba el audio como cuerpo binario de la petición.".into())
        }
    };
    state.stems.reset(&song_id);
    state.audio.clear_stems();
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.attach_audio(&song_id, &file_name, &bytes))
        .await
        .map_err(|e| format!("No se pudo vincular el audio: {e}"))?
}

#[tauri::command]
async fn remove_audio(state: State<'_, AppState>, song_id: String) -> Result<(), String> {
    state.stems.reset(&song_id);
    state.audio.clear_stems();
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.remove_audio(&song_id))
        .await
        .map_err(|e| format!("No se pudo quitar el audio: {e}"))?
}

#[tauri::command]
fn stem_status(state: State<AppState>, song_id: String) -> Result<StemJobStatus, String> {
    state.stems.status(&song_id)
}

#[tauri::command]
fn start_stem_separation(
    state: State<AppState>,
    song_id: String,
    model: String,
) -> Result<(), String> {
    state.stems.start(&song_id, &model)
}

#[tauri::command]
fn cancel_stem_separation(state: State<AppState>, song_id: String) {
    state.stems.cancel(&song_id);
}

#[tauri::command]
async fn clear_stems(state: State<'_, AppState>, song_id: String) -> Result<(), String> {
    state.audio.clear_stems();
    let stems = Arc::clone(&state.stems);
    tauri::async_runtime::spawn_blocking(move || stems.clear_stems(&song_id))
        .await
        .map_err(|e| format!("No se pudieron borrar los stems: {e}"))?
}

#[tauri::command]
async fn load_song_stems(
    state: State<'_, AppState>,
    song_id: String,
) -> Result<PlayerInfo, String> {
    let library = state.library.clone();
    let audio = Arc::clone(&state.audio);
    tauri::async_runtime::spawn_blocking(move || {
        let stored = library
            .stem_set(&song_id)?
            .ok_or_else(|| "Esta canción aún no tiene stems separados.".to_string())?;
        let dir = library.data_dir().join(&stored.rel_dir);
        let files: Vec<(String, PathBuf)> = stored
            .stems
            .iter()
            .map(|s| (s.kind.clone(), dir.join(&s.file_name)))
            .collect();
        audio.load_stems(&files)
    })
    .await
    .map_err(|e| format!("No se pudieron cargar los stems: {e}"))?
}

#[tauri::command]
fn player_status(state: State<AppState>) -> PlayerInfo {
    state.audio.player_info()
}

#[tauri::command]
fn play_stems(state: State<AppState>) -> Result<(), String> {
    state.audio.play_stems()
}

#[tauri::command]
fn pause_stems(state: State<AppState>) {
    state.audio.pause_stems();
}

#[tauri::command]
fn stop_stems(state: State<AppState>) {
    state.audio.stop_stems();
}

/// Detiene la reproducción y libera de la RAM los stems/synth cargados,
/// sin borrar archivos ni registros de la biblioteca.
#[tauri::command]
fn unload_player(state: State<AppState>) {
    state.audio.clear_stems();
}

#[tauri::command]
fn seek_stems(state: State<AppState>, ms: f64) {
    state.audio.seek_stems(ms);
}

#[tauri::command]
fn set_stem_gain(state: State<AppState>, kind: String, gain: f32) -> Result<(), String> {
    state.audio.set_stem_gain(&kind, gain)
}

#[tauri::command]
fn set_stem_mute(state: State<AppState>, kind: String, muted: bool) -> Result<(), String> {
    state.audio.set_stem_mute(&kind, muted)
}

#[tauri::command]
fn set_stem_solo(state: State<AppState>, kind: String, solo: bool) -> Result<(), String> {
    state.audio.set_stem_solo(&kind, solo)
}

#[tauri::command]
fn set_stem_speed(state: State<AppState>, speed: f32) -> Result<(), String> {
    state.audio.set_stem_speed(speed)
}

#[tauri::command]
fn tuner_status(state: State<AppState>) -> TunerStatus {
    state.audio.tuner_status()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TabSynthInfo {
    duration_ms: i64,
    frames: i64,
    sample_rate: u32,
    cached: bool,
    render_ms: i64,
    track: u32,
}

fn resolve_soundfont(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MGH_SOUNDFONT") {
        let path = PathBuf::from(path);
        if path.exists() {
            return Some(path);
        }
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("resources")
        .join("soundfont")
        .join("sonivox.sf2");
    if repo.exists() {
        return Some(repo);
    }
    app.path()
        .resource_dir()
        .ok()
        .map(|dir| dir.join("soundfont").join("sonivox.sf2"))
        .filter(|path| path.exists())
}

/// Devuelve el SoundFont como bytes para el fallback WebAudio de alphaTab,
/// evitando duplicar el archivo en el frontend y en los recursos de Tauri.
#[tauri::command]
async fn get_soundfont(app: tauri::AppHandle) -> Result<Response, String> {
    let path = resolve_soundfont(&app)
        .ok_or_else(|| "No se encontró el SoundFont sonivox.sf2.".to_string())?;
    let bytes = tauri::async_runtime::spawn_blocking(move || std::fs::read(path))
        .await
        .map_err(|e| format!("No se pudo leer el SoundFont: {e}"))?
        .map_err(|e| format!("No se pudo leer el SoundFont: {e}"))?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn render_tab_synth(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    request: Request<'_>,
) -> Result<TabSynthInfo, String> {
    let headers = request.headers();
    let song_id = headers
        .get("x-song-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| "Falta la cabecera x-song-id.".to_string())?;
    let track: u32 = headers
        .get("x-track-index")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) => bytes.to_vec(),
        InvokeBody::Json(_) => {
            return Err("Se esperaba el MIDI como cuerpo binario de la petición.".into())
        }
    };
    let valid_song = state
        .library
        .list_songs()
        .map(|list| list.iter().any(|s| s.id == song_id))
        .unwrap_or(false);
    if !valid_song {
        return Err("Canción no encontrada.".into());
    }
    let soundfont = resolve_soundfont(&app)
        .ok_or_else(|| "No se encontró el SoundFont sonivox.sf2.".to_string())?;
    let out_wav = state
        .library
        .data_dir()
        .join("synth")
        .join(&song_id)
        .join(format!("track-{track}.wav"));
    let out_wav_clone = out_wav.clone();
    let sf_clone = soundfont;
    let audio = Arc::clone(&state.audio);
    let data_dir = state.library.data_dir().clone();
    let render = tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let render = mgh_core::synth::render_midi_to_wav(&bytes, &sf_clone, &out_wav_clone, 44100)?;
        audio.reset_stem_mix();
        audio.load_stems(&[("instrumental".to_string(), out_wav_clone.clone())])?;
        mgh_core::synth::prune_synth_cache(
            &data_dir,
            mgh_core::synth::MAX_SYNTH_CACHE_BYTES,
            &out_wav_clone,
        );
        Ok(render)
    })
    .await
    .map_err(|e| format!("La síntesis nativa falló: {e}"))??;
    Ok(TabSynthInfo {
        duration_ms: render.duration_ms,
        frames: render.frames,
        sample_rate: render.sample_rate,
        cached: render.cached,
        render_ms: render.render_ms,
        track,
    })
}

#[tauri::command]
fn worker_status(app: tauri::AppHandle) -> WorkerStatus {
    let config = resolve_worker_config(Some(&app));
    let python_ready = config.python.exists();
    let script_ready = config.script.exists();
    let models = [
        ("htdemucs_6s", "Equilibrado · htdemucs_6s (6 pistas)"),
        ("htdemucs", "Rápido · htdemucs (4 pistas)"),
    ]
    .into_iter()
    .map(|(id, name)| StemModelStatus {
        id: id.to_string(),
        name: name.to_string(),
        license: "Demucs v4 · código MIT · pesos solo uso científico según su autor".into(),
        installed: config.models_dir.join(format!("{id}.yaml")).exists(),
    })
    .collect();
    let hint = if !script_ready {
        "No se encontró worker/mgh_worker.py. En desarrollo debe existir junto al repo; en un paquete, en sus recursos."
            .to_string()
    } else if !python_ready {
        "Falta el entorno Python del worker. Ejecuta: cd worker && ./setup.sh (requiere uv y ffmpeg)."
            .to_string()
    } else {
        "Worker listo. Los modelos se descargan la primera vez que separes pistas (necesita internet)."
            .to_string()
    };
    WorkerStatus {
        python_path: config.python.display().to_string(),
        python_ready,
        script_path: config.script.display().to_string(),
        script_ready,
        models_dir: config.models_dir.display().to_string(),
        models,
        hint,
    }
}

fn model_upload_parts(request: &Request<'_>) -> Result<(String, String, Vec<u8>), String> {
    let headers = request.headers();
    let node_id = headers
        .get("x-node-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| "Falta la cabecera x-node-id.".to_string())?;
    let file_name = headers
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .ok_or_else(|| "Falta la cabecera x-file-name.".to_string())?;
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) => bytes.to_vec(),
        InvokeBody::Json(_) => {
            return Err("Se esperaba el modelo como cuerpo binario de la petición.".into())
        }
    };
    Ok((node_id, file_name, bytes))
}

#[tauri::command]
async fn load_fx_nam(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<LoadedExtra, String> {
    let (node_id, file_name, bytes) = model_upload_parts(&request)?;
    let audio = Arc::clone(&state.audio);
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let info = audio.load_nam_model(&node_id, &file_name, &bytes)?;
        library.save_fx_model(&node_id, "nam", &file_name, &bytes)?;
        Ok(info)
    })
    .await
    .map_err(|e| format!("No se pudo cargar el modelo NAM: {e}"))?
}

#[tauri::command]
async fn load_fx_ir(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<LoadedExtra, String> {
    let (node_id, file_name, bytes) = model_upload_parts(&request)?;
    let audio = Arc::clone(&state.audio);
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let info = audio.load_ir_model(&node_id, &file_name, &bytes)?;
        library.save_fx_model(&node_id, "ir", &file_name, &bytes)?;
        Ok(info)
    })
    .await
    .map_err(|e| format!("No se pudo cargar la respuesta de impulso: {e}"))?
}

/// Carga perezosa: precarga en el motor los modelos guardados de los nodos NAM/IR
/// indicados (solo si aún no están en memoria), fuera del hilo principal.
#[tauri::command]
async fn preload_fx_models(
    state: State<'_, AppState>,
    node_ids: Vec<String>,
) -> Result<(), String> {
    if node_ids.is_empty() {
        return Ok(());
    }
    let audio = Arc::clone(&state.audio);
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || {
        for node_id in node_ids {
            if audio.fx_extra_info(&node_id).is_some() {
                continue;
            }
            match library.read_fx_model(&node_id) {
                Ok(Some((rec, bytes))) => {
                    let loaded = match rec.kind.as_str() {
                        "nam" => audio.preload_nam_model(&rec.node_id, &rec.file_name, &bytes),
                        "ir" => audio.preload_ir_model(&rec.node_id, &rec.file_name, &bytes),
                        _ => continue,
                    };
                    if let Err(err) = loaded {
                        eprintln!("[fx] no se pudo cargar {}: {err}", rec.file_name);
                    }
                }
                Ok(None) => {}
                Err(err) => eprintln!("[fx] no se pudo leer el modelo {node_id}: {err}"),
            }
        }
    })
    .await
    .map_err(|e| format!("No se pudieron precargar los modelos: {e}"))
}

#[tauri::command]
fn list_fx_models(state: State<AppState>) -> Result<Vec<LoadedExtra>, String> {
    let records = state.library.list_fx_models()?;
    Ok(records
        .into_iter()
        .map(|rec| {
            state
                .audio
                .fx_extra_info(&rec.node_id)
                .unwrap_or(LoadedExtra {
                    id: rec.node_id,
                    kind: rec.kind,
                    file_name: rec.file_name.clone(),
                    name: rec.file_name,
                    detail: "Modelo guardado".into(),
                })
        })
        .collect())
}

#[tauri::command]
async fn remove_fx_model(state: State<'_, AppState>, node_id: String) -> Result<(), String> {
    state.audio.clear_fx_extra(&node_id)?;
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.remove_fx_model(&node_id))
        .await
        .map_err(|e| format!("No se pudo borrar el modelo: {e}"))?
}

#[tauri::command]
fn record_practice(
    state: State<AppState>,
    song_id: String,
    delta_ms: i64,
    max_speed: f64,
    new_session: bool,
) -> Result<PracticeStats, String> {
    state
        .library
        .record_practice(&song_id, delta_ms, max_speed, new_session)
}

#[tauri::command]
fn practice_stats(state: State<AppState>, song_id: String) -> Result<PracticeStats, String> {
    state.library.practice_stats(&song_id)
}

#[tauri::command]
fn list_practice_stats(state: State<AppState>) -> Result<Vec<PracticeStats>, String> {
    state.library.list_practice_stats()
}

#[tauri::command]
async fn export_backing(
    state: State<'_, AppState>,
    song_id: String,
    mix: std::collections::BTreeMap<String, MixChannel>,
    format: String,
    path: String,
) -> Result<ExportResult, String> {
    let stored = state
        .library
        .stem_set(&song_id)?
        .ok_or_else(|| "Esta canción aún no tiene stems separados.".to_string())?;
    let dir = state.library.data_dir().join(&stored.rel_dir);
    let files: Vec<(String, PathBuf)> = stored
        .stems
        .iter()
        .map(|s| (s.kind.clone(), dir.join(&s.file_name)))
        .collect();
    let out_path = PathBuf::from(path);
    tauri::async_runtime::spawn_blocking(move || {
        core_export_backing(&files, &mix, &format, &out_path)
    })
    .await
    .map_err(|e| format!("La exportación falló: {e}"))?
}

#[tauri::command]
async fn storage_usage(state: State<'_, AppState>) -> Result<mgh_core::StorageUsage, String> {
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.storage_usage())
        .await
        .map_err(|e| format!("No se pudo calcular el almacenamiento: {e}"))?
}

#[tauri::command]
async fn clear_synth_cache(state: State<'_, AppState>) -> Result<u64, String> {
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || library.clear_synth_cache())
        .await
        .map_err(|e| format!("No se pudo limpiar la caché de synth: {e}"))?
}

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({
        "name": "My Guitar Home",
        "version": env!("CARGO_PKG_VERSION"),
        "license": "GPL-3.0-or-later"
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let library = Library::new(data_dir)?;
            // Los modelos NAM/IR se cargan de forma perezosa cuando la cadena
            // activa los referencia (comando preload_fx_models).
            let audio = Arc::new(AudioEngine::new());
            let stems = Arc::new(StemManager::new(
                library.clone(),
                resolve_worker_config(Some(app.handle())),
            ));
            app.manage(AppState {
                library,
                audio,
                stems,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_songs,
            import_tab,
            get_tab_data,
            latest_download_tab,
            read_download_tab,
            delete_song,
            search_catalog,
            list_audio_devices,
            start_audio,
            stop_audio,
            audio_status,
            audio_levels,
            audio_meters,
            audio_diagnostics,
            set_input_channel,
            set_test_tone,
            set_tuner_enabled,
            set_audio_gains,
            set_fx_chain,
            preload_fx_models,
            set_fx_param,
            set_fx_bypass,
            get_audio_info,
            attach_audio,
            remove_audio,
            stem_status,
            start_stem_separation,
            cancel_stem_separation,
            clear_stems,
            load_song_stems,
            player_status,
            play_stems,
            pause_stems,
            stop_stems,
            unload_player,
            seek_stems,
            set_stem_gain,
            set_stem_mute,
            set_stem_solo,
            set_stem_speed,
            tuner_status,
            worker_status,
            render_tab_synth,
            get_soundfont,
            load_fx_nam,
            load_fx_ir,
            list_fx_models,
            remove_fx_model,
            export_backing,
            storage_usage,
            clear_synth_cache,
            record_practice,
            practice_stats,
            list_practice_stats,
            app_info
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar My Guitar Home");
}
