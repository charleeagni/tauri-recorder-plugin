use serde::de::DeserializeOwned;
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

use crate::models::*;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_recorder);

// initializes the Kotlin or Swift plugin classes
pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<Recorder<R>> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin("", "ExamplePlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_recorder)?;
    Ok(Recorder(handle))
}

/// Access to the recorder APIs.
pub struct Recorder<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Recorder<R> {
    pub fn initialize_recorder_runtime(&self) -> crate::Result<InitializeRuntimeResponse> {
        Err(unsupported_platform_error())
    }

    pub fn start_recording(
        &self,
        _output_dir: Option<String>,
        _file_name_prefix: Option<String>,
        _trigger_source: TriggerSource,
    ) -> crate::Result<StartRecordingResponse> {
        Err(unsupported_platform_error())
    }

    pub fn stop_recording(
        &self,
        _session_id: Option<String>,
        _trigger_source: TriggerSource,
    ) -> crate::Result<StopRecordingResponse> {
        Err(unsupported_platform_error())
    }

    pub fn set_hotkey_bindings(
        &self,
        _bindings: HotkeyBindings,
        _recorder_config: RecorderConfig,
    ) -> crate::Result<SetHotkeyBindingsResponse> {
        Err(unsupported_platform_error())
    }

    pub fn capture_hotkey(&self, _timeout_ms: u64) -> crate::Result<CaptureHotkeyResponse> {
        Err(unsupported_platform_error())
    }

    pub fn get_runtime_state(&self) -> crate::Result<GetRuntimeStateResponse> {
        Err(unsupported_platform_error())
    }

    pub fn set_output_destination(
        &self,
        _policy: DestinationPolicy,
        _base_dir: Option<String>,
        _subdir: Option<String>,
        _file_pattern: Option<String>,
    ) -> crate::Result<ConfigDestinationResponse> {
        Err(unsupported_platform_error())
    }

    pub fn get_output_destination(&self) -> crate::Result<ConfigDestinationResponse> {
        Err(unsupported_platform_error())
    }

    pub fn set_overlay_mode(
        &self,
        _overlay_mode: OverlayMode,
    ) -> crate::Result<OverlayModeResponse> {
        Err(unsupported_platform_error())
    }

    pub fn get_overlay_mode(&self) -> crate::Result<OverlayModeResponse> {
        Err(unsupported_platform_error())
    }
}

fn unsupported_platform_error() -> crate::Error {
    crate::Error::new(
        "unsupported_platform",
        "Recorder runtime is not implemented for mobile targets.",
        false,
    )
}
