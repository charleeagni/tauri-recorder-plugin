# CODIN-243 HLD2 - Real Microphone Capture and File Output

## Module
Tauri Recorder

## Work Item
CODIN-243

## Placement
spec/Tauri Recorder/CODIN-243 Move recorder core modules into tauri-plugin-recorder/HLD2.md

## Objective
Implement true microphone capture in `tauri-plugin-recorder` and persist real WAV artifacts with timestamp-based naming compatible with later cleanup and downstream processing.

## Scope
1. Start and stop a real mic capture stream in plugin runtime.
2. Persist captured samples to WAV on stop.
3. Use timestamp-based recording file names similar to Steno.
4. Keep lifecycle transitions and typed error behavior deterministic.
5. Keep transcription out of this implementation; downstream systems receive a file path only.

## Explicit Non-Goals
1. No interim or live partial-transcript path.
2. No in-flight audio chunk-to-transcription bridge.
3. No hotkey binding/capture implementation.
4. No integration of Python transcription runtime inside recorder plugin.

## Design Direction
1. Port capture core from Steno `audio_capture.rs` into plugin-owned recorder runtime modules.
2. Keep capture and finalization isolated behind runtime lifecycle methods.
3. Keep plugin event model focused on `state`, `error`, `complete`.
4. Emit `complete` only after WAV write succeeds.

## File Naming and Output Contract
1. Session identifier and file naming use timestamp format similar to Steno (UTC timestamp with millisecond precision).
2. Recording output follows deterministic pattern: recording_<timestamp>.wav or equivalent timestamp-first variant.
3. Output destination resolution remains policy-driven (app data, custom path, temp).
4. Response returns final `recording_wav_path` for later transcription handoff.

## Lifecycle
1. `initialize_recorder_runtime` prepares readiness snapshot only.
2. `start_recording` transitions idle to recording and starts capture stream.
3. `stop_recording` transitions recording to stopping/finalizing and writes WAV.
4. Invalid transition order returns typed `invalid_transition`.

## Error Strategy
Use typed machine codes for capture lifecycle and I/O failures.

Minimum set:
1. `invalid_transition`
2. `capture_start_failed`
3. `capture_stop_failed`
4. `capture_finalize_failed`
5. `output_destination_invalid`
6. `destination_not_writable`

## Acceptance Targets
1. Produced WAV contains real captured microphone samples.
2. Timestamp naming is deterministic and parseable for cleanup routines.
3. Stop returns file path suitable for separate transcription stage.
4. No interim/live transcription behavior is present.
5. Existing lifecycle tests remain green, with added capture-path coverage.
