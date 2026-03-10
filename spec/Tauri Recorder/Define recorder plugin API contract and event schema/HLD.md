# CODIN-242 HLD - Define Recorder Plugin API Contract and Event Schema

## Module
Tauri Recorder

## Work Item
CODIN-242 (Parent: CODIN-241)

## Combined Scope Decision
- Scope is combined into a single workstream for this module.
- We are not splitting contract definition vs runtime trigger/destination/delivery behaviors into separate subtasks.
- CODIN-242 covers one complete recording-plugin contract package.

## Scaffold Requirement
- Plugin base scaffolding must be generated with Tauri CLI (not hand-created):
  - `cargo tauri plugin new <plugin-name>`
  - `npx @tauri-apps/cli plugin new <plugin-name>`

## Requirement Assessment
- CODIN-241 establishes the architectural boundary: recorder orchestration must move into `tauri-plugin-recorder`, readiness remains plugin-owned, and overlay is macOS-only via `tauri-nspanel`.
- CODIN-242 narrows this into an interface contract task: finalize command surface, runtime event schema, versioning policy, and machine-parseable error model.
- Current consumer behavior in Personal/Steno already depends on equivalent capabilities (`initialize_recorder_runtime`, hotkey setup/capture, runtime state query, start/stop recording, state/interim/error/complete events), but app migration is handled later as a separate Personal workstream.

## Design Goals
- Provide a canonical plugin API that is app-agnostic.
- Keep this module strictly recording-only.
- Keep compatibility for existing consumers through aliasing/mapping.
- Make payload evolution safe through explicit contract versioning and additive schema rules.
- Ensure all failure paths return stable, parseable error codes.

## Non-Goals
- Implementing cross-platform overlay behavior.
- Expanding TTS features.
- Refactoring unrelated watcher/pipeline flows.
- Any transcription lifecycle concerns.

## High-Level Design
### 1. Canonical command contract
- Canonical commands: `initialize_recorder_runtime`, `start_recording`, `stop_recording`, `set_hotkey_bindings`, `capture_hotkey`, `get_runtime_state`.
- Command names stay stable and do not fork by trigger type, but trigger source is modeled explicitly in payloads and state.
- Add destination/output controls:
  - `set_output_destination`
  - `get_output_destination`
- `start_recording` accepts delivery preference:
  - `chunks`
  - `file`
  - `both`

### 2. Canonical event contract
- Canonical event channels use package name prefix:
  - `tauri-audio-plugin://state`
  - `tauri-audio-plugin://interim`
  - `tauri-audio-plugin://chunk`
  - `tauri-audio-plugin://error`
  - `tauri-audio-plugin://complete`
- Legacy event aliases are out of scope for plugin contract work and will be handled in consumer migration work items.

### 3. Versioned payload envelope
- Every command response and event payload includes `contract_version`.
- `contract_version` uses semantic version strings and starts at `0.1.0`.
- Backward-safe policy:
  - Additive fields allowed in minor versions.
  - Existing field semantics cannot change in-place.
  - Removals/renames require a major version and deprecation period.

### 4. Stable error model
- Errors use a stable `code` string and `recoverable` flag.
- Codes are grouped by domain: readiness, lifecycle transition, shortcut, capture/finalization, transcription, configuration.
- Error payloads include optional structured `details` to avoid parsing human text.

### 5. Ownership boundaries
- Plugin owns runtime lifecycle, readiness, hotkey orchestration, audio capture lifecycle, and overlay phase signaling.
- Plugin owns capture persistence policy and destination resolution.
- Consumer apps own UI/policy decisions and any downstream usage of captured audio (including transcription), and subscribe to typed state/event contracts.

### 6. Trigger source modeling
- Plugin tracks and emits recording trigger source:
  - `manual`
  - `shortcut_push_to_talk`
  - `shortcut_toggle`
- Trigger source is included in start/complete payloads and reflected in runtime state for active sessions.
- Hotkeys are app-controlled:
  - if hotkeys are not configured/enabled, recording is controlled only through `start_recording`/`stop_recording`.

### 7. Destination and delivery model
- Destination can be configured through plugin config and runtime APIs:
  - plugin config default
  - runtime override
  - per-session override at `start_recording`
- Resolution order:
  - per-session override > runtime override > plugin default
- Delivery mode is selected per recording session:
  - `chunks`: stream chunk frames only
  - `file`: emit final artifact only
  - `both`: stream chunk frames and emit final artifact
- Chunk payload format defaults to `pcm16le` and backpressure overflow fails the active recording session with a typed error.

## Rollout Strategy
1. Ship canonical command/event contracts and payload envelope in plugin.
2. Validate plugin readiness, recording lifecycle, and event behavior in plugin scope.
3. Execute Personal/Steno migration in separate downstream work items.

## Acceptance Alignment (CODIN-242)
- Payloads are versioned and backward-safe: satisfied by `contract_version` and additive-only evolution policy.
- Event names and schemas match consumer expectations: satisfied by package-scoped canonical channels and typed payload schemas.
- Error contract exposes stable machine-parseable codes: satisfied by domain-scoped code registry and typed error payload.
- Plugin is downstream-intent-agnostic: satisfied by recording artifact outputs and generic event semantics.
