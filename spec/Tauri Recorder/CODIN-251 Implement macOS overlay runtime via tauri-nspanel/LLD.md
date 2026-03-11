# LLD: CODIN-251 Implement macOS overlay runtime via tauri-nspanel

## Scope
Implement a direct, readable port of Steno overlay runtime into `tauri-plugin-recorder`, with plugin-managed default UI and consumer-provided UI override mode.

## Source Port References
- `/Users/karthik/merge_conflicts/steno/src-tauri/src/overlay_runtime.rs`
- `/Users/karthik/merge_conflicts/steno/src-tauri/src/runtime.rs` (`emit_state` + phase mapping)
- `/Users/karthik/merge_conflicts/steno/src/OverlayApp.tsx` (default UI behavior)

## Runtime Model Updates
### `Phase`
Update plugin phase enum in `src/models.rs`:
- Add `Transcribing` variant between recording stop and final idle.

Expected serialized values:
- `idle`
- `recording`
- `transcribing`
- `error`

### Overlay runtime phase
Add internal overlay phase enum in new `src/overlay_runtime.rs`:
- `Idle`
- `Recording`
- `Transcribing`
- `Error`

## Overlay Controller
Create `src/overlay_runtime.rs` with:
- `OverlayRuntimeController`
- `sync_overlay_shell(app, phase)`
- monitor-aware positioning logic ported from Steno
- safe show/hide behavior
- transparent failure logging

Behavior:
- On `Recording` or `Transcribing`: position + show.
- On `Idle` or `Error`: hide.
- Any failure logs and returns without bubbling fatal errors.

## Recorder Integration
Modify `src/desktop.rs`.

### State sync points
- After any state mutation and before returning response, call overlay sync helper.
- Reuse the same state event emission boundary used for plugin channels.

### Stop flow transition
Current flow jumps `recording -> idle`.
Update flow to:
1. set phase `transcribing` after capture stop succeeds
2. emit state event + overlay sync
3. finalize wav and assemble completion result
4. set phase `idle`
5. emit completion event + final state event + overlay sync

### Error flow
- Keep current error emission behavior.
- Ensure phase transitions that enter `error` or recover to `idle` also trigger overlay sync.

## Consumer Override Mechanism
Add overlay mode config to plugin contract.

### Model additions in `src/models.rs`
- `OverlayMode` enum:
  - `default`
  - `consumer`
  - `disabled`
- `OverlayConfig` struct with mode field.
- command response shape for set/get overlay config.

### Runtime state additions in `src/desktop.rs`
- Store current `overlay_mode` in runtime struct.
- Default value: `default`.

### Command additions in `src/commands.rs`
- `set_overlay_mode(mode)`
- `get_overlay_mode()`

### Behavior by mode
- `default`: plugin controls overlay shell + default indicator rendering.
- `consumer`: plugin keeps shell lifecycle only as needed, but does not render default content; consumer owns UI using state events.
- `disabled`: no overlay show/hide operations.

## Guest JS Contract
Update `guest-js/index.ts`.

### Type updates
- Extend `Phase` with `transcribing`.
- Add `OverlayMode` and overlay config response types.

### Command wrappers
- add `setOverlayMode(mode)`
- add `getOverlayMode()`

### Consumer usage contract
- Consumer JS/React UI subscribes to existing `STATE` channel.
- UI renders from `state.phase`; no extra state channel required.

## Guest React Helper Contract
Add a small React helper entry in guest layer (same package or `guest-react` entrypoint).

### Helper purpose
- Remove repetitive boilerplate from consumer apps.
- Let consumers pass per-phase components.
- Keep plugin Rust runtime framework-agnostic.

### Helper input contract
- Accept a component map with slots for:
  - `idle`
  - `recording`
  - `transcribing`
  - `error`
- Accept optional fallback component for unknown or null state.
- Accept optional mode configuration (`default`, `consumer`, `disabled`), defaulting to `consumer`.

### Helper runtime behavior
- On mount:
  - set overlay mode using plugin command
  - fetch initial runtime state
  - subscribe to `STATE` channel
- On every state update:
  - choose the matching component by `state.phase`
  - render chosen component with current runtime state payload
- On unmount:
  - remove event subscription

### Helper output contract
- Rendered React node for active phase.
- Component props include current `RuntimeState` so consumer UI can access full state payload.

## Module Wiring
Update `src/lib.rs`:
- register new overlay command handlers.
- include overlay module in desktop build.
- keep mobile path unaffected.

## Non-macOS Handling
- Keep command surface available.
- On unsupported platforms, return typed unsupported error only for operations that require native overlay runtime.
- `consumer` mode state access remains available because it depends on existing state events.

## Files To Change
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/models.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/desktop.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/commands.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/lib.rs`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/guest-js/index.ts`
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/guest-js` React helper entry (new file)
- `/Users/karthik/merge_conflicts/tauri_recorder_plugin/tauri-plugin-recorder/src/overlay_runtime.rs` (new)

## Validation Plan
- Phase transition test: `idle -> recording -> transcribing -> idle`.
- Overlay visibility test per phase mapping.
- Overlay failure injection test to confirm lifecycle continuity.
- Consumer mode test: default UI disabled, state events still usable.
- Backward compatibility check for existing event channels and payloads.
