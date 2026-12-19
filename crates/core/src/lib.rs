//! Núcleo local de My Guitar Home: biblioteca SQLite, importación de tabs y
//! búsqueda en el catálogo público de Songsterr (solo búsqueda + enlace).

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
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

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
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

pub struct Library {
    data_dir: PathBuf,
}

impl Library {
    pub fn new(data_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(data_dir.join("tabs"))
            .map_err(|e| format!("No se pudo crear la carpeta de datos: {e}"))?;
        let library = Self { data_dir };
        library.init()?;
        Ok(library)
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    fn connect(&self) -> Result<Connection, String> {
        let conn = Connection::open(self.data_dir.join("library.db")).map_err(|e| e.to_string())?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
            .map_err(|e| e.to_string())?;
        Ok(conn)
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
            CREATE INDEX IF NOT EXISTS idx_tracks_song ON tracks(song_id, idx);",
        )
        .map_err(|e| e.to_string())
    }

    pub fn list_songs(&self) -> Result<Vec<Song>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare("SELECT id, title, artist, tab_format, created_at FROM songs ORDER BY created_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut songs = Vec::new();
        for row in rows {
            let (id, title, artist, tab_format, created_at) = row.map_err(|e| e.to_string())?;
            let tracks = self.tracks_for(&conn, &id)?;
            songs.push(Song {
                id,
                title,
                artist,
                tab_format,
                tracks,
                created_at,
            });
        }
        Ok(songs)
    }

    fn tracks_for(&self, conn: &Connection, song_id: &str) -> Result<Vec<TrackInfo>, String> {
        let mut stmt = conn
            .prepare("SELECT id, idx, instrument, name, tuning, difficulty FROM tracks WHERE song_id = ?1 ORDER BY idx")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![song_id], |row| {
                Ok(TrackInfo {
                    id: row.get(0)?,
                    idx: row.get(1)?,
                    instrument: row.get(2)?,
                    name: row.get(3)?,
                    tuning: row.get(4)?,
                    difficulty: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn import_tab(&self, input: ImportTabInput) -> Result<Song, String> {
        if input.data.is_empty() {
            return Err("El archivo de tab está vacío.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let tab_format = tab_format_from_name(&input.file_name);
        let file_name = sanitize_file_name(&input.file_name, &tab_format);
        let song_dir = self.data_dir.join("tabs").join(&id);
        fs::create_dir_all(&song_dir).map_err(|e| format!("No se pudo guardar el tab: {e}"))?;
        let stored_path = song_dir.join(&file_name);
        fs::write(&stored_path, &input.data)
            .map_err(|e| format!("No se pudo escribir el tab: {e}"))?;
        let sha = format!("{:x}", Sha256::digest(&input.data));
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
        let song_dir = self.data_dir.join("tabs").join(id);
        let _ = fs::remove_dir_all(&song_dir);
        let _ = path;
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

/// Busca canciones en la API pública de Songsterr. Solo devuelve metadatos y el
/// enlace a la ficha; no descarga tabs ni automatiza el reproductor.
pub async fn search_catalog(
    query: &str,
    inst: Option<&str>,
    difficulty: Option<u8>,
) -> Result<Vec<CatalogSong>, String> {
    let client = reqwest::Client::builder()
        .user_agent("MyGuitarHome/0.1.0 (Linux; desktop prototype)")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let records = fetch_catalog_page(&client, query, inst, difficulty).await?;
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
        let data = lib.get_tab_data(&song.id).expect("get");
        assert_eq!(data.data, vec![1, 2, 3, 4]);
        assert_eq!(data.file_name, "mi_riff.gp5");
        lib.delete_song(&song.id).expect("delete");
        assert!(lib.list_songs().expect("list2").is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
