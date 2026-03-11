#[cfg(target_os = "macos")]
use tauri::{AppHandle, Manager, PhysicalPosition, Position, Runtime, WebviewWindow};
#[cfg(not(target_os = "macos"))]
use tauri::{AppHandle, Runtime};

const DEFAULT_OVERLAY_BOTTOM_MARGIN_PX: i32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayRuntimePhase {
    Idle,
    Recording,
    Transcribing,
    Error,
}

#[cfg(target_os = "macos")]
const OVERLAY_WINDOW_LABEL: &str = "overlay";

#[cfg(target_os = "macos")]
pub fn sync_overlay_shell<R: Runtime>(app: &AppHandle<R>, phase: OverlayRuntimePhase) {
    let Some(overlay_window) = app.get_webview_window(OVERLAY_WINDOW_LABEL) else {
        return;
    };

    match phase {
        OverlayRuntimePhase::Recording | OverlayRuntimePhase::Transcribing => {
            position_overlay_window(app, &overlay_window);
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
}

#[cfg(not(target_os = "macos"))]
pub fn sync_overlay_shell<R: Runtime>(_app: &AppHandle<R>, _phase: OverlayRuntimePhase) {}

#[cfg(target_os = "macos")]
fn position_overlay_window<R: Runtime>(app: &AppHandle<R>, overlay_window: &WebviewWindow<R>) {
    let Ok(window_size) = overlay_window.outer_size() else {
        return;
    };

    let monitor_at_cursor = app.cursor_position().ok().and_then(|cursor| {
        app.available_monitors().ok().and_then(|monitors| {
            let contains_point = |monitor: &tauri::Monitor, use_logical_bounds: bool| {
                let position = monitor.position();
                let size = monitor.size();
                let scale_factor = monitor.scale_factor().max(1.0);

                let left = if use_logical_bounds {
                    position.x as f64 / scale_factor
                } else {
                    position.x as f64
                };
                let top = if use_logical_bounds {
                    position.y as f64 / scale_factor
                } else {
                    position.y as f64
                };
                let right = if use_logical_bounds {
                    left + (size.width as f64 / scale_factor)
                } else {
                    left + size.width as f64
                };
                let bottom = if use_logical_bounds {
                    top + (size.height as f64 / scale_factor)
                } else {
                    top + size.height as f64
                };

                cursor.x >= left && cursor.x < right && cursor.y >= top && cursor.y < bottom
            };

            let physical_match = monitors
                .iter()
                .find(|monitor| contains_point(monitor, false))
                .cloned();
            let logical_match = monitors
                .iter()
                .find(|monitor| contains_point(monitor, true))
                .cloned();

            app.monitor_from_point(cursor.x, cursor.y)
                .ok()
                .flatten()
                .or(physical_match)
                .or(logical_match)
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
