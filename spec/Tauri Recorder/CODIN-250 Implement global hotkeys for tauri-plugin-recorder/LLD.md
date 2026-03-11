# LLD: CODIN-250 Implement global hotkeys for tauri-plugin-recorder

## Scope
Implement macOS global hotkey runtime with toggle-only trigger path, fully handled in Rust.

## Command Contract (Final for this task)
- `set_hotkey_bindings(bindings, recorder_config)`
- `capture_hotkey(timeout_ms)`

Behavior:
- Hotkey press directly triggers start/stop in Rust runtime.
- JS is only used for setup/capture UI, not runtime trigger dispatch.

## Runtime State Additions
In plugin desktop runtime state, add:
- `toggle_shortcut: String`
- `hotkey_recorder_config: RecorderConfig`
- `shortcut_manager: Option<FnShortcutManager>`
- `last_toggle_press: Option<Instant>`
- `active_recording_trigger: Option<TriggerSource>`

## Source Porting from Steno
Port and adapt from `/Users/karthik/merge_conflicts/steno/src-tauri/src/shortcut.rs`:
- hotkey manager start/stop thread
- timeout-safe shortcut initialization
- hotkey normalization
- reserved shortcut checks
- `capture_hotkey` listener logic

Keep error codes:
- `shortcut_conflict`
- `invalid_shortcut`
- `shortcut_modifier_required`
- `reserved_shortcut`
- `shortcut_init_failed`

## Toggle Trigger Logic
On toggle key press only:
- if phase `idle|error`: call `start_recording` with source `shortcut_toggle` and stored `hotkey_recorder_config`
- if phase `recording`: call `stop_recording` with source `shortcut_toggle`

Debounce:
- ignore repeat toggle press within debounce window (same as Steno)

## set_hotkey_bindings Semantics
Patch-style update:
- `bindings.toggle` present: validate and atomically replace binding + reinitialize manager
- `bindings.toggle` absent: keep existing binding
- `recorder_config.output_dir` present: update stored value
- `recorder_config.file_name_prefix` present: update stored value

Atomicity:
- invalid binding or init failure applies no hotkey binding change
- return typed error payload

## capture_hotkey Flow
Steps:
- suspend active shortcut manager
- run capture with timeout
- resume manager

Outcomes:
- `captured` with normalized shortcut
- `cancelled` when Esc
- `timeout` on listener timeout

Response shape update:
- extend `CaptureHotkeyResponse` with `status`
- keep `shortcut` optional and present only when `captured`

## Platform Handling
- Desktop macOS: full implementation
- Other platforms/mobile: typed `unsupported_platform` error

## Files To Change
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/desktop.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/models.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/error.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/guest-js/index.ts`
- New hotkey module under plugin `src/` for ported shortcut backend

## Tests
- binding validation and reserved/conflict cases
- atomic rebind behavior
- capture: captured/cancelled/timeout
- suspend/resume around capture
- toggle start/stop transitions
- deterministic usage of stored `recorder_config`
- typed error code assertions
