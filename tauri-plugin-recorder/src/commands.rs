use tauri::{AppHandle, command, Runtime};

use crate::models::*;
use crate::Result;
use crate::RecorderExt;

#[command]
pub(crate) async fn initialize_runtime<R: Runtime>(
    app: AppHandle<R>,
) -> Result<InitializeRuntimeResponse> {
    app.recorder().initialize_runtime()
}

#[command]
pub(crate) async fn start_recording<R: Runtime>(
    app: AppHandle<R>,
    delivery_mode: Option<DeliveryMode>,
    destination_override: Option<OutputDestination>,
    trigger_source: Option<TriggerSource>,
) -> Result<StartRecordingResponse> {
    app.recorder().start_recording(
        delivery_mode.unwrap_or_default(),
        destination_override,
        trigger_source.unwrap_or_default(),
    )
}

#[command]
pub(crate) async fn stop_recording<R: Runtime>(
    app: AppHandle<R>,
    session_id: Option<String>,
) -> Result<StopRecordingResponse> {
    app.recorder().stop_recording(session_id)
}

#[command]
pub(crate) async fn set_hotkey_bindings<R: Runtime>(
    app: AppHandle<R>,
    push_to_talk_shortcut: Option<String>,
    toggle_shortcut: Option<String>,
) -> Result<SetHotkeyBindingsResponse> {
    app.recorder().set_hotkey_bindings(push_to_talk_shortcut, toggle_shortcut)
}

#[command]
pub(crate) async fn capture_hotkey<R: Runtime>(
    app: AppHandle<R>,
    timeout_ms: Option<u64>,
) -> Result<CaptureHotkeyResponse> {
    app.recorder().capture_hotkey(timeout_ms.unwrap_or(20000))
}

#[command]
pub(crate) async fn get_runtime_state<R: Runtime>(
    app: AppHandle<R>,
) -> Result<GetRuntimeStateResponse> {
    app.recorder().get_runtime_state()
}

#[command]
pub(crate) async fn set_output_destination<R: Runtime>(
    app: AppHandle<R>,
    policy: DestinationPolicy,
    base_dir: Option<String>,
    subdir: Option<String>,
    file_pattern: Option<String>,
) -> Result<ConfigDestinationResponse> {
    app.recorder().set_output_destination(policy, base_dir, subdir, file_pattern)
}

#[command]
pub(crate) async fn get_output_destination<R: Runtime>(
    app: AppHandle<R>,
) -> Result<ConfigDestinationResponse> {
    app.recorder().get_output_destination()
}
