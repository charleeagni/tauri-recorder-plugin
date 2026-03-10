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
  pub fn initialize_runtime(&self) -> crate::Result<InitializeRuntimeResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn start_recording(&self, _delivery_mode: DeliveryMode, _destination_override: Option<OutputDestination>, _trigger_source: TriggerSource) -> crate::Result<StartRecordingResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn stop_recording(&self, _session_id: Option<String>) -> crate::Result<StopRecordingResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn set_hotkey_bindings(&self, _push_to_talk_shortcut: Option<String>, _toggle_shortcut: Option<String>) -> crate::Result<SetHotkeyBindingsResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn capture_hotkey(&self, _timeout_ms: u64) -> crate::Result<CaptureHotkeyResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn get_runtime_state(&self) -> crate::Result<GetRuntimeStateResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn set_output_destination(&self, _policy: DestinationPolicy, _base_dir: Option<String>, _subdir: Option<String>, _file_pattern: Option<String>) -> crate::Result<ConfigDestinationResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }

  pub fn get_output_destination(&self) -> crate::Result<ConfigDestinationResponse> {
      Err(crate::Error::invalid_transition("unimplemented"))
  }
}
