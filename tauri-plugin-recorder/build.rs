const COMMANDS: &[&str] = &[
    "initialize_recorder_runtime",
    "start_recording",
    "stop_recording",
    "set_hotkey_bindings",
    "capture_hotkey",
    "get_runtime_state",
    "set_output_destination",
    "get_output_destination",
    "set_overlay_mode",
    "get_overlay_mode",
    "ping",
];

fn main() {
  tauri_plugin::Builder::new(COMMANDS)
    .android_path("android")
    .ios_path("ios")
    .build();
}
