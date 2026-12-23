use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

fn build_tray_menu<R: tauri::Runtime>(
    app: &AppHandle<R>,
    autoplay_on: bool,
) -> Result<Menu<R>, String> {
    let open_item =
        MenuItem::with_id(app, "tray-open", "Open Music Player", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let autoplay_item = MenuItem::with_id(
        app,
        "tray-autoplay",
        if autoplay_on { "Auto Play: On" } else { "Auto Play: Off" },
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let toggle_item =
        MenuItem::with_id(app, "tray-toggle-playback", "Play/Pause", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let separator = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let quit_item = MenuItem::with_id(app, "tray-quit", "Quit", true, None::<&str>)
        .map_err(|e| e.to_string())?;

    Menu::with_items(
        app,
        &[&open_item, &autoplay_item, &toggle_item, &separator, &quit_item],
    )
    .map_err(|e| e.to_string())
}

/// Build the system tray icon and its context menu.
///
/// The menu handler is registered globally on the Tauri `Builder`
/// (see `lib.rs`), not here, so it only fires once — registering it on
/// this builder as well would invoke it twice per event.
pub fn init_tray(app: &AppHandle) -> Result<(), String> {
    let menu = build_tray_menu(app, true)?;

    // NOTE: in Tauri 2.13 `TrayIconBuilder::with_id` is an associated
    // constructor (`TrayIconBuilder::with_id(id)`), not an instance method
    // on `TrayIconBuilder::new()`.
    let builder = TrayIconBuilder::with_id("main-tray")
        .icon(tauri::include_image!("icons/32x32.png"))
        .menu(&menu)
        .tooltip("Music Player")
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(true)
        .on_tray_icon_event(|tray, event| {
            // `on_tray_icon_event` on the builder receives `&TrayIcon`;
            // the app handle is available via `tray.app_handle()`.
            if let TrayIconEvent::Click {
                position,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_mini_positioned(
                    tray.app_handle(),
                    Some((position.x, position.y)),
                );
            }
        });

    if let Err(e) = builder.build(app) {
        let msg = format!("failed to build tray icon: {}", e);
        eprintln!("init_tray: {}", msg);
        return Err(msg);
    }

    Ok(())
}

/// Toggle the mini panel: hide it if visible, otherwise position it at
/// the bottom-right of the relevant monitor and show it. `click_pos` is
/// the (physical) tray-click position, used to pick the monitor.
pub fn toggle_mini_positioned(app: &AppHandle, click_pos: Option<(f64, f64)>) {
    let Some(mini) = app.get_webview_window("mini") else {
        return;
    };

    if mini.is_visible().unwrap_or(false) {
        let _ = mini.hide();
    } else {
        position_mini(app, &mini, click_pos);
        let _ = mini.show();
        let _ = mini.unminimize();
        let _ = mini.set_focus();
    }
}

/// Position `mini` in the bottom-right corner of its monitor's work
/// area (the monitor under `click_pos`, else the primary monitor),
/// clamped so the window stays fully inside the work area.
fn position_mini(app: &AppHandle, mini: &WebviewWindow, click_pos: Option<(f64, f64)>) {
    let monitor = click_pos
        .and_then(|(x, y)| app.monitor_from_point(x, y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };

    let wa = monitor.work_area(); // &PhysicalRect<i32, u32>
    let scale = monitor.scale_factor();
    let margin = (12.0 * scale) as i32;

    // Fall back to the mini panel's logical size (336x320) if the window
    // size cannot be read (e.g. while it is still hidden on some platforms).
    let size = mini.outer_size().unwrap_or_else(|_| {
        PhysicalSize::new((336.0 * scale) as u32, (320.0 * scale) as u32)
    });

    let wa_x = wa.position.x;
    let wa_y = wa.position.y;
    let wa_w = wa.size.width as i32;
    let wa_h = wa.size.height as i32;

    let x = wa_x + wa_w - size.width as i32 - margin;
    let y = wa_y + wa_h - size.height as i32 - margin;

    // Clamp inside the work area. The max bounds use `.max(origin)` so the
    // clamp range stays valid even if the window is larger than the area.
    let max_x = (wa_x + wa_w - size.width as i32).max(wa_x);
    let max_y = (wa_y + wa_h - size.height as i32).max(wa_y);
    let x = x.clamp(wa_x, max_x);
    let y = y.clamp(wa_y, max_y);

    let _ = mini.set_position(PhysicalPosition::new(x, y));
}

#[tauri::command]
pub async fn toggle_mini_panel(app: AppHandle) -> Result<bool, String> {
    let mini = app
        .get_webview_window("mini")
        .ok_or_else(|| "mini window not found".to_string())?;

    if mini.is_visible().unwrap_or(false) {
        mini.hide().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        position_mini(&app, &mini, None);
        mini.show().map_err(|e| e.to_string())?;
        mini.unminimize().map_err(|e| e.to_string())?;
        mini.set_focus().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
pub async fn hide_mini_panel(app: AppHandle) -> Result<(), String> {
    // Idempotent: hiding a panel that does not exist yet is a no-op.
    if let Some(mini) = app.get_webview_window("mini") {
        mini.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_tray_autoplay_state(app: AppHandle, enabled: bool) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let menu = build_tray_menu(&app, enabled)?;
        tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn show_main_window(app: AppHandle) -> Result<(), String> {
    show_main_window_inner(&app)
}

fn show_main_window_inner(app: &AppHandle) -> Result<(), String> {
    if let Some(mini) = app.get_webview_window("mini") {
        let _ = mini.hide();
    }

    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    main.show().map_err(|e| e.to_string())?;
    main.unminimize().map_err(|e| e.to_string())?;
    main.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

/// Global menu handler, registered once on the Tauri `Builder` in `lib.rs`.
pub fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    let id: &str = event.id().as_ref();
    match id {
        "tray-open" => {
            if let Err(e) = show_main_window_inner(app) {
                eprintln!("tray-open: failed to show main window: {}", e);
            }
        }
        "tray-autoplay" => {
            if let Err(e) = app.emit_to("main", "tray-autoplay", ()) {
                eprintln!("tray-autoplay: failed to notify main window: {}", e);
            }
        }
        "tray-toggle-playback" => crate::commands::playback::toggle_playback(app),
        "tray-quit" => app.exit(0),
        _ => {}
    }
}
