import { useState, useEffect } from "react";
import {
  initializeRecorderRuntime,
  startRecording,
  stopRecording,
  subscribeOverlayState,
  resolveOverlayView,
  captureHotkey,
  setHotkeyBindings,
  setOverlayMode,
  getOverlayMode,
  RuntimeState,
  CHANNELS,
  CompleteEvent,
  OverlayMode
} from "tauri-plugin-recorder-api";
import { RecorderOverlay } from "tauri-plugin-recorder-api/react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import "./App.css";

// Overlay window: uses the new RecorderOverlay component from the plugin.
// The plugin shows/hides this window; the component handles state subscription.
function OverlayWindow() {
  useEffect(() => {
    document.body.classList.add("is-overlay-window");
  }, []);

  return (
    <div className="overlay-content">
      <RecorderOverlay 
        views={{
          recording: "🔴 Recording...",
          transcribing: "⏳ Transcribing...",
          error: "❌ Error",
          fallback: "Initializing...",
        }}
        options={{ overlayMode: { type: "consumer", consumerUrl: "index.html#overlay" } }}
      />
    </div>
  );
}

function App() {
  const [state, setState] = useState<RuntimeState | null>(null);
  const [readiness, setReadiness] = useState<any>(null);
  const [logs, setLogs] = useState<string[]>([]);
  const [lastResult, setLastResult] = useState<any>(null);
  const [hotkey, setHotkey] = useState<string>("Shift+F1");
  const [isCapturing, setIsCapturing] = useState(false);
  const [overlayModeState, setOverlayModeState] = useState<OverlayMode>({ type: "default" });
  const isOverlay = window.location.hash === "#overlay" || getCurrentWebviewWindow().label === "overlay";

  const addLog = (msg: string) => {
    setLogs((prev) => [new Date().toLocaleTimeString() + ": " + msg, ...prev.slice(0, 49)]);
    console.log(msg);
  };

  const currentIsRecording = state?.phase === "recording";

  useEffect(() => {
    let unlistenState: (() => void) | null = null;
    let unlistenComplete: (() => void) | null = null;

    const setup = async () => {
      try {
        addLog("Initializing recorder runtime...");

        const modeRes = await getOverlayMode();
        setOverlayModeState(modeRes.overlayMode);

        const res = await initializeRecorderRuntime();
        setState(res.state);
        setReadiness(res.readiness);
        addLog(`Initialized. Phase: ${res.state.phase}, Status: ${res.readiness.aggregateStatus}`);
        addLog(`Readiness Object: ${JSON.stringify(res.readiness)}`);

        unlistenState = await subscribeOverlayState((newState, newReadiness) => {
          setState(newState);
          setReadiness(newReadiness);
          addLog(`State changed: ${newState.phase}`);
        }, {
          overlayMode: modeRes.overlayMode,
          includeInitialState: false
        });

        unlistenComplete = await listen<CompleteEvent>(CHANNELS.COMPLETE, (event) => {
          setLastResult(event.payload.result);
          addLog(`Recording complete: ${event.payload.result.recordingWavPath}`);
        });
      } catch (err) {
        addLog(`Error during setup: ${err}`);
      }
    };

    setup();

    return () => {
      if (unlistenState) unlistenState();
      if (unlistenComplete) unlistenComplete();
    };
  }, []);

  if (isOverlay) {
    return <OverlayWindow />;
  }

  const handleStart = async () => {
    try {
      addLog("Starting recording...");
      const res = await startRecording();
      setState(res.state);
      addLog(`Started. Session ID: ${res.sessionId}`);
    } catch (err) {
      addLog(`Error starting: ${err}`);
    }
  };

  const handleStop = async () => {
    try {
      addLog("Stopping recording...");
      const res = await stopRecording();
      addLog(`Stopped. Path: ${res.result.recordingWavPath}`);
    } catch (err) {
      addLog(`Error stopping: ${err}`);
    }
  };

  const handleCaptureHotkey = async () => {
    try {
      setIsCapturing(true);
      addLog("Capturing hotkey... (Press keys now, Esc to cancel)");
      const res = await captureHotkey(5000); // 5s timeout
      setIsCapturing(false);
      
      if (res.status === "captured" && res.shortcut) {
        setHotkey(res.shortcut);
        addLog(`Captured hotkey: ${res.shortcut}`);
      } else {
        addLog(`Hotkey capture: ${res.status}`);
      }
    } catch (err) {
      setIsCapturing(false);
      addLog(`Error capturing hotkey: ${err}`);
    }
  };

  const handleRegisterHotkey = async () => {
    try {
      addLog(`Registering hotkey: ${hotkey}`);
      const res = await setHotkeyBindings({ toggle: hotkey }, {});
      setState(res.state);
      addLog("Hotkey registered successfully.");
    } catch (err) {
      addLog(`Error registering hotkey: ${err}`);
    }
  };

  const toggleOverlayMode = async () => {
    try {
      const newMode: OverlayMode = overlayModeState.type === "default"
        ? { type: "disabled" }
        : { type: "default" };
      addLog(`Setting overlay mode to: ${newMode.type}...`);
      await setOverlayMode(newMode);
      setOverlayModeState(newMode);
      addLog(`Overlay mode set to: ${newMode.type}`);
    } catch (err) {
      addLog(`Error setting overlay mode: ${err}`);
    }
  };

  const enableConsumerMode = async () => {
    try {
      // Consumer mode: plugin spawns NSPanel at the app's overlay route.
      const mode: OverlayMode = { type: "consumer", consumerUrl: "index.html#overlay" };
      addLog(`Setting overlay mode to: consumer...`);
      await setOverlayMode(mode);
      setOverlayModeState(mode);
      addLog(`Overlay mode: consumer (url: index.html#overlay)`);
    } catch (err) {
      addLog(`Error setting consumer mode: ${err}`);
    }
  };

  const view = resolveOverlayView(state, {
    idle: "Idle",
    recording: "🔴 Recording",
    transcribing: "⏳ Transcribing",
    error: "❌ Error",
  });

  // Normalize status for comparison
  const aggregateStatus = readiness?.aggregateStatus?.toLowerCase();
  const canStart = !currentIsRecording && (aggregateStatus === "ready" || !readiness);

  return (
    <div className="container">
      <h1>Recorder Plugin Test</h1>
      
      <div className="status-card">
        <div className="status-item">
          <span className="label">Phase:</span>
          <span className={`value phase-${state?.phase}`}>{view}</span>
        </div>
        <div className="status-item">
          <span className="label">Status:</span>
          <span className="value">{readiness?.aggregateStatus ?? "Unknown"}</span>
        </div>
        <div className="status-item">
          <span className="label">Active Hotkey:</span>
          <span className="value">
            {state?.activeToggleShortcut ? (
              <span className="hotkey-active">✅ {state.activeToggleShortcut}</span>
            ) : (
              <span className="hotkey-inactive">❌ None</span>
            )}
          </span>
        </div>
        <div className="status-item">
          <span className="label">Overlay Mode:</span>
          <span className="value">{overlayModeState.type}</span>
        </div>
      </div>

      <div className="controls-group">
        <h3>Recording Controls</h3>
        <div className="controls">
          <button 
            onClick={handleStart} 
            disabled={!canStart}
            className="btn-start"
          >
            Start
          </button>
          <button 
            onClick={handleStop} 
            disabled={!currentIsRecording}
            className="btn-stop"
          >
            Stop
          </button>
        </div>
      </div>

      <div className="controls-group">
        <h3>Hotkey & Overlay</h3>
        <div className="controls">
          <button 
            onClick={handleCaptureHotkey} 
            disabled={isCapturing}
            className="btn-capture"
          >
            {isCapturing ? "Press Keys..." : "Capture Hotkey"}
          </button>
          <div className="hotkey-display">
            Selected: <span className="hotkey-code">{hotkey}</span>
          </div>
          <button 
            onClick={handleRegisterHotkey} 
            className="btn-register"
          >
            Register Hotkey
          </button>
          <button 
            onClick={toggleOverlayMode} 
            className="btn-overlay"
          >
            {overlayModeState.type === "default" ? "Disable Overlay" : "Enable Overlay"}
          </button>
          <button 
            onClick={enableConsumerMode} 
            className="btn-consumer"
          >
            Consumer Mode
          </button>
        </div>
      </div>

      {lastResult && (
        <div className="result-card">
          <h3>Last Recording:</h3>
          <p>Path: {lastResult.recordingWavPath}</p>
          <p>Duration: {(lastResult.durationMs / 1000).toFixed(2)}s</p>
        </div>
      )}

      <div className="log-container">
        <h3>Logs:</h3>
        <div className="logs">
          {logs.map((log, i) => (
            <div key={i} className="log-entry">{log}</div>
          ))}
        </div>
      </div>
    </div>
  );
}

export default App;
