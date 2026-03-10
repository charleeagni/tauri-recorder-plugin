# CODIN-242 LLD - Recorder Plugin API Contract and Event Schema

## Module
Tauri Recorder

## Work Item
CODIN-242

## Objective
Define the concrete `v1` recorder plugin boundary for commands, events, and errors so consumers integrate against a stable and machine-parseable contract.

## Scope Lock (2026-03-10)
In scope commands:
- `initialize_recorder_runtime`
- `start_recording`
- `stop_recording`
- `set_hotkey_bindings`
- `capture_hotkey`
- `get_runtime_state`

In scope events:
- `state`
- `live`
- `error`
- `complete`

Out of scope:
- `interim` event.
- Runtime internals for audio capture, hotkey listeners, and UI rendering.
- Consumer migration and alias handling.

## Contract Versioning
- Every command success payload and every event payload includes `contractVersion`.
- Initial version is `0.1.0`.
- Additive optional fields are allowed in minor versions.
- Field meaning changes, removals, and renames require a major version.
- Consumers must ignore unknown fields.

## Command Contract

### initialize_recorder_runtime
Request:
- No request payload.

Success:
- `status`: `ready` or `not_ready`
- `readiness`: readiness summary with checks and issues

Error:
- Standard error payload.

Behavior:
- Returns current runtime readiness snapshot.
- Does not start recording.

### start_recording
Request:
- `outputDir`: optional absolute path
- `fileNamePrefix`: optional prefix string

Success:
- `sessionId`: unique active session id
- `status`: `recording`
- `startedAt`: ISO timestamp

Error:
- Standard error payload.

Behavior:
- Fails with typed transition error when runtime is not ready.
- Fails with typed transition error when recording is already active.

### stop_recording
Request:
- `sessionId`: required session id for active recording

Success:
- `status`: `stopped`
- `path`: final artifact path
- `durationMs`: final duration in milliseconds

Error:
- Standard error payload.

Behavior:
- Validates session id match when supplied.
- Returns deterministic typed error if no active recording exists.

### set_hotkey_bindings
Request:
- `bindings`: hotkey mapping payload
- `recorderConfig`: required hotkey execution defaults
- `recorderConfig.outputDir`: optional absolute path
- `recorderConfig.fileNamePrefix`: optional prefix

Success:
- `status`: `updated`
- `effectiveBindings`: normalized applied bindings

Error:
- Standard error payload.

Behavior:
- Binding update is atomic replace.
- Stored `recorderConfig` is used by hotkey-triggered recording.

### capture_hotkey
Request:
- `timeoutMs`: optional capture timeout

Success:
- `status`: `captured` or `cancelled` or `timeout`
- `binding`: present only when status is `captured`

Error:
- Standard error payload.

Behavior:
- Returns `cancelled` when user explicitly exits capture flow.

### get_runtime_state
Request:
- No request payload.

Success:
- `runtimeState.phase`: `idle`, `recording`, `transcribing`, or `error`
- `runtimeState.sessionId`: optional active session id
- `runtimeState.readiness`: readiness snapshot
- `runtimeState.effectiveBindings`: optional current hotkey bindings

Error:
- Standard error payload.

Behavior:
- Read-only reconciliation snapshot for startup and reconnect.

## Event Contract

### Common envelope
All events share:
- `eventType`: `state`, `live`, `error`, or `complete`
- `timestamp`: ISO timestamp
- `sessionId`: optional session id
- `payload`: event-specific payload

### state event
Purpose:
- Notify recorder phase transitions.

Payload:
- `phase`: current runtime phase
- `reason`: optional transition reason

### live event
Purpose:
- Stream live transcript text updates.

Payload:
- `text`: current live text segment
- `sequence`: strictly increasing sequence number per session

### error event
Purpose:
- Emit non-fatal or terminal runtime errors.

Payload:
- Standard error payload.

### complete event
Purpose:
- Emit terminal session completion result.

Payload:
- `path`: final artifact path
- `durationMs`: session duration
- `completedAt`: completion timestamp

## Error Contract

### Standard error payload
- `code`: stable machine code
- `message`: user-safe message
- `details`: optional structured metadata
- `retryable`: boolean retry hint

### Error rules
- Codes are append-only.
- Existing codes are never repurposed.
- Human-readable `message` is not a machine contract.

### v1 baseline code families
- Readiness and configuration
- Lifecycle and transition
- Hotkey and capture
- Artifact finalization

## Consistency Rules
- Event stream is the primary live source.
- `get_runtime_state` is the authoritative snapshot on reconnect.
- Consumers must tolerate snapshot plus subsequent events.
- `complete` is terminal for a session.

## Validation Plan
- Serialization tests for all command request and response payloads.
- Serialization tests for the common event envelope and all event payload variants.
- Contract tests for required and optional field behavior.
- Stability tests for existing error codes.

## Exit Criteria
- All in-scope commands have concrete `v1` request and response schemas.
- Event contract is limited to `state`, `live`, `error`, and `complete`.
- Hotkey binding request includes `recorderConfig` defaults.
- Error payload is stable and machine-parseable.
