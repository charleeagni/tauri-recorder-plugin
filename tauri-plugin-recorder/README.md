# tauri-plugin-recorder

Local-first Tauri plugin for microphone recording to WAV files.

## Current Scope
Implemented now:
- `initialize_recorder_runtime`
- `start_recording`
- `stop_recording`
- `set_hotkey_bindings`
- `capture_hotkey`
- `get_runtime_state`
- `set_overlay_mode`
- `get_overlay_mode`
- Events: `state`, `error`, `complete`
- Real microphone capture via `cpal`
- WAV finalization via `hound`
- Timestamp-based file naming (Steno-style token)
- Global hotkeys (macOS only, toggle path)

Out of scope right now:
- Live/interim transcription
- In-plugin Python transcription integration

## Local-Only Consumption (Parent Directory Layout)
This module is intended to be consumed locally from a sibling path.

Expected layout:

```text
<parent-dir>/
  tauri-plugin-recorder/
  <target-app>/
```

Example:

```text
/Users/karthik/merge_conflicts/
  tauri_recorder_plugin/tauri-plugin-recorder/
  steno/
```

## 1. Wire Rust Plugin in Target App
In the target app `src-tauri/Cargo.toml`, add a local path dependency:

```toml
[dependencies]
tauri-plugin-recorder = { path = "../tauri_recorder_plugin/tauri-plugin-recorder" }
```

In target app Tauri builder (usually `src-tauri/src/lib.rs` or `main.rs`):

```rust
tauri::Builder::default()
    .plugin(tauri_plugin_recorder::init())
```

## 2. Wire Frontend API Package from Local Path
The JS/TS API package name is `tauri-plugin-recorder-api`.

In target app `package.json`:

```json
{
  "dependencies": {
    "tauri-plugin-recorder-api": "file:../tauri_recorder_plugin/tauri-plugin-recorder"
  }
}
```

Then install dependencies in the target app:

```bash
npm install
```

If you update API types in this plugin, rebuild its JS bundle:

```bash
cd ../tauri_recorder_plugin/tauri-plugin-recorder
npm install
npm run build
```

Then reinstall in target app:

```bash
cd ../<target-app>
npm install
```

## 3. Frontend Usage

```ts
import {
  initializeRecorderRuntime,
  startRecording,
  stopRecording,
  getRuntimeState,
  setOverlayMode,
  subscribeOverlayState,
  resolveOverlayView,
  CHANNELS,
} from "tauri-plugin-recorder-api";
import { listen } from "@tauri-apps/api/event";

await initializeRecorderRuntime();
await setOverlayMode("consumer");

const unlistenState = await subscribeOverlayState((state) => {
  const view = resolveOverlayView(state, {
    idle: "Idle",
    recording: "Recording",
    transcribing: "Transcribing",
    error: "Error",
  });
  console.log("overlay view", view);
});

const start = await startRecording();

// ... later
const stop = await stopRecording(start.sessionId);
console.log("wav path", stop.result.recordingWavPath);

const snapshot = await getRuntimeState();
console.log(snapshot.state.phase);

unlistenState();
```

## Commands

### `initialize_recorder_runtime`
Returns current `state` and `readiness`.

### `start_recording(outputDir?, fileNamePrefix?)`
Starts microphone capture.
- `outputDir`: optional directory override
- `fileNamePrefix`: currently mapped to output filename pattern

If no override is provided, plugin default destination/pattern is used.

### `stop_recording(sessionId?)`
Stops active capture, writes WAV file, emits `complete`, and returns artifact metadata.

### `set_hotkey_bindings(bindings, recorderConfig)`
Update hotkey bindings. Currently, only `toggle` binding is supported under macOS.
Returns `unsupported_platform` on non-macOS targets.
- `bindings.toggle`: shortcut string (e.g. `Shift+Fn`)
- `recorderConfig`: options for triggered recording (`outputDir`, `fileNamePrefix`)

### `capture_hotkey(timeoutMs?)`
Listens for user keyboard input to capture a shortcut (macOS only).
Returns `unsupported_platform` on non-macOS targets.
Returns `{ status, shortcut }` where status is `captured`, `cancelled`, or `timeout`.

### `get_runtime_state`
Returns snapshot (`state` + `readiness`).

### `set_overlay_mode(overlayMode)`
Sets overlay behavior mode.
- `default`: plugin-managed overlay shell behavior.
- `consumer`: consumer app owns UI rendering and subscribes to state.
- `disabled`: overlay runtime behavior is disabled.

### `get_overlay_mode()`
Returns current overlay mode.

## Events
- `tauri-audio-plugin://state`
- `tauri-audio-plugin://error`
- `tauri-audio-plugin://complete`

## Consumer Overlay Helper
The guest JS package includes helper APIs for consumer-side UI override:

- `subscribeOverlayState(onState, options?)`
  - Sets overlay mode (default `consumer`)
  - Fetches initial state (unless disabled in options)
  - Subscribes to `tauri-audio-plugin://state`
- `resolveOverlayView(state, views)`
  - Maps runtime phase to consumer-provided view values
  - Supports `idle`, `recording`, `transcribing`, `error`, and `fallback`

This keeps consumer boilerplate low while still allowing full custom UI control.

## Output Naming
Default pattern includes timestamp token and writes a WAV artifact. This is intended to be cleanup-friendly and suitable for later transcription handoff by file path.

## Notes
- Microphone permission must be granted by OS.
- This plugin currently targets local desktop usage.
- Transcription should be done downstream by consuming `recording_wav_path` after `stop_recording`.
