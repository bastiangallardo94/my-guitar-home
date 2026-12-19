use mgh_audio::{AudioEngine, EngineInfo, FxNodeSpec, Levels, PlayerInfo};
use mgh_core::{
    AudioInfo, CatalogSong, ImportTabInput, Library, Song, StemConfig, StemJobStatus, StemManager,
    TabData,
};
use std::path::PathBuf;
use tauri::ipc::{InvokeBody, Request};
use tauri::{Manager, State};

struct AppState {
    library: Library,
    audio: AudioEngine,
    stems: StemManager,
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
/// `worker/.venv`; se puede sobrescribir con MGH_WORKER_DIR, MGH_WORKER_PYTHON
/// o MGH_MODELS_DIR.
fn resolve_worker_config() -> StemConfig {
    let repo_worker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("worker");
    let worker_dir = std::env::var_os("MGH_WORKER_DIR")
        .map(PathBuf::from)
        .unwrap_or(repo_worker);
    let script = worker_dir.join("mgh_worker.py");
    let default_python = if cfg!(windows) {
        worker_dir.join(".venv").join("Scripts").join("python.exe")
    } else {
        worker_dir.join(".venv").join("bin").join("python")
    };
    let python = std::env::var_os("MGH_WORKER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or(default_python);
    let models_dir = std::env::var_os("MGH_MODELS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| worker_dir.join("models"));
    StemConfig {
        python,
        script,
        models_dir,
    }
}

#[tauri::command]
fn list_songs(state: State<AppState>) -> Result<Vec<Song>, String> {
    state.library.list_songs()
}

#[tauri::command]
fn import_tab(state: State<AppState>, input: ImportTabInput) -> Result<Song, String> {
    state.library.import_tab(input)
}

#[tauri::command]
fn get_tab_data(state: State<AppState>, id: String) -> Result<TabData, String> {
    state.library.get_tab_data(&id)
}

#[tauri::command]
fn delete_song(state: State<AppState>, id: String) -> Result<(), String> {
    state.stems.reset(&id);
    state.audio.clear_stems();
    state.library.delete_song(&id)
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

#[tauri::command]
fn set_audio_gains(state: State<AppState>, input_gain: f32, master_gain: f32) {
    state.audio.set_gains(input_gain, master_gain);
}

#[tauri::command]
fn set_fx_chain(state: State<AppState>, nodes: Vec<FxNodeSpec>) -> Result<(), String> {
    state.audio.set_fx_chain(&nodes)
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
fn attach_audio(state: State<AppState>, request: Request<'_>) -> Result<AudioInfo, String> {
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
        InvokeBody::Raw(bytes) => bytes.as_slice(),
        InvokeBody::Json(_) => {
            return Err("Se esperaba el audio como cuerpo binario de la petición.".into())
        }
    };
    state.stems.reset(&song_id);
    state.audio.clear_stems();
    state.library.attach_audio(&song_id, &file_name, bytes)
}

#[tauri::command]
fn remove_audio(state: State<AppState>, song_id: String) -> Result<(), String> {
    state.stems.reset(&song_id);
    state.audio.clear_stems();
    state.library.remove_audio(&song_id)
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
fn clear_stems(state: State<AppState>, song_id: String) -> Result<(), String> {
    state.audio.clear_stems();
    state.stems.clear_stems(&song_id)
}

#[tauri::command]
fn load_song_stems(state: State<AppState>, song_id: String) -> Result<PlayerInfo, String> {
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
    state.audio.load_stems(&files)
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
        .setup(|app| {
            let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let library = Library::new(data_dir)?;
            let stems = StemManager::new(library.clone(), resolve_worker_config());
            app.manage(AppState {
                library,
                audio: AudioEngine::new(),
                stems,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_songs,
            import_tab,
            get_tab_data,
            delete_song,
            search_catalog,
            list_audio_devices,
            start_audio,
            stop_audio,
            audio_status,
            audio_levels,
            set_audio_gains,
            set_fx_chain,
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
            seek_stems,
            set_stem_gain,
            set_stem_mute,
            set_stem_solo,
            set_stem_speed,
            app_info
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar My Guitar Home");
}
