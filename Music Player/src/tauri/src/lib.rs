mod commands;
mod models;

use commands::register_commands;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            app.dialog()
                .message("Music Player is already running in the background. Only one instance can run at a time.")
                .title("Already Running")
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::Ok)
                .show(|_| {});
        }))
        .on_menu_event(|app, event| commands::tray::handle_menu_event(app, event))
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. }
                if window.label() == "main" || window.label() == "mini" =>
            {
                api.prevent_close();
                let _ = window.hide();
            }
            tauri::WindowEvent::Focused(false) if window.label() == "mini" => {
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            // Search
            commands::search::search,
            commands::search::search_soundcloud,
            commands::search::search_query,
            // Download
            commands::download::download,
            commands::download::cancel_download,
            commands::download::get_downloads,
            commands::download::preview_track,
            // Playback
            commands::playback::play,
            commands::playback::pause,
            commands::playback::resume,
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
            commands::library::import_files,
            commands::library::get_song_artwork,
            commands::library::backfill_unknown_artists,
            commands::library::export_to_folder,
            // Tray / mini panel
            commands::tray::toggle_mini_panel,
            commands::tray::hide_mini_panel,
            commands::tray::show_main_window,
            commands::tray::set_tray_autoplay_state,
        ])
        .setup(|app| {
            register_commands(app)?;
            // Tray failure must not abort startup: log and continue.
            if let Err(e) = commands::tray::init_tray(app.handle()) {
                eprintln!("failed to initialize tray: {}", e);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}