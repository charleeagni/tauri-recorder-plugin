# HLD: CODIN-250 Implement global hotkeys for tauri-plugin-recorder

## Scope
Implement reusable global hotkey runtime in plugin (macOS only), using Steno hotkey behavior as baseline.

## Decisions (Confirmed)
- Hotkey behavior is **toggle-only**. No push-to-talk runtime behavior.
- Trigger chain stays in Rust runtime. No JS callback hop on key press.
- `set_hotkey_bindings` persists hotkey binding + stored recorder defaults for hotkey-triggered recording.
- Hotkey-triggered recording always uses stored recorder defaults.
- Stored recorder defaults are JS-overridable by calling `set_hotkey_bindings` again.
- Reuse Steno validation and machine-parseable hotkey error codes as-is.
- During `capture_hotkey`, suspend active hotkeys, then resume.
- Platform scope: macOS only for this task.

## Interface Direction
Keep existing command surface:
- `set_hotkey_bindings(bindings, recorder_config)`
- `capture_hotkey(timeout_ms)`

Behavioral constraints:
- `bindings.toggle` is the effective runtime binding.
- `bindings.push_to_talk` is ignored for runtime triggering in this task.
- Manual `start_recording(...)` remains independent.

## Partial Update Semantics (Clarified)
`set_hotkey_bindings` supports patch-style updates:
- If `bindings.toggle` is provided: validate + atomically replace active toggle binding.
- If `bindings.toggle` is omitted: keep existing toggle binding.
- `recorder_config` fields update stored hotkey defaults when present.
- Invalid hotkey update rejects full hotkey update (no partial hotkey apply).

## Runtime Architecture
- Add hotkey runtime state inside plugin runtime:
  - active toggle binding
  - stored hotkey recorder config (`output_dir`, `file_name_prefix`)
  - shortcut manager handle
  - toggle debounce state
- Initialize/reinitialize manager atomically on hotkey updates.
- On toggle key press:
  - idle/error -> start recording (source: `shortcut_toggle`) using stored config
  - recording -> stop recording (source: `shortcut_toggle`)

## Capture Flow
`capture_hotkey(timeout_ms)`:
- suspend registered hotkeys
- listen for key sequence
- outcomes: captured, cancelled (Esc), timeout
- resume previous hotkey registration

## Validation and Errors
Reuse Steno shortcut validation rules/codes:
- `shortcut_conflict`
- `invalid_shortcut`
- `shortcut_modifier_required`
- `reserved_shortcut`
- `shortcut_init_failed`

macOS-only guard:
- non-macOS returns typed unsupported error (`unsupported_platform`).

## Tests
- hotkey registration + atomic replace
- capture outcomes: captured/cancelled/timeout
- suspend/resume during capture
- toggle start/stop lifecycle safety
- stored hotkey recorder config used deterministically
- typed error code assertions

## Out of Scope
- push-to-talk runtime behavior
- non-macOS backend implementation
- consumer UI work beyond command usage
