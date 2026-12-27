use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// Set once the mini webview receives focus while visible. WebView2 emits a
/// synthetic focus-loss during window show/activation; without this gate the
/// `Focused(false)` handler would destroy the panel before it ever stays visible.
static MINI_ARMED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
mod working_set {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
    }

    #[link(name = "psapi")]
    extern "system" {
        fn EmptyWorkingSet(h_process: *mut c_void) -> i32;
    }

    pub fn trim() {
        // SAFETY: both calls only touch this process's working set; failure is harmless.
        unsafe {
            let _ = EmptyWorkingSet(GetCurrentProcess());
        }
    }
}

/// Best-effort trim of this process's working set after WebViews are destroyed.
pub fn trim_working_set() {
    #[cfg(windows)]
    working_set::trim();
}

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

/// Toggle the mini panel: destroy it if visible, otherwise create/position it at
/// the bottom-right of the relevant monitor and show it. `click_pos` is
/// the (physical) tray-click position, used to pick the monitor.
pub fn toggle_mini_positioned(app: &AppHandle, click_pos: Option<(f64, f64)>) {
    if let Some(mini) = app.get_webview_window("mini") {
        if mini.is_visible().unwrap_or(false) {
            let _ = mini.destroy();
            trim_working_set();
        } else {
            let _ = present_mini(app, &mini, click_pos);
        }
        return;
    }

    // Create off the event-loop thread: WebView2 creation deadlocks on Windows
    // when invoked synchronously from a main-thread menu/tray/single-instance callback.
    let app = app.clone();
    std::thread::spawn(move || {
        let result = ensure_mini_window(&app).and_then(|mini| present_mini(&app, &mini, click_pos));
        if let Err(e) = result {
            eprintln!("toggle_mini_positioned: failed to open mini window: {}", e);
        }
    });
}

/// Lazily build the mini window (it is not declared in tauri.conf.json so no
/// WebView2 stays resident while the panel is closed).
fn ensure_mini_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(mini) = app.get_webview_window("mini") {
        return Ok(mini);
    }
    MINI_ARMED.store(false, Ordering::SeqCst);
    tauri::WebviewWindowBuilder::new(app, "mini", tauri::WebviewUrl::App("index.html".into()))
        .title("")
        .inner_size(336.0, 320.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        // Hidden at build: wry would MoveFocus the webview and emit a spurious
        // GotFocus/LostFocus pair while the window is not shown yet.
        .focused(false)
        .build()
        .map_err(|e| e.to_string())
}

/// Dismiss the mini panel when it genuinely loses focus (user clicked elsewhere),
/// freeing its WebView2. Focus loss before it was ever shown+focused is ignored.
pub fn handle_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() != "mini" {
        return;
    }
    match event {
        tauri::WindowEvent::Focused(true) => {
            if window.is_visible().unwrap_or(false) {
                MINI_ARMED.store(true, Ordering::SeqCst);
            }
        }
        tauri::WindowEvent::Focused(false) => {
            if MINI_ARMED.swap(false, Ordering::SeqCst) && window.is_visible().unwrap_or(false) {
                let _ = window.destroy();
                trim_working_set();
            }
        }
        _ => {}
    }
}

fn present_mini(
    app: &AppHandle,
    mini: &WebviewWindow,
    click_pos: Option<(f64, f64)>,
) -> Result<(), String> {
    position_mini(app, mini, click_pos);
    mini.show().map_err(|e| e.to_string())?;
    mini.unminimize().map_err(|e| e.to_string())?;
    mini.set_focus().map_err(|e| e.to_string())?;
    Ok(())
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
    if let Some(mini) = app.get_webview_window("mini") {
        if mini.is_visible().unwrap_or(false) {
            mini.destroy().map_err(|e| e.to_string())?;
            trim_working_set();
            return Ok(false);
        }
        present_mini(&app, &mini, None)?;
        return Ok(true);
    }

    let mini = ensure_mini_window(&app)?;
    present_mini(&app, &mini, None)?;
    Ok(true)
}

#[tauri::command]
pub async fn hide_mini_panel(app: AppHandle) -> Result<(), String> {
    // Idempotent: destroying a panel that does not exist is a no-op.
    if let Some(mini) = app.get_webview_window("mini") {
        mini.destroy().map_err(|e| e.to_string())?;
        trim_working_set();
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

/// Create the main window if it was destroyed, then show and focus it.
/// Call from a non-event-loop thread on Windows (WebView2 creation deadlocks otherwise).
pub fn ensure_main_window(app: &AppHandle) -> Result<(), String> {
    let main = match app.get_webview_window("main") {
        Some(main) => main,
        None => tauri::WebviewWindowBuilder::new(
            app,
            "main",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title("Music Player")
        .inner_size(1280.0, 800.0)
        .min_inner_size(1024.0, 700.0)
        .resizable(true)
        .build()
        .map_err(|e| e.to_string())?,
    };
    main.show().map_err(|e| e.to_string())?;
    main.unminimize().map_err(|e| e.to_string())?;
    main.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn show_main_window_inner(app: &AppHandle) -> Result<(), String> {
    if let Some(mini) = app.get_webview_window("mini") {
        let _ = mini.destroy();
        trim_working_set();
    }

    if app.get_webview_window("main").is_some() {
        return ensure_main_window(app);
    }

    // Recreate off the event-loop thread: WebView2 window creation deadlocks on
    // Windows when called from a main-thread callback (menu, tray, single-instance).
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = ensure_main_window(&app) {
            eprintln!("show_main_window_inner: failed to create main window: {}", e);
        }
    });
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
