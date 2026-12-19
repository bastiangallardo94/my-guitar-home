//! Núcleo local de My Guitar Home: biblioteca SQLite, importación de tabs y
//! búsqueda en el catálogo público de Songsterr (solo búsqueda + enlace).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ALLOWED_INSTRUMENTS: [&str; 6] = ["guitar", "bass", "drums", "vocals", "piano", "other"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub id: String,
    pub idx: i64,
    pub instrument: String,
    pub name: String,
    pub tuning: Option<String>,
    pub difficulty: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub tab_format: String,
    pub tracks: Vec<TrackInfo>,
    pub created_at: i64,
    pub has_audio: bool,
    pub has_stems: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTrack {
    pub instrument: String,
    pub name: String,
    pub tuning: Option<String>,
    pub difficulty: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTabInput {
    pub file_name: String,
    pub data: Vec<u8>,
    pub title: String,
    pub artist: String,
    pub tracks: Vec<ImportTrack>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabData {
    pub file_name: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub file_name: String,
    pub duration_ms: i64,
    pub sample_rate: i64,
    pub channels: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StemInfo {
    pub kind: String,
    pub file_name: String,
}

#[derive(Debug, Clone)]
pub struct StemSetRecord {
    pub model_id: String,
    pub rel_dir: String,
    pub stems: Vec<StemInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FxModelRecord {
    pub node_id: String,
    pub kind: String,
    pub file_name: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub tabs_bytes: u64,
    pub audio_bytes: u64,
    pub stems_bytes: u64,
    pub synth_bytes: u64,
    pub fx_bytes: u64,
    pub db_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PracticeStats {
    pub song_id: String,
    pub total_ms: i64,
    pub sessions: i64,
    pub max_speed: f64,
    pub last_practiced_at: i64,
}

pub mod export;
mod stems;
pub mod synth;
pub use stems::{StemConfig, StemJobStatus, StemManager};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn dir_size(path: &std::path::Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            total += dir_size(&p);
        } else if meta.is_file() {
            total += meta.len();
        }
    }
    total
}

fn sanitize_file_name(name: &str, fallback_ext: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').to_string();
    if cleaned.is_empty() {
        format!("tab.{fallback_ext}")
    } else {
        cleaned
    }
}

fn tab_format_from_name(name: &str) -> String {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "gp" | "gp3" | "gp4" | "gp5" | "gp6" | "gpx" | "musicxml" | "mxl" | "capx" | "alphatex"
        | "tex" | "xml" => name.rsplit('.').next().unwrap_or("gp").to_lowercase(),
        _ => "gp".to_string(),
    }
}

fn normalize_instrument(instrument: &str) -> String {
    let value = instrument.to_lowercase();
    if ALLOWED_INSTRUMENTS.contains(&value.as_str()) {
        value
    } else {
        "other".to_string()
    }
}

#[derive(Clone)]
pub struct Library {
    data_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl Library {
    pub fn new(data_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(data_dir.join("tabs"))
            .map_err(|e| format!("No se pudo crear la carpeta de datos: {e}"))?;
        let conn = Connection::open(data_dir.join("library.db")).map_err(|e| e.to_string())?;
        conn.busy_timeout(Duration::from_millis(5000))
            .map_err(|e| e.to_string())?;
        // WAL y synchronous=NORMAL se configuran una sola vez por conexión
        // persistente; antes se repetía el PRAGMA al abrir/cerrar cada consulta.
        conn.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
        )
        .map_err(|e| e.to_string())?;
        let library = Self {
            data_dir,
            conn: Arc::new(Mutex::new(conn)),
        };
        library.init()?;
        Ok(library)
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    fn connect(&self) -> Result<MutexGuard<'_, Connection>, String> {
        self.conn
            .lock()
            .map_err(|_| "La base de datos está bloqueada.".to_string())
    }

    fn init(&self) -> Result<(), String> {
        let conn = self.connect()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS songs (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL DEFAULT '',
                tab_format TEXT NOT NULL,
                tab_path TEXT NOT NULL,
                tab_sha256 TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                song_id TEXT NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
                idx INTEGER NOT NULL,
                instrument TEXT NOT NULL,
                name TEXT NOT NULL,
                tuning TEXT,
                difficulty INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_tracks_song ON tracks(song_id, idx);
            CREATE TABLE IF NOT EXISTS song_audio (
                song_id TEXT PRIMARY KEY REFERENCES songs(id) ON DELETE CASCADE,
                file_name TEXT NOT NULL,
                wav_path TEXT NOT NULL,
                sha256 TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                sample_rate INTEGER NOT NULL,
                channels INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stem_sets (
                song_id TEXT PRIMARY KEY REFERENCES songs(id) ON DELETE CASCADE,
                model_id TEXT NOT NULL,
                rel_dir TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stem_files (
                song_id TEXT NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
                kind TEXT NOT NULL,
                file_name TEXT NOT NULL,
                PRIMARY KEY (song_id, kind)
            );
            CREATE TABLE IF NOT EXISTS fx_models (
                node_id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                file_name TEXT NOT NULL,
                rel_path TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS practice_stats (
                song_id TEXT PRIMARY KEY REFERENCES songs(id) ON DELETE CASCADE,
                total_ms INTEGER NOT NULL DEFAULT 0,
                sessions INTEGER NOT NULL DEFAULT 0,
                max_speed REAL NOT NULL DEFAULT 0,
                last_practiced_at INTEGER NOT NULL DEFAULT 0
            );",
        )
        .map_err(|e| e.to_string())
    }

    fn song_exists(&self, conn: &Connection, song_id: &str) -> Result<bool, String> {
        let exists: Option<i64> = conn
            .query_row("SELECT 1 FROM songs WHERE id = ?1", params![song_id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(exists.is_some())
    }

    /// Copia el audio original y lo decodifica a un WAV de trabajo estéreo a
    /// 44.1 kHz con ffmpeg. Reemplaza stems anteriores de la canción.
    pub fn attach_audio(
        &self,
        song_id: &str,
        file_name: &str,
        data: &[u8],
    ) -> Result<AudioInfo, String> {
        if data.is_empty() {
            return Err("El archivo de audio está vacío.".into());
        }
        let conn = self.connect()?;
        if !self.song_exists(&conn, song_id)? {
            return Err("Canción no encontrada.".into());
        }
        drop(conn);
        let safe_name = sanitize_file_name(file_name, "audio");
        let audio_dir = self.data_dir.join("audio").join(song_id);
        if audio_dir.exists() {
            fs::remove_dir_all(&audio_dir)
                .map_err(|e| format!("No se pudo limpiar el audio anterior: {e}"))?;
        }
        fs::create_dir_all(&audio_dir)
            .map_err(|e| format!("No se pudo crear la carpeta de audio: {e}"))?;
        let original_path = audio_dir.join(format!("original_{safe_name}"));
        fs::write(&original_path, data).map_err(|e| format!("No se pudo guardar el audio: {e}"))?;
        let work_path = audio_dir.join("work.wav");
        let output = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(&original_path)
            .args(["-vn", "-ac", "2", "-ar", "44100", "-c:a", "pcm_s16le"])
            .arg(&work_path)
            .output()
            .map_err(|e| {
                let _ = fs::remove_dir_all(&audio_dir);
                format!("No se pudo ejecutar ffmpeg para decodificar el audio: {e}. Instala ffmpeg en el PATH.")
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let msg = stderr
                .lines()
                .rev()
                .take(3)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" | ");
            let _ = fs::remove_dir_all(&audio_dir);
            return Err(format!(
                "No se pudo decodificar el audio con ffmpeg: {}",
                if msg.is_empty() {
                    "formato no soportado".to_string()
                } else {
                    msg
                }
            ));
        }
        let reader = hound::WavReader::open(&work_path).map_err(|e| {
            let _ = fs::remove_dir_all(&audio_dir);
            format!("El WAV de trabajo no se pudo leer: {e}")
        })?;
        let spec = reader.spec();
        let frames = reader.len() as i64;
        let sample_rate = spec.sample_rate as i64;
        let channels = spec.channels as i64;
        let duration_ms = if sample_rate > 0 {
            (frames * 1000) / (sample_rate * channels.max(1))
        } else {
            0
        };
        let sha = format!("{:x}", Sha256::digest(data));
        let rel_wav = format!("audio/{song_id}/work.wav");
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO song_audio (song_id, file_name, wav_path, sha256, duration_ms, sample_rate, channels, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(song_id) DO UPDATE SET file_name = excluded.file_name, wav_path = excluded.wav_path,
               sha256 = excluded.sha256, duration_ms = excluded.duration_ms, sample_rate = excluded.sample_rate,
               channels = excluded.channels, created_at = excluded.created_at",
            params![song_id, safe_name, rel_wav, sha, duration_ms, sample_rate, channels, now_ms()],
        )
        .map_err(|e| e.to_string())?;
        // Un audio nuevo invalida cualquier separación anterior.
        tx.execute(
            "DELETE FROM stem_files WHERE song_id = ?1",
            params![song_id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM stem_sets WHERE song_id = ?1", params![song_id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(self.data_dir.join("stems").join(song_id));
        Ok(AudioInfo {
            file_name: safe_name,
            duration_ms,
            sample_rate,
            channels,
        })
    }

    pub fn audio_info(&self, song_id: &str) -> Result<Option<AudioInfo>, String> {
        let conn = self.connect()?;
        conn.query_row(
            "SELECT file_name, duration_ms, sample_rate, channels FROM song_audio WHERE song_id = ?1",
            params![song_id],
            |row| {
                Ok(AudioInfo {
                    file_name: row.get(0)?,
                    duration_ms: row.get(1)?,
                    sample_rate: row.get(2)?,
                    channels: row.get(3)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn audio_work_path(&self, song_id: &str) -> Result<Option<PathBuf>, String> {
        let conn = self.connect()?;
        let rel: Option<String> = conn
            .query_row(
                "SELECT wav_path FROM song_audio WHERE song_id = ?1",
                params![song_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(rel.map(|p| self.data_dir.join(p)))
    }

    pub fn remove_audio(&self, song_id: &str) -> Result<(), String> {
        {
            let conn = self.connect()?;
            conn.execute(
                "DELETE FROM song_audio WHERE song_id = ?1",
                params![song_id],
            )
            .map_err(|e| e.to_string())?;
            conn.execute(
                "DELETE FROM stem_files WHERE song_id = ?1",
                params![song_id],
            )
            .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM stem_sets WHERE song_id = ?1", params![song_id])
                .map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_dir_all(self.data_dir.join("audio").join(song_id));
        let _ = fs::remove_dir_all(self.data_dir.join("stems").join(song_id));
        Ok(())
    }

    pub fn save_stems(
        &self,
        song_id: &str,
        model_id: &str,
        rel_dir: &str,
        stems: &[StemInfo],
    ) -> Result<(), String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM stem_files WHERE song_id = ?1",
            params![song_id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM stem_sets WHERE song_id = ?1", params![song_id])
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO stem_sets (song_id, model_id, rel_dir, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![song_id, model_id, rel_dir, now_ms()],
        )
        .map_err(|e| e.to_string())?;
        for stem in stems {
            tx.execute(
                "INSERT INTO stem_files (song_id, kind, file_name) VALUES (?1, ?2, ?3)",
                params![song_id, stem.kind, stem.file_name],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn stem_set(&self, song_id: &str) -> Result<Option<StemSetRecord>, String> {
        let conn = self.connect()?;
        let head: Option<(String, String)> = conn
            .query_row(
                "SELECT model_id, rel_dir FROM stem_sets WHERE song_id = ?1",
                params![song_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((model_id, rel_dir)) = head else {
            return Ok(None);
        };
        let mut stmt = conn
            .prepare("SELECT kind, file_name FROM stem_files WHERE song_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![song_id], |row| {
                Ok(StemInfo {
                    kind: row.get(0)?,
                    file_name: row.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut stems = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        stems.sort_by_key(|s| stem_kind_order(&s.kind));
        Ok(Some(StemSetRecord {
            model_id,
            rel_dir,
            stems,
        }))
    }

    pub fn clear_stems(&self, song_id: &str) -> Result<(), String> {
        {
            let conn = self.connect()?;
            conn.execute(
                "DELETE FROM stem_files WHERE song_id = ?1",
                params![song_id],
            )
            .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM stem_sets WHERE song_id = ?1", params![song_id])
                .map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_dir_all(self.data_dir.join("stems").join(song_id));
        Ok(())
    }

    /* ---------------------- Modelos NAM / IR del rig ---------------------- */

    pub fn save_fx_model(
        &self,
        node_id: &str,
        kind: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        if node_id.trim().is_empty() {
            return Err("Id de nodo inválido.".into());
        }
        let safe_name = sanitize_file_name(file_name, if kind == "ir" { "wav" } else { "nam" });
        let folder = self.data_dir.join("fx").join(node_id);
        if folder.exists() {
            let _ = fs::remove_dir_all(&folder);
        }
        fs::create_dir_all(&folder).map_err(|e| format!("No se pudo guardar el modelo: {e}"))?;
        let path = folder.join(&safe_name);
        fs::write(&path, bytes).map_err(|e| format!("No se pudo escribir el modelo: {e}"))?;
        let rel = format!("fx/{node_id}/{safe_name}");
        let conn = self.connect()?;
        conn.execute(
            "INSERT INTO fx_models (node_id, kind, file_name, rel_path, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(node_id) DO UPDATE SET kind = excluded.kind, file_name = excluded.file_name,
               rel_path = excluded.rel_path, created_at = excluded.created_at",
            params![node_id, kind, safe_name, rel, now_ms()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_fx_models(&self) -> Result<Vec<FxModelRecord>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare("SELECT node_id, kind, file_name, rel_path FROM fx_models ORDER BY created_at")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(FxModelRecord {
                    node_id: row.get(0)?,
                    kind: row.get(1)?,
                    file_name: row.get(2)?,
                    rel_path: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn read_fx_model(&self, node_id: &str) -> Result<Option<(FxModelRecord, Vec<u8>)>, String> {
        let conn = self.connect()?;
        let rec: Option<FxModelRecord> = conn
            .query_row(
                "SELECT node_id, kind, file_name, rel_path FROM fx_models WHERE node_id = ?1",
                params![node_id],
                |row| {
                    Ok(FxModelRecord {
                        node_id: row.get(0)?,
                        kind: row.get(1)?,
                        file_name: row.get(2)?,
                        rel_path: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(rec) = rec else { return Ok(None) };
        let bytes = fs::read(self.data_dir.join(&rec.rel_path))
            .map_err(|e| format!("No se pudo leer el modelo guardado: {e}"))?;
        Ok(Some((rec, bytes)))
    }

    pub fn remove_fx_model(&self, node_id: &str) -> Result<(), String> {
        {
            let conn = self.connect()?;
            conn.execute("DELETE FROM fx_models WHERE node_id = ?1", params![node_id])
                .map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_dir_all(self.data_dir.join("fx").join(node_id));
        Ok(())
    }

    /// Elimina modelos NAM/IR guardados cuyos nodos ya no están en la cadena
    /// activa, tanto de SQLite como de `<data_dir>/fx/`.
    pub fn prune_fx_models_except(&self, keep: &[String]) -> Result<(), String> {
        let keep: HashSet<&str> = keep.iter().map(String::as_str).collect();
        let records = self.list_fx_models()?;
        let mut removed = Vec::new();
        {
            let conn = self.connect()?;
            for rec in &records {
                if !keep.contains(rec.node_id.as_str()) {
                    conn.execute(
                        "DELETE FROM fx_models WHERE node_id = ?1",
                        params![rec.node_id],
                    )
                    .map_err(|e| e.to_string())?;
                    removed.push(rec.node_id.clone());
                }
            }
        }
        for id in removed {
            let _ = fs::remove_dir_all(self.data_dir.join("fx").join(id));
        }
        // También limpia carpetas de modelos que hayan quedado sin fila (p. ej.
        // tras un cierre inesperado) y no pertenezcan a nodos activos.
        if let Ok(entries) = fs::read_dir(self.data_dir.join("fx")) {
            for entry in entries.flatten() {
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                let name = entry.file_name().to_string_lossy().to_string();
                if is_dir && !keep.contains(name.as_str()) {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        Ok(())
    }

    /* ------------------------------ Almacenamiento ------------------------------ */

    pub fn storage_usage(&self) -> Result<StorageUsage, String> {
        let tabs_bytes = dir_size(&self.data_dir.join("tabs"));
        let audio_bytes = dir_size(&self.data_dir.join("audio"));
        let stems_bytes = dir_size(&self.data_dir.join("stems"));
        let synth_bytes = dir_size(&self.data_dir.join("synth"));
        let fx_bytes = dir_size(&self.data_dir.join("fx"));
        let mut db_bytes = 0u64;
        for name in ["library.db", "library.db-wal", "library.db-shm"] {
            if let Ok(meta) = fs::metadata(self.data_dir.join(name)) {
                db_bytes += meta.len();
            }
        }
        Ok(StorageUsage {
            tabs_bytes,
            audio_bytes,
            stems_bytes,
            synth_bytes,
            fx_bytes,
            db_bytes,
            total_bytes: tabs_bytes + audio_bytes + stems_bytes + synth_bytes + fx_bytes + db_bytes,
        })
    }

    pub fn clear_synth_cache(&self) -> Result<u64, String> {
        let synth_dir = self.data_dir.join("synth");
        let freed = dir_size(&synth_dir);
        if synth_dir.exists() {
            fs::remove_dir_all(&synth_dir)
                .map_err(|e| format!("No se pudo limpiar la caché de synth: {e}"))?;
        }
        Ok(freed)
    }

    /* --------------------------- Estadísticas de práctica --------------------------- */

    fn read_practice_stats(conn: &Connection, song_id: &str) -> Result<PracticeStats, String> {
        conn.query_row(
            "SELECT song_id, total_ms, sessions, max_speed, last_practiced_at FROM practice_stats WHERE song_id = ?1",
            params![song_id],
            |row| {
                Ok(PracticeStats {
                    song_id: row.get(0)?,
                    total_ms: row.get(1)?,
                    sessions: row.get(2)?,
                    max_speed: row.get(3)?,
                    last_practiced_at: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())
        .map(|opt| opt.unwrap_or_else(|| PracticeStats {
            song_id: song_id.to_string(),
            ..PracticeStats::default()
        }))
    }

    pub fn record_practice(
        &self,
        song_id: &str,
        delta_ms: i64,
        max_speed: f64,
        new_session: bool,
    ) -> Result<PracticeStats, String> {
        let conn = self.connect()?;
        if !self.song_exists(&conn, song_id)? {
            return Err("Canción no encontrada.".into());
        }
        let delta = delta_ms.clamp(0, 24 * 60 * 60 * 1000);
        let speed = if max_speed.is_finite() {
            max_speed.clamp(0.0, 4.0)
        } else {
            0.0
        };
        let sessions = if new_session { 1 } else { 0 };
        conn.execute(
            "INSERT INTO practice_stats (song_id, total_ms, sessions, max_speed, last_practiced_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(song_id) DO UPDATE SET
               total_ms = total_ms + excluded.total_ms,
               sessions = sessions + excluded.sessions,
               max_speed = MAX(max_speed, excluded.max_speed),
               last_practiced_at = excluded.last_practiced_at",
            params![song_id, delta, sessions, speed, now_ms()],
        )
        .map_err(|e| e.to_string())?;
        Self::read_practice_stats(&conn, song_id)
    }

    pub fn practice_stats(&self, song_id: &str) -> Result<PracticeStats, String> {
        let conn = self.connect()?;
        Self::read_practice_stats(&conn, song_id)
    }

    pub fn list_practice_stats(&self) -> Result<Vec<PracticeStats>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare("SELECT song_id, total_ms, sessions, max_speed, last_practiced_at FROM practice_stats")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PracticeStats {
                    song_id: row.get(0)?,
                    total_ms: row.get(1)?,
                    sessions: row.get(2)?,
                    max_speed: row.get(3)?,
                    last_practiced_at: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_songs(&self) -> Result<Vec<Song>, String> {
        let conn = self.connect()?;
        // Dos consultas (canciones + todas las pistas) en vez de una consulta
        // de pistas por cada canción.
        let mut songs = Vec::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT s.id, s.title, s.artist, s.tab_format, s.created_at,
                        EXISTS(SELECT 1 FROM song_audio a WHERE a.song_id = s.id),
                        EXISTS(SELECT 1 FROM stem_sets st WHERE st.song_id = s.id)
                     FROM songs s ORDER BY s.created_at DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)? != 0,
                        row.get::<_, i64>(6)? != 0,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (id, title, artist, tab_format, created_at, has_audio, has_stems) =
                    row.map_err(|e| e.to_string())?;
                songs.push(Song {
                    id,
                    title,
                    artist,
                    tab_format,
                    tracks: Vec::new(),
                    created_at,
                    has_audio,
                    has_stems,
                });
            }
        }
        let mut tracks_by_song: HashMap<String, Vec<TrackInfo>> = HashMap::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT song_id, id, idx, instrument, name, tuning, difficulty
                     FROM tracks ORDER BY song_id, idx",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        TrackInfo {
                            id: row.get(1)?,
                            idx: row.get(2)?,
                            instrument: row.get(3)?,
                            name: row.get(4)?,
                            tuning: row.get(5)?,
                            difficulty: row.get(6)?,
                        },
                    ))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (song_id, track) = row.map_err(|e| e.to_string())?;
                tracks_by_song.entry(song_id).or_default().push(track);
            }
        }
        for song in &mut songs {
            if let Some(tracks) = tracks_by_song.remove(&song.id) {
                song.tracks = tracks;
            }
        }
        Ok(songs)
    }

    pub fn import_tab(&self, input: ImportTabInput) -> Result<Song, String> {
        if input.data.is_empty() {
            return Err("El archivo de tab está vacío.".into());
        }
        let sha = format!("{:x}", Sha256::digest(&input.data));
        // Si el mismo archivo ya está en la biblioteca (p. ej. volver a importar
        // una descarga de Songsterr), reutiliza la canción existente y conserva
        // su progreso, rig asignado y stems.
        let existing_id: Option<String> = {
            let conn = self.connect()?;
            conn.query_row(
                "SELECT id FROM songs WHERE tab_sha256 = ?1 LIMIT 1",
                params![sha],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
        };
        if let Some(existing_id) = existing_id {
            if let Some(song) = self.list_songs()?.into_iter().find(|s| s.id == existing_id) {
                return Ok(song);
            }
        }
        let id = uuid::Uuid::new_v4().to_string();
        let tab_format = tab_format_from_name(&input.file_name);
        let file_name = sanitize_file_name(&input.file_name, &tab_format);
        let song_dir = self.data_dir.join("tabs").join(&id);
        fs::create_dir_all(&song_dir).map_err(|e| format!("No se pudo guardar el tab: {e}"))?;
        let stored_path = song_dir.join(&file_name);
        fs::write(&stored_path, &input.data)
            .map_err(|e| format!("No se pudo escribir el tab: {e}"))?;
        let title = if input.title.trim().is_empty() {
            "Sin título".to_string()
        } else {
            input.title.trim().to_string()
        };
        let artist = if input.artist.trim().is_empty() {
            "Artista desconocido".to_string()
        } else {
            input.artist.trim().to_string()
        };
        let created_at = now_ms();
        let rel_path = format!("tabs/{id}/{file_name}");

        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO songs (id, title, artist, tab_format, tab_path, tab_sha256, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, title, artist, tab_format, rel_path, sha, created_at],
        )
        .map_err(|e| e.to_string())?;
        let mut tracks = Vec::new();
        for (i, t) in input.tracks.iter().enumerate() {
            let track_id = uuid::Uuid::new_v4().to_string();
            let instrument = normalize_instrument(&t.instrument);
            let name = if t.name.trim().is_empty() {
                format!("Pista {}", i + 1)
            } else {
                t.name.trim().to_string()
            };
            tx.execute(
                "INSERT INTO tracks (id, song_id, idx, instrument, name, tuning, difficulty) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![track_id, id, i as i64, instrument, name, t.tuning, t.difficulty],
            )
            .map_err(|e| e.to_string())?;
            tracks.push(TrackInfo {
                id: track_id,
                idx: i as i64,
                instrument,
                name,
                tuning: t.tuning.clone(),
                difficulty: t.difficulty,
            });
        }
        if tracks.is_empty() {
            let track_id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO tracks (id, song_id, idx, instrument, name, tuning, difficulty) VALUES (?1, ?2, 0, 'guitar', 'Guitarra', NULL, NULL)",
                params![track_id, id],
            )
            .map_err(|e| e.to_string())?;
            tracks.push(TrackInfo {
                id: track_id,
                idx: 0,
                instrument: "guitar".into(),
                name: "Guitarra".into(),
                tuning: None,
                difficulty: None,
            });
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Song {
            id,
            title,
            artist,
            tab_format,
            tracks,
            created_at,
            has_audio: false,
            has_stems: false,
        })
    }

    pub fn get_tab_data(&self, id: &str) -> Result<TabData, String> {
        let conn = self.connect()?;
        let path: String = conn
            .query_row(
                "SELECT tab_path FROM songs WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|_| "Canción no encontrada.".to_string())?;
        let full = self.data_dir.join(path);
        let data = fs::read(&full).map_err(|e| format!("No se pudo leer el tab: {e}"))?;
        let file_name = full
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "tab.gp".into());
        Ok(TabData { file_name, data })
    }

    pub fn delete_song(&self, id: &str) -> Result<(), String> {
        {
            let conn = self.connect()?;
            let path: Option<String> = conn
                .query_row(
                    "SELECT tab_path FROM songs WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .ok();
            conn.execute("DELETE FROM songs WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            let _ = path;
        }
        let song_dir = self.data_dir.join("tabs").join(id);
        let _ = fs::remove_dir_all(&song_dir);
        let _ = fs::remove_dir_all(self.data_dir.join("audio").join(id));
        let _ = fs::remove_dir_all(self.data_dir.join("stems").join(id));
        // La caché de audio sintetizado de la tab también pertenece a la canción.
        let _ = fs::remove_dir_all(self.data_dir.join("synth").join(id));
        Ok(())
    }
}

/* ------------------------- Catálogo Songsterr ------------------------- */

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogTrack {
    pub instrument: String,
    pub name: Option<String>,
    pub difficulty: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSong {
    pub song_id: i64,
    pub title: String,
    pub artist: String,
    pub tracks: Vec<CatalogTrack>,
    pub default_track: i64,
    pub difficulty: Option<i64>,
    pub tuning: Option<Vec<i64>>,
    pub url: String,
    pub revision_id: Option<i64>,
}

pub(crate) fn stem_kind_order(kind: &str) -> usize {
    match kind {
        "vocals" => 0,
        "drums" => 1,
        "bass" => 2,
        "guitar" => 3,
        "piano" => 4,
        "other" => 5,
        "instrumental" => 6,
        _ => 9,
    }
}

/// Réplica de las reglas de slug que documenta la API pública de Songsterr.
pub fn slugify(value: &str) -> String {
    let mut out = String::new();
    for ch in value.to_lowercase().chars() {
        let c = match ch {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        };
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else if c == '-' || c == '/' || c.is_whitespace() {
            out.push('-');
        }
    }
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let trimmed = out.trim_matches('-').to_string();
    trimmed
        .strip_prefix("the-")
        .map(|s| s.to_string())
        .unwrap_or(trimmed)
}

fn note_name(midi: i64) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let idx = ((midi % 12) + 12) % 12;
    let octave = midi / 12 - 1;
    format!("{}{}", NAMES[idx as usize], octave)
}

pub fn format_tuning(tuning: &[i64]) -> String {
    let standard_guitar: [i64; 6] = [64, 59, 55, 50, 45, 40];
    let standard_bass: [i64; 4] = [43, 38, 33, 28];
    let eb_standard: [i64; 6] = [63, 58, 54, 49, 44, 39];
    let d_standard: [i64; 6] = [62, 57, 53, 48, 43, 38];
    let drop_d: [i64; 6] = [62, 57, 54, 50, 45, 38];
    if tuning == standard_guitar {
        "E standard".into()
    } else if tuning == standard_bass {
        "E standard 4c".into()
    } else if tuning == eb_standard {
        "E♭ standard".into()
    } else if tuning == d_standard {
        "D standard".into()
    } else if tuning == drop_d {
        "Drop D".into()
    } else {
        tuning
            .iter()
            .map(|n| note_name(*n))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

async fn fetch_catalog_page(
    client: &reqwest::Client,
    query: &str,
    inst: Option<&str>,
    difficulty: Option<u8>,
) -> Result<Vec<serde_json::Value>, String> {
    let mut params: Vec<(String, String)> = vec![
        ("pattern".into(), query.to_string()),
        ("size".into(), "24".into()),
    ];
    if let Some(i) = inst {
        params.push(("inst".into(), i.to_string()));
    }
    if let Some(d) = difficulty {
        params.push(("difficulty".into(), d.to_string()));
    }
    let res = client
        .get("https://www.songsterr.com/api/search")
        .query(&params)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("No se pudo consultar el catálogo: {e}"))?;
    if !res.status().is_success() {
        return Err(format!(
            "El catálogo respondió con estado {}.",
            res.status().as_u16()
        ));
    }
    let body: serde_json::Value = res
        .json()
        .await
        .map_err(|e| format!("Respuesta inválida del catálogo: {e}"))?;
    Ok(body
        .get("records")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default())
}

static CATALOG_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn catalog_client() -> Result<&'static reqwest::Client, String> {
    match CATALOG_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("MyGuitarHome/0.1.0 (Linux; desktop prototype)")
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| e.to_string())
    }) {
        Ok(client) => Ok(client),
        Err(err) => Err(err.clone()),
    }
}

/// Busca canciones en la API pública de Songsterr. Solo devuelve metadatos y el
/// enlace a la ficha; no descarga tabs ni automatiza el reproductor.
pub async fn search_catalog(
    query: &str,
    inst: Option<&str>,
    difficulty: Option<u8>,
) -> Result<Vec<CatalogSong>, String> {
    // Cliente HTTP reutilizado (pool TLS/DNS y configuración) entre búsquedas.
    let client = catalog_client()?;
    let records = fetch_catalog_page(client, query, inst, difficulty).await?;
    let mut songs = Vec::new();
    for rec in records {
        let Some(song_id) = rec.get("songId").and_then(|v| v.as_i64()) else {
            continue;
        };
        let title = rec
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let artist = rec
            .get("artist")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let default_track = rec
            .get("defaultTrack")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let revision_id = rec.get("revisionId").and_then(|v| v.as_i64());
        let empty = Vec::new();
        let raw_tracks = rec
            .get("tracks")
            .and_then(|v| v.as_array())
            .unwrap_or(&empty);
        let mut tracks = Vec::new();
        for t in raw_tracks {
            tracks.push(CatalogTrack {
                instrument: t
                    .get("instrument")
                    .and_then(|v| v.as_str())
                    .unwrap_or("other")
                    .to_lowercase(),
                name: t
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                difficulty: t.get("difficulty").and_then(|v| v.as_i64()),
            });
        }
        let default_track_info = raw_tracks.get(default_track as usize);
        let tuning: Option<Vec<i64>> = default_track_info
            .and_then(|t| t.get("tuning"))
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|n| n.as_i64()).collect())
            .filter(|v: &Vec<i64>| !v.is_empty());
        let difficulty = default_track_info
            .and_then(|t| t.get("difficulty"))
            .and_then(|v| v.as_i64())
            .or_else(|| {
                raw_tracks
                    .iter()
                    .filter_map(|t| t.get("difficulty").and_then(|v| v.as_i64()))
                    .min()
            });
        let slug = format!("{}-{}", slugify(&artist), slugify(&title));
        let mut url =
            format!("https://www.songsterr.com/a/wsa/{slug}-tab-s{song_id}t{default_track}");
        if let Some(rev) = revision_id {
            url.push_str(&format!("/r{rev}"));
        }
        songs.push(CatalogSong {
            song_id,
            title,
            artist,
            tracks,
            default_track,
            difficulty,
            tuning,
            url,
            revision_id,
        });
    }
    Ok(songs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("mgh-core-test-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn slugify_matches_songsterr_rules() {
        assert_eq!(slugify("The Beatles"), "beatles");
        assert_eq!(slugify("Let It Be"), "let-it-be");
        assert_eq!(slugify("AC/DC"), "ac-dc");
        assert_eq!(slugify("  Río de Barro!! "), "rio-de-barro");
    }

    #[test]
    fn tuning_names() {
        assert_eq!(format_tuning(&[64, 59, 55, 50, 45, 40]), "E standard");
        assert_eq!(format_tuning(&[43, 38, 33, 28]), "E standard 4c");
        assert_eq!(format_tuning(&[62, 57, 53, 48, 43, 38]), "D standard");
    }

    #[test]
    fn import_list_get_delete_roundtrip() {
        let dir = temp_dir();
        let lib = Library::new(dir.clone()).expect("library");
        let song = lib
            .import_tab(ImportTabInput {
                file_name: "../mi riff.gp5".into(),
                data: vec![1, 2, 3, 4],
                title: "Riff de prueba".into(),
                artist: "".into(),
                tracks: vec![
                    ImportTrack {
                        instrument: "guitar".into(),
                        name: "Guitarra".into(),
                        tuning: Some("E standard".into()),
                        difficulty: None,
                    },
                    ImportTrack {
                        instrument: "drums".into(),
                        name: "Batería".into(),
                        tuning: None,
                        difficulty: None,
                    },
                ],
            })
            .expect("import");
        assert_eq!(song.title, "Riff de prueba");
        assert_eq!(song.artist, "Artista desconocido");
        assert_eq!(song.tab_format, "gp5");
        assert_eq!(song.tracks.len(), 2);
        let list = lib.list_songs().expect("list");
        assert_eq!(list.len(), 1);
        let duplicate = lib
            .import_tab(ImportTabInput {
                file_name: "otro_nombre.gp5".into(),
                data: vec![1, 2, 3, 4],
                title: "Otro".into(),
                artist: "".into(),
                tracks: vec![],
            })
            .expect("duplicate");
        assert_eq!(
            duplicate.id, song.id,
            "importar el mismo archivo no duplica"
        );
        assert_eq!(lib.list_songs().expect("list-dedupe").len(), 1);
        let data = lib.get_tab_data(&song.id).expect("get");
        assert_eq!(data.data, vec![1, 2, 3, 4]);
        assert_eq!(data.file_name, "mi_riff.gp5");
        let synth_dir = dir.join("synth").join(&song.id);
        fs::create_dir_all(&synth_dir).unwrap();
        fs::write(synth_dir.join("track-0.wav"), b"fake").unwrap();
        lib.delete_song(&song.id).expect("delete");
        assert!(lib.list_songs().expect("list2").is_empty());
        assert!(!synth_dir.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn stems_roundtrip_and_flags() {
        let dir = temp_dir();
        let lib = Library::new(dir.clone()).expect("library");
        let song = lib
            .import_tab(ImportTabInput {
                file_name: "riff.gp5".into(),
                data: vec![1, 2, 3],
                title: "Riff".into(),
                artist: "Autor".into(),
                tracks: vec![],
            })
            .expect("import");
        let stems = vec![
            StemInfo {
                kind: "bass".into(),
                file_name: "bass.wav".into(),
            },
            StemInfo {
                kind: "vocals".into(),
                file_name: "vocals.wav".into(),
            },
        ];
        lib.save_stems(&song.id, "htdemucs_6s", "stems/x/htdemucs_6s", &stems)
            .expect("save stems");
        let list = lib.list_songs().expect("list");
        assert!(list[0].has_stems);
        assert!(!list[0].has_audio);
        let stored = lib.stem_set(&song.id).expect("set").expect("some");
        assert_eq!(stored.model_id, "htdemucs_6s");
        assert_eq!(
            stored
                .stems
                .iter()
                .map(|s| s.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["vocals", "bass"]
        );
        lib.clear_stems(&song.id).expect("clear");
        assert!(lib.stem_set(&song.id).expect("set2").is_none());
        assert!(!lib.list_songs().expect("list2")[0].has_stems);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn attach_audio_decodes_with_ffmpeg() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = temp_dir();
        let lib = Library::new(dir.clone()).expect("library");
        let song = lib
            .import_tab(ImportTabInput {
                file_name: "riff.musicxml".into(),
                data: vec![1, 2, 3],
                title: "Riff".into(),
                artist: "Autor".into(),
                tracks: vec![],
            })
            .expect("import");
        // WAV PCM 16 estéreo de 0.5 s a 22.05 kHz: ffmpeg debe normalizarlo.
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let spec = hound::WavSpec {
                channels: 2,
                sample_rate: 22050,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut writer = hound::WavWriter::new(&mut cursor, spec).expect("wav");
            for i in 0..11025u32 {
                let v = ((i as f32 * 0.1).sin() * 8000.0) as i16;
                writer.write_sample(v).unwrap();
                writer.write_sample(v).unwrap();
            }
            writer.finalize().expect("finalize");
        }
        let bytes = cursor.into_inner();
        let info = lib
            .attach_audio(&song.id, "mezcla de prueba.wav", &bytes)
            .expect("attach");
        assert_eq!(info.sample_rate, 44100);
        assert_eq!(info.channels, 2);
        assert!(
            (info.duration_ms - 500).abs() <= 5,
            "duration {}",
            info.duration_ms
        );
        assert_eq!(info.file_name, "mezcla_de_prueba.wav");
        let work = lib.audio_work_path(&song.id).expect("path").expect("some");
        assert!(work.exists());
        let spec = hound::WavReader::open(&work).expect("read").spec();
        assert_eq!(spec.sample_rate, 44100);
        assert_eq!(spec.channels, 2);
        assert!(lib.audio_info(&song.id).expect("info").is_some());
        assert!(lib.list_songs().expect("list")[0].has_audio);
        lib.remove_audio(&song.id).expect("remove");
        assert!(!work.exists());
        assert!(lib.audio_info(&song.id).expect("info2").is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn fx_models_roundtrip() {
        let dir = temp_dir();
        let lib = Library::new(dir.clone()).expect("library");
        lib.save_fx_model("node-1", "nam", "mi amp.nam", b"{\"a\":1}")
            .expect("save");
        lib.save_fx_model("node-2", "ir", "cab.wav", b"RIFF")
            .expect("save2");
        let list = lib.list_fx_models().expect("list");
        assert_eq!(list.len(), 2);
        let (rec, bytes) = lib.read_fx_model("node-1").expect("read").expect("some");
        assert_eq!(rec.kind, "nam");
        assert_eq!(rec.file_name, "mi_amp.nam");
        assert_eq!(bytes, b"{\"a\":1}");
        assert_eq!(rec.rel_path, "fx/node-1/mi_amp.nam");
        lib.remove_fx_model("node-1").expect("remove");
        assert!(lib.read_fx_model("node-1").expect("read2").is_none());
        assert_eq!(lib.list_fx_models().expect("list2").len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn practice_stats_accumulate() {
        let dir = temp_dir();
        let lib = Library::new(dir.clone()).expect("library");
        let song = lib
            .import_tab(ImportTabInput {
                file_name: "riff.gp5".into(),
                data: vec![1, 2, 3],
                title: "Riff".into(),
                artist: "".into(),
                tracks: vec![],
            })
            .expect("import");
        let empty = lib.practice_stats(&song.id).expect("empty");
        assert_eq!(empty.total_ms, 0);
        let s1 = lib
            .record_practice(&song.id, 60_000, 0.9, true)
            .expect("rec1");
        assert_eq!(s1.total_ms, 60_000);
        assert_eq!(s1.sessions, 1);
        assert!((s1.max_speed - 0.9).abs() < 1e-6);
        let s2 = lib
            .record_practice(&song.id, 30_000, 1.1, false)
            .expect("rec2");
        assert_eq!(s2.total_ms, 90_000);
        assert_eq!(s2.sessions, 1);
        assert!((s2.max_speed - 1.1).abs() < 1e-6);
        let s3 = lib
            .record_practice(&song.id, 5_000, 0.75, true)
            .expect("rec3");
        assert_eq!(s3.sessions, 2);
        assert!((s3.max_speed - 1.1).abs() < 1e-6);
        assert_eq!(lib.list_practice_stats().expect("list").len(), 1);
        assert!(lib.record_practice("no-existe", 1000, 1.0, true).is_err());
        lib.delete_song(&song.id).expect("delete");
        assert!(lib.list_practice_stats().expect("list2").is_empty());
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn prune_fx_models_and_storage_usage() {
        let dir = temp_dir();
        let lib = Library::new(dir.clone()).expect("library");
        lib.save_fx_model("keep", "nam", "a.nam", b"x")
            .expect("save");
        lib.save_fx_model("drop", "ir", "b.wav", b"y")
            .expect("save2");
        let orphan = dir.join("fx").join("orphan");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join("f"), b"z").unwrap();
        lib.prune_fx_models_except(&["keep".to_string(), "other-node".to_string()])
            .expect("prune");
        let list = lib.list_fx_models().expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].node_id, "keep");
        assert!(dir.join("fx/keep/a.nam").exists());
        assert!(!dir.join("fx/drop").exists());
        assert!(!orphan.exists());

        let synth = dir.join("synth").join("song");
        fs::create_dir_all(&synth).unwrap();
        fs::write(synth.join("track-0.wav"), vec![1u8; 1234]).unwrap();
        let usage = lib.storage_usage().expect("usage");
        assert_eq!(usage.synth_bytes, 1234);
        assert_eq!(
            usage.total_bytes,
            usage.tabs_bytes
                + usage.audio_bytes
                + usage.stems_bytes
                + usage.synth_bytes
                + usage.fx_bytes
                + usage.db_bytes
        );
        let freed = lib.clear_synth_cache().expect("clear synth");
        assert_eq!(freed, 1234);
        assert!(!synth.exists());
        let _ = fs::remove_dir_all(dir);
    }
}
