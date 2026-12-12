pub mod download;
pub mod library;
pub mod playback;
pub mod search;

use tauri::AppHandle;

pub fn register_commands(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let app_handle = app.handle().clone();
    
    // Initialize playback state
    playback::init_playback_state(&app_handle);
    
    // Initialize download manager
    download::init_download_manager(&app_handle);
    
    // Initialize library watcher
    library::init_library_watcher(&app_handle);
    
    Ok(())
}