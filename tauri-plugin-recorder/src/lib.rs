use tauri::{
  plugin::{Builder, TauriPlugin},
  Manager, Runtime,
};

pub use models::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

#[cfg(all(desktop, target_os = "macos"))]
mod shortcut;

mod commands;
mod audio_capture;
mod error;
mod models;
mod overlay_runtime;

pub use error::{Error, Result};

#[cfg(desktop)]
use desktop::Recorder;
#[cfg(mobile)]
use mobile::Recorder;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the recorder APIs.
pub trait RecorderExt<R: Runtime> {
  fn recorder(&self) -> &Recorder<R>;
}

impl<R: Runtime, T: Manager<R>> crate::RecorderExt<R> for T {
  fn recorder(&self) -> &Recorder<R> {
    self.state::<Recorder<R>>().inner()
  }
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
  Builder::new("recorder")
    .invoke_handler(tauri::generate_handler![
        commands::initialize_recorder_runtime,
        commands::start_recording,
        commands::stop_recording,
        commands::set_hotkey_bindings,
        commands::capture_hotkey,
        commands::get_runtime_state,
        commands::set_output_destination,
        commands::get_output_destination,
        commands::set_overlay_mode,
        commands::get_overlay_mode,
        commands::hide_overlay,
    ])
    .setup(|app, api| {
      #[cfg(mobile)]
      let recorder = mobile::init(app, api)?;
      #[cfg(desktop)]
      let recorder = desktop::init(app, api)?;
      app.manage(recorder);

      // Register NSPanel state manager required by overlay_runtime on macOS.
      #[cfg(target_os = "macos")]
      app.manage(tauri_nspanel::WebviewPanelManager::default());

      Ok(())
    })
    .build()
}
