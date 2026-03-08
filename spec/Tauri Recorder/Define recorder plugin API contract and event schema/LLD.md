# CODIN-242 LLD - Recorder Plugin API Contract and Event Schema

## Objective
Define the concrete recording-only command/event contract for `tauri-plugin-recorder` with versioned payloads and stable error codes, with no assumptions about downstream usage of captured audio.

## Combined Scope Decision
- This LLD treats the full recording-plugin API surface as one scope:
  - initialization contract
  - command and event schemas
  - trigger source modeling
  - destination policy and override behavior
  - delivery modes (`chunks`/`file`/`both`)
- No separate subtask split is assumed inside CODIN-242.

## Scaffold Requirement
- Plugin creation must use Tauri CLI scaffold commands, not hand-built base scaffolding:
  - `cargo tauri plugin new <plugin-name>`
  - `npx @tauri-apps/cli plugin new <plugin-name>`

## Scope
- Command request/response schema for recorder lifecycle and hotkey control.
- Event payload schema for `state`, `interim`, `chunk`, `error`, `complete`.
- Error code registry and compatibility policy.
- Full readiness check payload contract for plugin-offered functionality.
- Recording artifact handoff contract for downstream app workflows.
- Destination configuration contract for persisted audio output.
- Session delivery mode contract for `chunks`, `file`, `both`.
- Explicitly excludes transcription output and transcript semantics.

## Out of Scope
- Implementing new runtime behavior outside contract surface.
- Cross-platform overlay expansion.
- Consumer app migration wiring and alias handling.
- Any downstream processing intent (storage post-processing, upload, analytics, etc.).

## Contract Rules
- Every response and event includes `contract_version` with initial value `0.1.0`.
- `contract_version` is the plugin API payload schema version (not the crate/package version).
- Crate/package versioning is tracked independently in Cargo/npm metadata.
- Field names use `snake_case`.
- Unknown fields must be ignored by consumers.
- Minor versions only add optional fields; majors may remove/rename fields.

## Commands
| Command | Request Fields | Response Fields | Notes |
| --- | --- | --- | --- |
| `initialize_runtime` | none | `contract_version`, `state`, `readiness`, `shortcut_error` | Initializes runtime and returns initial snapshot. |
| `start_recording` | `delivery_mode` (`chunks` \| `file` \| `both`, default `file`), `destination_override` (optional), `trigger_source` (optional; default `manual`) | `contract_version`, `session_id`, `trigger_source`, `state`, `effective_output_destination` | Starts capture and transitions phase to `recording`. |
| `stop_recording` | `session_id` (optional) | `contract_version`, `result` | Stops capture and returns recording artifact metadata for downstream handling. |
| `set_hotkey_bindings` | `push_to_talk_shortcut`, `toggle_shortcut` | `contract_version`, `state` | Validates and applies hotkeys with readiness checks. |
| `capture_hotkey` | `timeout_ms` (optional, default `20000`) | `contract_version`, `shortcut` (`string` or `null`) | Returns `null` on explicit cancel (Escape). |
| `get_runtime_state` | none | `contract_version`, `state`, `readiness` | Read-only runtime state query. |
| `set_output_destination` | `policy` (`app_data` \| `custom_path` \| `temp`), `base_dir` (optional), `subdir` (optional), `file_pattern` (optional) | `contract_version`, `output_destination` | Sets runtime destination override for subsequent sessions. |
| `get_output_destination` | none | `contract_version`, `output_destination` | Returns currently effective runtime destination settings. |

## Plugin Initialization Contract
- Initialization follows the same plugin bootstrap shape validated in `/Users/karthik/merge_conflicts/voice_plugin` LLDs:
  - Export `init<R: Runtime>() -> TauriPlugin<R>`.
  - Build plugin with `Builder::new(<plugin_name>)`.
  - Register command surface in a single `invoke_handler` list.
  - In `setup`, initialize desktop/mobile runtime implementation and store it with `app.manage(...)`.
  - Return `.build()` from `init`.
- Host app integration contract:
  - Host app registers plugin during Tauri builder startup via `.plugin(<audio-plugin-crate>::init())`.
  - Plugin configuration is supplied through `tauri.conf.json` under `plugins.<plugin_name>`.
  - Destination defaults are loaded from plugin config at setup time and merged with runtime/session overrides per precedence rules.
- Initialization-time validation:
  - Validate destination policy shape and normalize defaults.
  - Initialize runtime state with `phase=idle`, readiness snapshot, and empty active session metadata.
  - Fail setup with typed initialization error when required plugin config is structurally invalid.

## Event Channels
| Event | Channel | Payload |
| --- | --- | --- |
| `state` | `tauri-audio-plugin://state` | `contract_version`, `event_id`, `emitted_at_ms`, `state`, `readiness` |
| `interim` | `tauri-audio-plugin://interim` | `contract_version`, `event_id`, `session_id`, `trigger_source`, `seq`, `emitted_at_ms`, `elapsed_ms`, `audio_level_rms` |
| `chunk` | `tauri-audio-plugin://chunk` | `contract_version`, `event_id`, `session_id`, `trigger_source`, `seq`, `emitted_at_ms`, `encoding`, `sample_rate_hz`, `channels`, `data_base64` |
| `error` | `tauri-audio-plugin://error` | `contract_version`, `event_id`, `emitted_at_ms`, `error` |
| `complete` | `tauri-audio-plugin://complete` | `contract_version`, `event_id`, `session_id`, `trigger_source`, `emitted_at_ms`, `result` |

`chunk.encoding` is fixed to `pcm16le` in `0.1.0`.

## Core Payload Schemas
### Runtime state (`state`)
- `phase`: `idle` \| `recording` \| `error`
- `mode`: `push_to_talk` \| `toggle`
- `active_trigger_source`: `manual` \| `shortcut_push_to_talk` \| `shortcut_toggle` \| `null`
- `hotkeys_enabled`: boolean
- `shortcut_ready`: boolean
- `mic_permission`: `unknown` \| `granted` \| `denied`
- `input_monitoring_permission`: `unknown` \| `granted` \| `denied`
- `push_to_talk_shortcut`: string
- `toggle_shortcut`: string
- `recording_format`: string enum (`wav` initially)

### Output destination (`output_destination`)
- `policy`: `app_data` \| `custom_path` \| `temp`
- `base_dir`: string or `null`
- `subdir`: string
- `file_pattern`: string

### Effective output destination (`effective_output_destination`)
- Same schema as `output_destination`
- Includes `resolved_base_dir` after policy/base resolution

### Readiness snapshot (`readiness`)
- `aggregate_status`: `ready` \| `degraded` \| `blocked`
- `recording_ready`: boolean
- `shortcut_ready`: boolean
- `checks`: array of `{ check_id, scope, status, code, guidance }`
- `issues`: array of `{ code, message, guidance }`

### Completion result (`result`)
- `recording_wav_path`: string
- `duration_ms`: integer
- `sample_rate_hz`: integer
- `channels`: integer
- `bit_depth`: integer
- `delivery_mode`: `chunks` \| `file` \| `both`
- `trigger_source`: `manual` \| `shortcut_push_to_talk` \| `shortcut_toggle`

### Error payload (`error`)
- `code`: stable machine code (snake_case)
- `message`: user-readable detail
- `recoverable`: boolean
- `details`: optional object with typed context fields

## Fixed Behavioral Decisions (Locked)
- Chunk encoding: `pcm16le`.
- Backpressure behavior in `chunks`/`both` mode: fail active recording session.
- Invalid call order returns explicit lifecycle error codes, not generic errors.
- Hotkeys are opt-in; if not configured, recording starts/stops only via commands.
- Destination validation failures return explicit destination/config error codes.

## Error Code Registry (v1)
### Readiness/configuration
- `mic_permission_denied`
- `mic_permission_unknown`
- `input_monitoring_permission_denied`
- `input_monitoring_permission_unknown`
- `shortcut_not_ready`
- `invalid_watch_dir`

### Lifecycle/transition
- `invalid_transition`
- `recording_start_failed`
- `recording_stop_failed`
- `recording_not_active`
- `recording_already_active`
- `session_id_mismatch`

### Shortcut
- `shortcut_conflict`
- `invalid_shortcut`
- `shortcut_modifier_required`
- `reserved_shortcut`
- `shortcut_init_failed`

### Capture/transcription
- `output_destination_invalid`
- `wav_write_failed`
- `recording_finalize_failed`
- `capture_snapshot_failed`

### Delivery/destination
- `invalid_delivery_mode`
- `destination_policy_invalid`
- `chunk_backpressure_overflow`
- `destination_not_writable`
- `destination_create_failed`

### Startup/configuration
- `plugin_config_invalid`
- `hotkey_config_invalid`

## Compatibility Mapping
- Not part of plugin contract scope for CODIN-242.
- Consumer-specific aliasing/migration is handled in downstream Personal work items.

## Acceptance Checks
- All command responses and event payloads include `contract_version`.
- All five event classes have fixed channel names and typed payload fields.
- Every error path uses registry-backed `code` values.
- Readiness payload includes full check list and issue list.
- `stop_recording` and `complete` output recording artifacts only; plugin does not encode downstream intent.
- Destination can be configured and overridden with deterministic precedence.
- `start_recording` supports `chunks`, `file`, and `both` delivery modes.
- Plugin initialization uses explicit `init -> Builder -> invoke_handler -> setup -> manage state -> build` flow.

## Plain-Language Open Items
- Version change policy: how we announce and phase contract changes.
- Event order rule: guaranteed order between `state`, `chunk`, and `complete`.
- Chunk size safety limits: max payload per event to avoid memory spikes.
- Contract test checklist: concrete tests for all command/event/error paths.
