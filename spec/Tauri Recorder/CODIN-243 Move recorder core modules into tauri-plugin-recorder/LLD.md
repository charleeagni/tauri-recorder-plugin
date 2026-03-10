# CODIN-243 LLD - Recorder Core Runtime

## Module
Tauri Recorder

## Work Item
CODIN-243

## Placement
`spec/Tauri Recorder/CODIN-243 Move recorder core modules into tauri-plugin-recorder/LLD.md`

## Objective
Deliver a minimal plugin-owned recorder runtime focused on lifecycle and file output.

## In Scope
1. `initialize_recorder_runtime`
2. `start_recording`
3. `stop_recording`
4. `get_runtime_state`
5. Event emission for `state`, `error`, `complete`
6. Typed error behavior and lifecycle tests

## Out Of Scope
1. Hotkey binding/capture
2. Hotkey readiness
3. Trigger-source modeling
4. Live transcription and live transcript events

## Runtime State (Minimal)
`RuntimeState` fields used by this ticket:
1. `phase`
2. `mic_permission`

Fields related to hotkeys/trigger/live can remain in contract models but are non-goals for CODIN-243 behavior.

## Lifecycle
1. `initialize_recorder_runtime`
- refresh readiness snapshot
- emit `state`
- return state + readiness

2. `start_recording`
- validate phase is `idle`
- create recording session
- phase -> `recording`
- emit `state`

3. `stop_recording`
- validate phase is `recording`
- finalize artifact file
- phase -> `idle`
- emit `complete`, then `state`

4. invalid transition
- return `invalid_transition`
- emit `error`

## Error Codes
1. `invalid_transition`
2. `output_destination_invalid`
3. `capture_start_failed`
4. `capture_stop_failed`
5. `capture_finalize_failed`
6. `unsupported_platform`

## Tests
1. start from idle succeeds
2. start from non-idle fails with `invalid_transition`
3. stop from recording succeeds and writes file
4. stop from non-recording fails with `invalid_transition`
5. event order: start => state
6. event order: stop => complete, state
7. error path emits error event

## Done
1. HLD/LLD are in CODIN-243 folder.
2. No hotkey or live-transcription behavior in CODIN-243 design.
3. Lifecycle, events, and file output behavior are covered.
