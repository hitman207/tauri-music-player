mod commands;
mod models;

use commands::register_commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Err(e) = commands::tray::show_main_window_inner(app) {
                eprintln!("single-instance: failed to show main window: {}", e);
            }
        }))
        .on_menu_event(|app, event| commands::tray::handle_menu_event(app, event))
        .on_window_event(|window, event| {
            // Mini loses focus -> destroy its WebView2 so it does not stay resident.
            if let tauri::WindowEvent::Focused(false) = event {
                if window.label() == "mini" {
                    let _ = window.destroy();
                    commands::tray::trim_working_set();
                }
            }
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
            commands::playback::set_playback_queue,
            commands::playback::skip_track,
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
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| {
        // Closing the last window destroys it; keep running in the tray with playback alive.
        // A programmatic exit (tray Quit -> app.exit(0)) carries code Some(n) and is not blocked.
        if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
            api.prevent_exit();
            commands::tray::trim_working_set();
        }
    });
}