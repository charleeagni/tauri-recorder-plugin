use tauri::{AppHandle, command, Runtime};

use crate::models::*;
use crate::Result;
use crate::RecorderExt;

#[command]
pub(crate) async fn initialize_recorder_runtime<R: Runtime>(
    app: AppHandle<R>,
) -> Result<InitializeRuntimeResponse> {
    app.recorder().initialize_recorder_runtime()
}

#[command]
pub(crate) async fn start_recording<R: Runtime>(
    app: AppHandle<R>,
    output_dir: Option<String>,
    file_name_prefix: Option<String>,
) -> Result<StartRecordingResponse> {
    app.recorder().start_recording(output_dir, file_name_prefix, TriggerSource::Manual)
}

#[command]
pub(crate) async fn stop_recording<R: Runtime>(
    app: AppHandle<R>,
    session_id: Option<String>,
) -> Result<StopRecordingResponse> {
    app.recorder().stop_recording(session_id, TriggerSource::Manual)
}

#[command]
pub(crate) async fn set_hotkey_bindings<R: Runtime>(
    app: AppHandle<R>,
    bindings: HotkeyBindings,
    recorder_config: RecorderConfig,
) -> Result<SetHotkeyBindingsResponse> {
    app.recorder().set_hotkey_bindings(bindings, recorder_config)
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

#[command]
pub(crate) async fn set_overlay_mode<R: Runtime>(
    app: AppHandle<R>,
    overlay_mode: OverlayMode,
) -> Result<OverlayModeResponse> {
    app.recorder().set_overlay_mode(overlay_mode)
}

#[command]
pub(crate) async fn get_overlay_mode<R: Runtime>(
    app: AppHandle<R>,
) -> Result<OverlayModeResponse> {
    app.recorder().get_overlay_mode()
}

#[command]
pub(crate) async fn hide_overlay<R: Runtime>(
    app: AppHandle<R>,
) -> Result<()> {
    app.recorder().hide_overlay()
}
