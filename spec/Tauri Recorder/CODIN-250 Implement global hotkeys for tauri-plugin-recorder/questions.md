# Questions for CODIN-250

After reviewing the HLD and LLD, the overall direction is clear. Before proceeding with the implementation, I have a few technical clarifications:

1. **Dependencies**: Porting `shortcut.rs` from the `steno` project will likely introduce new crate dependencies (e.g., input listening or hotkey crates). Should I refer to `steno/src-tauri/Cargo.toml` and copy over the exact hotkey-related runtime dependencies to the `tauri-plugin-recorder`?
2. **Platform Compilation Gating**: To handle the macOS-only scope, should the hotkey module and its related dependencies be strictly gated behind `#[cfg(target_os = "macos")]` with stub commands returning `unsupported_platform` on other targets? This will prevent mobile/unsupported desktop builds from downloading or linking macOS-only crates.
3. **Trigger Conflicts (Manual vs. Hotkey)**: If a user manually starts a recording via the UI (`start_recording`), should pressing the toggle hotkey stop the recording? The LLD specifies `if phase recording: call stop_recording with source shortcut_toggle`. I assume the hotkey toggle should stop *any* active recording regardless of how it was initiated, but I want to confirm.
4. **Plugin State structure**: For the new hotkey runtime state, should it be integrated directly inside the main recorder state mutex in `desktop.rs`, or managed as an independent `tauri::State<HotkeyState>` managed by the plugin builder?

## Answers

1. **Dependencies**
Yes. Copy only hotkey-related dependency/dependencies needed for this task from Steno, not the full set. Start with `handy-keys = "0.2.0"`.

2. **Platform Compilation Gating**
Yes. Use strict `#[cfg(target_os = "macos")]` gating for hotkey module/runtime path, and return typed `unsupported_platform` on non-macOS targets. Also use target-specific Cargo dependency gating.

3. **Trigger Conflicts (Manual vs. Hotkey)**
Yes. Toggle hotkey should stop any active recording, including recordings started manually.

4. **Plugin State structure**
Integrate hotkey runtime state inside the existing recorder runtime mutex in `desktop.rs`.
