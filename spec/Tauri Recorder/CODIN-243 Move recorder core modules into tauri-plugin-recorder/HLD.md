# CODIN-243 HLD - Recorder Core Into tauri-plugin-recorder

## Module
Tauri Recorder

## Work Item
CODIN-243

## Placement
`spec/Tauri Recorder/CODIN-243 Move recorder core modules into tauri-plugin-recorder/HLD.md`

## Goal
Move recorder core runtime ownership into `tauri-plugin-recorder` with runnable lifecycle behavior and file output parity.

## Scope
1. Implement runtime backends for:
- `initialize_recorder_runtime`
- `start_recording`
- `stop_recording`
- `get_runtime_state`

2. Implement plugin-owned lifecycle state transitions.

3. Emit runtime events:
- `state`
- `error`
- `complete`

4. Ensure typed errors and no generic `unimplemented` paths.

## Explicitly Out Of Scope
- Hotkey setup, capture, binding management.
- Any hotkey readiness or trigger-source behavior.
- Live transcription behavior and live transcript event semantics.
- Consumer migration work.

## Runtime Behavior
State machine phases:
- `idle`
- `recording`
- `error`

Transition rules:
1. `idle -> recording` on valid start.
2. `recording -> idle` on valid stop and artifact finalization.
3. Invalid order returns deterministic `invalid_transition` error.

## File Output Invariant
Internal implementation may differ from Steno’s buffer/transcription path, but recording lifecycle and saved file behavior must remain consistent.

## Acceptance Alignment
1. Plugin commands execute real runtime behavior.
2. Invalid transition order returns typed deterministic failures.
3. Required events are emitted on phase and completion paths.
4. Recording artifact is written and returned in response payload.
