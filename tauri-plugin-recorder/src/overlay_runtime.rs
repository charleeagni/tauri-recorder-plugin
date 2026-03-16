// Default overlay app-relative URL; maps to index.html#overlay.
pub const DEFAULT_OVERLAY_URL: &str = "index.html#overlay";

const OVERLAY_WINDOW_LABEL: &str = "overlay";

// Dimensions for the spawned overlay window.
const OVERLAY_WIDTH: f64 = 300.0;
const OVERLAY_HEIGHT: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayRuntimePhase {
    Idle,
    Recording,
    Transcribing,
    Error,
}

// macOS: show/hide a plugin-owned NSPanel; spawn if not yet created.
#[cfg(target_os = "macos")]
pub fn sync_overlay_shell<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    phase: OverlayRuntimePhase,
    overlay_url: &str,
) {
    use tauri::Manager;

    let app_clone = app.clone();
    let url = overlay_url.to_string();

    let _ = app.run_on_main_thread(move || {
        // Get existing window or spawn a fresh one.
        let overlay_window = match app_clone.get_webview_window(OVERLAY_WINDOW_LABEL) {
            Some(w) => w,
            None => match spawn_overlay_window(&app_clone, &url) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("event=overlay_spawn_failed error={}", e);
                    return;
                }
            },
        };

        match phase {
            OverlayRuntimePhase::Recording | OverlayRuntimePhase::Transcribing => {
                position_overlay_window(&app_clone, &overlay_window);
                if let Err(e) = overlay_window.show() {
                    eprintln!("event=overlay_show_failed error={}", e);
                }
            }
            OverlayRuntimePhase::Idle | OverlayRuntimePhase::Error => {
                if let Err(e) = overlay_window.hide() {
                    eprintln!("event=overlay_hide_failed error={}", e);
                }
            }
        }
    });
}

// Non-macOS: overlay is a no-op.
#[cfg(not(target_os = "macos"))]
pub fn sync_overlay_shell<R: tauri::Runtime>(
    _app: &tauri::AppHandle<R>,
    _phase: OverlayRuntimePhase,
    _overlay_url: &str,
) {
}

// macOS: navigate existing overlay window to a new URL after mode change.
#[cfg(target_os = "macos")]
pub fn navigate_overlay_if_exists<R: tauri::Runtime>(app: &tauri::AppHandle<R>, url: &str) {
    use tauri::Manager;
    let url = url.to_string();

    if let Some(window) = app.get_webview_window(OVERLAY_WINDOW_LABEL) {
        let _ = app.run_on_main_thread(move || {
            let escaped = url.replace('\'', "\\'");
            let _ = window.eval(&format!("window.location.replace('{}');", escaped));
        });
    }
}

#[cfg(not(target_os = "macos"))]
pub fn navigate_overlay_if_exists<R: tauri::Runtime>(_app: &tauri::AppHandle<R>, _url: &str) {}

// macOS: spawn a new overlay WebviewWindow and configure it as an NSPanel.
#[cfg(target_os = "macos")]
fn spawn_overlay_window<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    url: &str,
) -> Result<tauri::WebviewWindow<R>, Box<dyn std::error::Error>> {
    use std::path::PathBuf;
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    // Split base path and fragment (hash).
    let (base_path, hash) = match url.split_once('#') {
        Some((b, h)) => (b, Some(h)),
        None => (url, None),
    };

    // Resolve URL: external if absolute, app-relative otherwise.
    let webview_url = if base_path.starts_with("http://") || base_path.starts_with("https://") {
        let full_url = if let Some(h) = hash {
            format!("{}#{}", base_path, h)
        } else {
            base_path.to_string()
        };
        WebviewUrl::External(full_url.parse()?)
    } else {
        WebviewUrl::App(PathBuf::from(base_path))
    };

    // Build transparent, frameless, non-resizable, hidden window.
    let window = WebviewWindowBuilder::new(app, OVERLAY_WINDOW_LABEL, webview_url)
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .inner_size(OVERLAY_WIDTH, OVERLAY_HEIGHT)
        .build()?;

    // If a hash was provided, ensure it is applied to the location.
    if let Some(h) = hash {
        let _ = window.eval(&format!("window.location.hash = '{}';", h));
    }

    // Apply NSPanel configuration immediately after spawn.
    configure_nspanel(&window);

    Ok(window)
}

// macOS: convert WebviewWindow to a non-activating floating NSPanel.
// `#[allow(deprecated)]` suppresses warnings from the cocoa crate re-exported by tauri-nspanel v1.
#[cfg(target_os = "macos")]
#[allow(deprecated)]
fn configure_nspanel<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    use tauri_nspanel::{
        cocoa::appkit::NSWindowCollectionBehavior,
        WebviewWindowExt,
    };

    let panel = match window.to_panel() {
        Ok(p) => p,
        Err(e) => {
            // Degradation: recording lifecycle unaffected by NSPanel failure.
            eprintln!("event=nspanel_configure_failed error={:?}", e);
            return;
        }
    };

    // NSFloatWindowLevel = 4: above normal windows, below system overlays.
    panel.set_level(4);

    // NSWindowStyleMaskNonActivatingPanel = 1 << 7: overlay never steals keyboard focus.
    panel.set_style_mask(1 << 7);

    // Visible on all workspaces; stationary during Exposé/Mission Control.
    panel.set_collection_behaviour(
        NSWindowCollectionBehavior::NSWindowCollectionBehaviorCanJoinAllSpaces
            | NSWindowCollectionBehavior::NSWindowCollectionBehaviorStationary,
    );
}

// macOS: center overlay horizontally above taskbar on the cursor's monitor.
#[cfg(target_os = "macos")]
fn position_overlay_window<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    overlay_window: &tauri::WebviewWindow<R>,
) {
    use tauri::{PhysicalPosition, Position};

    const DEFAULT_OVERLAY_BOTTOM_MARGIN_PX: i32 = 120;

    let Ok(window_size) = overlay_window.outer_size() else {
        return;
    };

    let monitor_at_cursor = app.cursor_position().ok().and_then(|cursor| {
        app.available_monitors().ok().and_then(|monitors| {
            // Try physical then logical coordinate matching.
            let contains_point = |monitor: &tauri::Monitor, use_logical_bounds: bool| {
                let position = monitor.position();
                let size = monitor.size();
                let scale = monitor.scale_factor().max(1.0);

                let left = if use_logical_bounds { position.x as f64 / scale } else { position.x as f64 };
                let top = if use_logical_bounds { position.y as f64 / scale } else { position.y as f64 };
                let right = left + if use_logical_bounds { size.width as f64 / scale } else { size.width as f64 };
                let bottom = top + if use_logical_bounds { size.height as f64 / scale } else { size.height as f64 };

                cursor.x >= left && cursor.x < right && cursor.y >= top && cursor.y < bottom
            };

            let squared_distance = |monitor: &tauri::Monitor| {
                let position = monitor.position();
                let size = monitor.size();
                let scale = monitor.scale_factor().max(1.0);
                
                let physical_center = (
                    position.x as f64 + (size.width as f64 / 2.0),
                    position.y as f64 + (size.height as f64 / 2.0),
                );
                let logical_center = (
                    position.x as f64 / scale + (size.width as f64 / scale / 2.0),
                    position.y as f64 / scale + (size.height as f64 / scale / 2.0),
                );
                
                let physical_distance = (cursor.x - physical_center.0).powi(2) + (cursor.y - physical_center.1).powi(2);
                let logical_distance = (cursor.x - logical_center.0).powi(2) + (cursor.y - logical_center.1).powi(2);
                
                physical_distance.min(logical_distance)
            };

            let physical_match = monitors.iter().find(|m| contains_point(m, false)).cloned();
            let logical_match = monitors.iter().find(|m| contains_point(m, true)).cloned();
            let nearest_match = monitors.iter().min_by(|a, b| squared_distance(a).total_cmp(&squared_distance(b))).cloned();

            app.monitor_from_point(cursor.x, cursor.y)
                .ok()
                .flatten()
                .or(physical_match)
                .or(logical_match)
                .or(nearest_match)
        })
    });

    let target_monitor = monitor_at_cursor
        .or_else(|| overlay_window.current_monitor().ok().flatten())
        .or_else(|| overlay_window.primary_monitor().ok().flatten());

    let Some(monitor) = target_monitor else {
        return;
    };

    let work_area = monitor.work_area();
    let x = work_area.position.x + ((work_area.size.width as i32 - window_size.width as i32) / 2);
    let y = (work_area.position.y + work_area.size.height as i32
        - window_size.height as i32
        - DEFAULT_OVERLAY_BOTTOM_MARGIN_PX)
        .max(work_area.position.y);

    if let Err(e) = overlay_window.set_position(Position::Physical(PhysicalPosition::new(x, y))) {
        eprintln!("event=overlay_position_failed error={}", e);
    }
}
