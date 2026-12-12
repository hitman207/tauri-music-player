mod commands;
mod models;

use commands::register_commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            // Search
            commands::search::search,
            commands::search::search_soundcloud,
            // Download
            commands::download::download,
            commands::download::cancel_download,
            commands::download::get_downloads,
            // Playback
            commands::playback::play,
            commands::playback::pause,
            commands::playback::stop,
            commands::playback::set_volume,
            commands::playback::get_volume,
            commands::playback::get_duration,
            commands::playback::get_position,
            commands::playback::seek,
            commands::playback::get_state,
            // Library
            commands::library::scan_folder,
            commands::library::add_to_library,
            commands::library::get_library,
            commands::library::remove_from_library,
            commands::library::get_song,
        ])
        .setup(|app| {
            register_commands(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .error("error while running tauri application");
}