# CODIN-243 LLD2 - Port Real Audio Capture from Steno

## Module
Tauri Recorder

## Work Item
CODIN-243

## Placement
spec/Tauri Recorder/CODIN-243 Move recorder core modules into tauri-plugin-recorder/LLD2.md

## Objective
Replace placeholder recording behavior with real microphone capture and WAV finalization, while keeping transcription as a later file-based stage.

## Scope Lock
1. Port core mic capture lifecycle from Steno into plugin runtime.
2. Persist real WAV artifact on stop with timestamp-based naming.
3. Return output file path for downstream transcription handoff.
4. Keep lifecycle transitions and typed errors deterministic.

## Out of Scope
1. Interim transcription.
2. Live partial transcript emission.
3. Audio chunk streaming to Python runtime.
4. Hotkey behavior.

## Source to Port
Primary source:
- /Users/karthik/merge_conflicts/steno/src-tauri/src/audio_capture.rs

Ported responsibilities:
1. Stream setup via `cpal` default input device/config.
2. Sample conversion/downmix to mono `Vec<f32>`.
3. Lifecycle states and transition guard logic.
4. WAV write/finalize via `hound`.
5. Destination directory validation/writability checks.

## Target File Plan
1. Add `tauri-plugin-recorder/src/audio_capture.rs`
- `AudioCapture` struct and stream management.
- `CapturedAudio` payload.
- `CaptureLifecycleState` and transition helper.
- `CaptureEngineError` mapping helpers.
- `finalize_recording_wav` and destination resolution helpers.

2. Update `tauri-plugin-recorder/src/desktop.rs`
- Replace silent placeholder write path with capture engine integration.
- On start: call capture `start()` after transition guard.
- On stop: call capture `stop()` then `finalize_recording_wav()`.
- Maintain `state/error/complete` emission ordering.

3. Update `tauri-plugin-recorder/src/lib.rs`
- Register new `audio_capture` module.

4. Update `tauri-plugin-recorder/Cargo.toml`
- Add dependencies required by ported capture implementation:
  - `cpal`
  - `hound`
  - `chrono` (for timestamp naming parity)

## Runtime Flow
1. `initialize_recorder_runtime`
- No stream operations.
- Returns current state/readiness.

2. `start_recording`
- Validate phase is idle.
- Start microphone stream with capture engine.
- Set active session with start timestamp.
- Emit `state(recording)`.

3. `stop_recording`
- Validate phase is recording.
- Stop stream and extract captured samples.
- Resolve output destination.
- Build timestamped file name.
- Write WAV and finalize.
- Emit `complete`, then `state(idle)`.
- Return `recording_wav_path` for later transcription handoff.

## Timestamp Naming Rule
Use UTC timestamp with millisecond precision similar to Steno for easier cleanup indexing.

Naming baseline:
1. `recording_<YYYYMMDD_HHMMSS_mmm>.wav`
2. Session metadata can also include same timestamp token.

## Error Mapping
Capture-layer errors map to plugin typed errors:
1. missing input device or stream config failure -> `capture_start_failed`
2. stream stop/sink extraction failure -> `capture_stop_failed`
3. destination create/write/finalize failure -> `capture_finalize_failed`
4. invalid lifecycle order -> `invalid_transition`
5. invalid output destination policy/path -> `output_destination_invalid`

## Tests
1. Lifecycle tests
- start from idle succeeds and sets recording.
- start while recording fails with typed transition error.
- stop while idle fails with typed transition error.

2. Capture engine tests
- lifecycle transition guard rejects invalid transitions.
- custom path policy requires path.
- app data policy requires app data path.

3. Artifact tests
- stopping real recording writes WAV to expected destination.
- timestamp naming format is present in output filename.

4. Integration behavior tests
- `complete` is emitted only after successful WAV write.
- returned path exists on disk after stop.

## Done Criteria
1. Plugin stop flow writes real mic audio to WAV.
2. File name uses timestamp-based convention compatible with cleanup jobs.
3. Returned file path is suitable for external transcription step.
4. No interim/live transcript behavior exists in this implementation.
5. Tests cover capture lifecycle and artifact finalization paths.
