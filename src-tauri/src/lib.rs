use mgh_audio::AudioEngine;
use mgh_core::{CatalogSong, ImportTabInput, Library, Song, TabData};
use tauri::{Manager, State};

struct AppState {
    library: Library,
    audio: AudioEngine,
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
fn start_input_meter(
    state: State<AppState>,
    device: Option<String>,
    gain: Option<f32>,
) -> Result<(), String> {
    state.audio.start_input(device, gain.unwrap_or(1.0))
}

#[tauri::command]
fn stop_input_meter(state: State<AppState>) {
    state.audio.stop_input();
}

#[tauri::command]
fn get_input_level(state: State<AppState>) -> f32 {
    state.audio.level()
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
            app.manage(AppState {
                library,
                audio: AudioEngine::new(),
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
            start_input_meter,
            stop_input_meter,
            get_input_level,
            app_info
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar My Guitar Home");
}
