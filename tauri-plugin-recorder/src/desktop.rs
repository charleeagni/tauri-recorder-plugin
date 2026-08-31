use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::de::DeserializeOwned;
use tauri::{plugin::PluginApi, AppHandle, Emitter, Manager, Runtime};

use crate::audio_capture::{finalize_recording_wav, AudioWorker, CaptureEngineError};
use crate::models::*;
use crate::overlay_runtime::{
    navigate_overlay_if_exists, sync_overlay_shell, DEFAULT_OVERLAY_URL, OverlayRuntimePhase,
};

const STATE_CHANNEL: &str = "tauri-audio-plugin://state";
const ERROR_CHANNEL: &str = "tauri-audio-plugin://error";
const COMPLETE_CHANNEL: &str = "tauri-audio-plugin://complete";

const DEFAULT_FILE_PATTERN: &str = "recording_{timestamp}.wav";

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Recorder<R>> {
    Ok(Recorder {
        app: app.clone(),
        runtime: Arc::new(Mutex::new(RecorderRuntime::new())),
    })
}

pub struct Recorder<R: Runtime> {
    app: AppHandle<R>,
    runtime: Arc<Mutex<RecorderRuntime>>,
}

struct ActiveSession {
    session_id: String,
    started_at: Instant,
    output_destination: EffectiveOutputDestination,
}

struct RecorderRuntime {
    state: RuntimeState,
    output_destination: OutputDestination,
    readiness: Readiness,
    active_session: Option<ActiveSession>,
    session_counter: u64,
    event_counter: u64,
    capture: AudioWorker,

    toggle_shortcut: Option<String>,
    hotkey_recorder_config: RecorderConfig,
    #[cfg(target_os = "macos")]
    shortcut_manager: Option<crate::shortcut::FnShortcutManager>,
    last_toggle_press: Option<Instant>,
    active_recording_trigger: Option<TriggerSource>,
    overlay_mode: OverlayMode,
}

impl RecorderRuntime {
    fn new() -> Self {
        let state = RuntimeState {
            phase: Phase::Idle,
            mic_permission: get_mac_mic_permission(),
            active_toggle_shortcut: None,
        };

        Self {
            readiness: compute_readiness(&state, false),
            state,
            output_destination: OutputDestination {
                policy: DestinationPolicy::AppData,
                base_dir: None,
                subdir: Some("recordings".to_string()),
                file_pattern: Some(DEFAULT_FILE_PATTERN.to_string()),
            },
            active_session: None,
            session_counter: 0,
            event_counter: 0,
            capture: AudioWorker::new(),

            toggle_shortcut: None,
            hotkey_recorder_config: RecorderConfig {
                output_dir: None,
                file_name_prefix: None,
                hide_overlay_on_recording_stop: None,
            },
            #[cfg(target_os = "macos")]
            shortcut_manager: None,
            last_toggle_press: None,
            active_recording_trigger: None,
            overlay_mode: OverlayMode::Default,
        }
    }

    fn next_session_id(&mut self) -> String {
        self.session_counter = self.session_counter.saturating_add(1);
        format!("session-{}-{}", timestamp_token(), self.session_counter)
    }

    fn next_event_id(&mut self, prefix: &str) -> String {
        self.event_counter = self.event_counter.saturating_add(1);
        format!("{}-{}-{}", prefix, timestamp_token(), self.event_counter)
    }

    fn refresh_readiness(&mut self) {
        #[cfg(target_os = "macos")]
        let shortcut_ready = self.shortcut_manager.is_some();
        #[cfg(not(target_os = "macos"))]
        let shortcut_ready = false;

        self.state.active_toggle_shortcut = self.toggle_shortcut.clone();
        self.readiness = compute_readiness(&self.state, shortcut_ready);
    }
}

impl<R: Runtime> Recorder<R> {
    pub fn initialize_recorder_runtime(&self) -> crate::Result<InitializeRuntimeResponse> {
        let state_event = {
            let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.refresh_readiness();
            build_state_event(&mut runtime)
        };

        self.emit_state_event(&state_event);

        let runtime = self.runtime.lock().expect("runtime mutex poisoned");
        Ok(InitializeRuntimeResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            state: runtime.state.clone(),
            readiness: runtime.readiness.clone(),
            shortcut_error: None,
        })
    }

    pub fn start_recording(
        &self,
        output_dir: Option<String>,
        file_name_prefix: Option<String>,
        trigger_source: TriggerSource,
    ) -> crate::Result<StartRecordingResponse> {
        let destination = OutputDestination {
            policy: if output_dir.is_some() {
                DestinationPolicy::CustomPath
            } else {
                DestinationPolicy::AppData
            },
            base_dir: output_dir,
            subdir: None,
            file_pattern: file_name_prefix,
        };

        let effective = self.resolve_effective_output_destination(&destination)?;

        let (session_id, state_event, state) = {
            let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");

            if runtime.state.phase != Phase::Idle {
                let err = crate::Error::invalid_transition(format!(
                    "Cannot start recording while phase is {:?}",
                    runtime.state.phase
                ));
                drop(runtime);
                self.emit_error_event_from_error(&err);
                return Err(err);
            }

            runtime.capture.start().map_err(|capture_err| {
                let err = map_capture_start_error(capture_err);
                self.emit_error_event_from_error(&err);
                err
            })?;

            let session_id = runtime.next_session_id();
            runtime.state.phase = Phase::Recording;
            runtime.active_recording_trigger = Some(trigger_source.clone());
            runtime.active_session = Some(ActiveSession {
                session_id: session_id.clone(),
                started_at: Instant::now(),
                output_destination: effective.clone(),
            });
            runtime.refresh_readiness();

            let state_event = build_state_event(&mut runtime);
            (session_id, state_event, runtime.state.clone())
        };

        self.emit_state_event(&state_event);

        Ok(StartRecordingResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            session_id,
            trigger_source,
            state,
            effective_output_destination: effective,
        })
    }

    pub fn stop_recording(
        &self,
        session_id: Option<String>,
        trigger_source: TriggerSource,
    ) -> crate::Result<StopRecordingResponse> {
        let (captured, recording_path, elapsed, finalized_session_id) = {
            let runtime = self.runtime.lock().expect("runtime mutex poisoned");
            let (active_session_id, active_started_at, active_destination) =
                match runtime.active_session.as_ref() {
                    Some(active) => (
                        active.session_id.clone(),
                        active.started_at,
                        active.output_destination.clone(),
                    ),
                    None => {
                        let err = crate::Error::invalid_transition("No active recording session.");
                        drop(runtime);
                        self.emit_error_event_from_error(&err);
                        return Err(err);
                    }
                };

            if let Some(requested) = session_id.as_ref() {
                if requested != &active_session_id {
                    let err = crate::Error::invalid_transition(
                        "Requested session_id does not match active recording session.",
                    );
                    drop(runtime);
                    self.emit_error_event_from_error(&err);
                    return Err(err);
                }
            }

            let captured = runtime.capture.stop().map_err(|capture_err| {
                let err = map_capture_stop_error(capture_err);
                self.emit_error_event_from_error(&err);
                err
            })?;

            let output_path = build_recording_output_path(&active_destination, &active_session_id);
            (
                captured,
                output_path,
                active_started_at.elapsed(),
                active_session_id,
            )
        };

        let transcribing_state_event = {
            let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.state.phase = Phase::Transcribing;
            runtime.refresh_readiness();
            build_state_event(&mut runtime)
        };
        self.emit_state_event(&transcribing_state_event);

        if let Some(parent) = Path::new(&recording_path).parent() {
            fs::create_dir_all(parent).map_err(|e| {
                let err = crate::Error::new(
                    "capture_finalize_failed",
                    format!("Failed to create output directory: {}", e),
                    false,
                );
                self.emit_error_event_from_error(&err);
                err
            })?;
        }

        finalize_recording_wav(Path::new(&recording_path), &captured).map_err(|capture_err| {
            let err = map_capture_finalize_error(capture_err);
            self.emit_error_event_from_error(&err);
            err
        })?;

        let duration_ms = elapsed.as_millis().max(1) as u64;

        let (result, complete_event, state_event) = {
            let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.active_session = None;
            let _final_trigger = runtime
                .active_recording_trigger
                .take()
                .unwrap_or(TriggerSource::Manual);
            runtime.state.phase = Phase::Idle;
            runtime.refresh_readiness();

            let result = RecordingResult {
                recording_wav_path: recording_path,
                duration_ms,
                sample_rate_hz: captured.sample_rate,
                channels: 1,
                bit_depth: 16,
                delivery_mode: DeliveryMode::File,
                trigger_source: trigger_source.clone(),
            };

            let complete_event = CompleteEvent {
                contract_version: CONTRACT_VERSION.to_string(),
                event_id: runtime.next_event_id("complete"),
                session_id: finalized_session_id,
                trigger_source: trigger_source.clone(),
                emitted_at_ms: now_ms(),
                result: result.clone(),
            };
            let state_event = build_state_event(&mut runtime);

            (result, complete_event, state_event)
        };

        let hide_overlay = {
            let runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.hotkey_recorder_config.hide_overlay_on_recording_stop.unwrap_or(true)
        };

        self.emit_complete_event(&complete_event);
        self.emit_state_event_with_sync(&state_event, hide_overlay);

        Ok(StopRecordingResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            result,
        })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn set_hotkey_bindings(
        &self,
        _bindings: HotkeyBindings,
        _recorder_config: RecorderConfig,
    ) -> crate::Result<SetHotkeyBindingsResponse> {
        let err = crate::Error::new(
            "unsupported_platform",
            "Hotkey management is supported only on macOS.",
            false,
        );
        self.emit_error_event_from_error(&err);
        Err(err)
    }

    #[cfg(target_os = "macos")]
    pub fn set_hotkey_bindings(
        &self,
        bindings: HotkeyBindings,
        recorder_config: RecorderConfig,
    ) -> crate::Result<SetHotkeyBindingsResponse> {
        let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");

        if let Some(toggle_str) = &bindings.toggle {
            let normalized = crate::shortcut::normalize_toggle_shortcut(toggle_str)
                .map_err(|e| crate::Error::new(e.code.as_str(), e.message, false))?;

            // Save old state for atomic rollback if init fails
            let old_manager = runtime.shortcut_manager.take();
            let old_toggle = runtime.toggle_shortcut.clone();

            match crate::shortcut::initialize_shortcuts_with_timeout(
                self.app.clone(),
                1000,
                &normalized,
                shortcut_event_handler::<R>,
            ) {
                Ok(manager) => {
                    runtime.shortcut_manager = Some(manager);
                    runtime.toggle_shortcut = Some(normalized);
                }
                Err(e) => {
                    // Rollback on failure
                    runtime.shortcut_manager = old_manager;
                    runtime.toggle_shortcut = old_toggle;
                    let plugin_err = crate::Error::new(e.code.as_str(), e.message, false);
                    self.emit_error_event_from_error(&plugin_err);
                    return Err(plugin_err);
                }
            }
        }

        // Apply config updates only after successful (or skipped) hotkey update
        if let Some(dir) = recorder_config.output_dir {
            runtime.hotkey_recorder_config.output_dir = Some(dir);
        }
        if let Some(prefix) = recorder_config.file_name_prefix {
            runtime.hotkey_recorder_config.file_name_prefix = Some(prefix);
        }
        if let Some(hide) = recorder_config.hide_overlay_on_recording_stop {
            runtime.hotkey_recorder_config.hide_overlay_on_recording_stop = Some(hide);
        }

        runtime.refresh_readiness();
        let state_event = build_state_event(&mut runtime);
        let response_state = runtime.state.clone();
        drop(runtime);

        self.emit_state_event(&state_event);

        Ok(SetHotkeyBindingsResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            state: response_state,
        })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn capture_hotkey(&self, _timeout_ms: u64) -> crate::Result<CaptureHotkeyResponse> {
        let err = crate::Error::new(
            "unsupported_platform",
            "Hotkey capture is supported only on macOS.",
            false,
        );
        self.emit_error_event_from_error(&err);
        Err(err)
    }

    #[cfg(target_os = "macos")]
    pub fn capture_hotkey(&self, timeout_ms: u64) -> crate::Result<CaptureHotkeyResponse> {
        // Suspend hotkeys by taking the manager, then resuming after.
        let suspended_manager = {
            let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.shortcut_manager.take()
        };

        let result = crate::shortcut::capture_hotkey(Duration::from_millis(timeout_ms));

        let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
        if suspended_manager.is_some() {
            if let Some(toggle_str) = &runtime.toggle_shortcut {
                if let Ok(manager) = crate::shortcut::initialize_shortcuts_with_timeout(
                    self.app.clone(),
                    1000,
                    toggle_str,
                    shortcut_event_handler::<R>,
                ) {
                    runtime.shortcut_manager = Some(manager);
                }
            }
        }

        match result {
            Ok(Some(shortcut)) => Ok(CaptureHotkeyResponse {
                contract_version: CONTRACT_VERSION.to_string(),
                status: CaptureHotkeyStatus::Captured,
                shortcut: Some(shortcut),
            }),
            Ok(None) => Ok(CaptureHotkeyResponse {
                contract_version: CONTRACT_VERSION.to_string(),
                status: CaptureHotkeyStatus::Cancelled,
                shortcut: None,
            }),
            Err(e) => {
                if e.contains("Timed out") {
                    Ok(CaptureHotkeyResponse {
                        contract_version: CONTRACT_VERSION.to_string(),
                        status: CaptureHotkeyStatus::Timeout,
                        shortcut: None,
                    })
                } else {
                    let err = crate::Error::new("capture_failed", e, false);
                    self.emit_error_event_from_error(&err);
                    Err(err)
                }
            }
        }
    }

    pub fn get_runtime_state(&self) -> crate::Result<GetRuntimeStateResponse> {
        let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
        runtime.refresh_readiness();

        Ok(GetRuntimeStateResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            state: runtime.state.clone(),
            readiness: runtime.readiness.clone(),
        })
    }

    pub fn set_output_destination(
        &self,
        policy: DestinationPolicy,
        base_dir: Option<String>,
        subdir: Option<String>,
        file_pattern: Option<String>,
    ) -> crate::Result<ConfigDestinationResponse> {
        let destination = OutputDestination {
            policy,
            base_dir,
            subdir,
            file_pattern,
        };

        validate_destination(&destination)?;

        let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
        runtime.output_destination = destination.clone();

        Ok(ConfigDestinationResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            output_destination: destination,
        })
    }

    pub fn get_output_destination(&self) -> crate::Result<ConfigDestinationResponse> {
        let runtime = self.runtime.lock().expect("runtime mutex poisoned");
        Ok(ConfigDestinationResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            output_destination: runtime.output_destination.clone(),
        })
    }

    pub fn set_overlay_mode(&self, overlay_mode: OverlayMode) -> crate::Result<OverlayModeResponse> {
        let current_state = {
            let mut runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.overlay_mode = overlay_mode.clone();
            runtime.state.clone()
        };

        match &overlay_mode {
            OverlayMode::Disabled => {
                // Force-hide any existing overlay window.
                sync_overlay_shell(&self.app, OverlayRuntimePhase::Idle, DEFAULT_OVERLAY_URL);
            }
            OverlayMode::Default => {
                // Navigate existing window back to default URL if mode switched.
                navigate_overlay_if_exists(&self.app, DEFAULT_OVERLAY_URL);
                sync_overlay_shell(&self.app, map_overlay_phase(&current_state.phase), DEFAULT_OVERLAY_URL);
            }
            OverlayMode::Consumer { consumer_url } => {
                // Navigate existing window to consumer URL if mode switched.
                navigate_overlay_if_exists(&self.app, consumer_url);
                sync_overlay_shell(&self.app, map_overlay_phase(&current_state.phase), consumer_url);
            }
        }

        Ok(OverlayModeResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            overlay_mode,
        })
    }

    pub fn get_overlay_mode(&self) -> crate::Result<OverlayModeResponse> {
        let runtime = self.runtime.lock().expect("runtime mutex poisoned");
        Ok(OverlayModeResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            overlay_mode: runtime.overlay_mode.clone(),
        })
    }

    fn resolve_effective_output_destination(
        &self,
        destination: &OutputDestination,
    ) -> crate::Result<EffectiveOutputDestination> {
        validate_destination(destination)?;

        let resolved_base_dir = match destination.policy {
            DestinationPolicy::AppData => self
                .app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir())
                .to_string_lossy()
                .to_string(),
            DestinationPolicy::CustomPath => destination.base_dir.clone().ok_or_else(|| {
                crate::Error::destination_invalid("Custom path policy requires base_dir.")
            })?,
            DestinationPolicy::Temp => std::env::temp_dir().to_string_lossy().to_string(),
        };

        Ok(EffectiveOutputDestination {
            policy: destination.policy.clone(),
            base_dir: destination.base_dir.clone(),
            subdir: destination.subdir.clone(),
            file_pattern: destination.file_pattern.clone(),
            resolved_base_dir: Some(resolved_base_dir),
        })
    }

    fn emit_state_event(&self, event: &StateEvent) {
        self.emit_state_event_with_sync(event, true);
    }

    fn emit_state_event_with_sync(&self, event: &StateEvent, sync: bool) {
        let _ = self.app.emit(STATE_CHANNEL, event);
        if sync {
            self.sync_overlay_runtime_for_state(&event.state);
        }
    }

    fn emit_complete_event(&self, event: &CompleteEvent) {
        let _ = self.app.emit(COMPLETE_CHANNEL, event);
    }

    pub fn hide_overlay(&self) -> crate::Result<()> {
        sync_overlay_shell(&self.app, OverlayRuntimePhase::Idle, DEFAULT_OVERLAY_URL);
        Ok(())
    }

    fn emit_error_event_from_error(&self, err: &crate::Error) {
        let error_event = ErrorEvent {
            contract_version: CONTRACT_VERSION.to_string(),
            event_id: format!("error-{}", now_ms()),
            emitted_at_ms: now_ms(),
            error: match err {
                crate::Error::Plugin {
                    code,
                    message,
                    retryable,
                    details,
                } => crate::Error::new(
                    code,
                    if let Some(details) = details {
                        format!("{} ({})", message, details)
                    } else {
                        message.to_string()
                    },
                    *retryable,
                ),
                _ => crate::Error::new("internal_error", err.to_string(), false),
            },
        };
        let _ = self.app.emit(ERROR_CHANNEL, &error_event);
    }

    fn sync_overlay_runtime_for_state(&self, state: &RuntimeState) {
        let overlay_mode = {
            let runtime = self.runtime.lock().expect("runtime mutex poisoned");
            runtime.overlay_mode.clone()
        };

        match &overlay_mode {
            OverlayMode::Disabled => {}

            // Default mode: plugin fully controls show/hide.
            OverlayMode::Default => {
                sync_overlay_shell(&self.app, map_overlay_phase(&state.phase), DEFAULT_OVERLAY_URL);
            }

            // Consumer mode: consumer component fully controls show/hide.
            // Plugin only emits state events; no window management.
            OverlayMode::Consumer { .. } => {}
        }
    }
}

fn map_overlay_phase(phase: &Phase) -> OverlayRuntimePhase {
    match phase {
        Phase::Idle => OverlayRuntimePhase::Idle,
        Phase::Recording => OverlayRuntimePhase::Recording,
        Phase::Transcribing => OverlayRuntimePhase::Transcribing,
        Phase::Error => OverlayRuntimePhase::Error,
    }
}

fn map_capture_start_error(err: CaptureEngineError) -> crate::Error {
    crate::Error::new(
        "capture_start_failed",
        format!("Failed to start capture: {}", err),
        true,
    )
}

fn map_capture_stop_error(err: CaptureEngineError) -> crate::Error {
    crate::Error::new(
        "capture_stop_failed",
        format!("Failed to stop capture: {}", err),
        true,
    )
}

fn map_capture_finalize_error(err: CaptureEngineError) -> crate::Error {
    crate::Error::new(
        "capture_finalize_failed",
        format!("Failed to finalize recording artifact: {}", err),
        false,
    )
}

fn validate_destination(destination: &OutputDestination) -> crate::Result<()> {
    if matches!(destination.policy, DestinationPolicy::CustomPath)
        && destination
            .base_dir
            .as_ref()
            .map(|value| value.trim().is_empty())
            .unwrap_or(true)
    {
        return Err(crate::Error::destination_invalid(
            "Custom path policy requires a non-empty base_dir.",
        ));
    }

    if destination
        .subdir
        .as_ref()
        .map(|value| Path::new(value).is_absolute())
        .unwrap_or(false)
    {
        return Err(crate::Error::destination_invalid(
            "subdir must be relative, not absolute.",
        ));
    }

    Ok(())
}

fn build_state_event(runtime: &mut RecorderRuntime) -> StateEvent {
    StateEvent {
        contract_version: CONTRACT_VERSION.to_string(),
        event_id: runtime.next_event_id("state"),
        emitted_at_ms: now_ms(),
        state: runtime.state.clone(),
        readiness: runtime.readiness.clone(),
    }
}

fn compute_readiness(state: &RuntimeState, shortcut_ready: bool) -> Readiness {
    let mut checks = Vec::new();
    let mut issues = Vec::new();

    let (mic_status, recording_ready) = match state.mic_permission {
        PermissionState::Granted => ("ok", true),
        PermissionState::Unknown => ("warning", false),
        PermissionState::Denied => {
            issues.push(Issue {
                code: "mic_permission_denied".to_string(),
                message: "Microphone permission is denied.".to_string(),
                guidance: Some("Grant microphone permission to start recording.".to_string()),
            });
            ("error", false)
        }
    };

    checks.push(Check {
        check_id: "mic_permission".to_string(),
        scope: "recording".to_string(),
        status: mic_status.to_string(),
        code: format!("mic_permission_{}", mic_status),
        guidance: if recording_ready {
            None
        } else {
            Some("Microphone permission is required for recording.".to_string())
        },
    });

    Readiness {
        aggregate_status: if recording_ready {
            AggregateStatus::Ready
        } else {
            AggregateStatus::Blocked
        },
        recording_ready,
        shortcut_ready,
        checks,
        issues,
    }
}

fn build_recording_output_path(
    destination: &EffectiveOutputDestination,
    session_id: &str,
) -> String {
    let mut base = destination
        .resolved_base_dir
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);

    if let Some(subdir) = destination.subdir.as_ref() {
        base.push(subdir);
    }

    let file_pattern = destination
        .file_pattern
        .clone()
        .unwrap_or_else(|| DEFAULT_FILE_PATTERN.to_string());

    let filename = file_pattern
        .replace("{timestamp}", &timestamp_token())
        .replace("{session_id}", session_id);

    base.push(filename);
    base.to_string_lossy().to_string()
}

fn now_ms() -> u64 {
    Utc::now().timestamp_millis().max(0) as u64
}

fn timestamp_token() -> String {
    Utc::now().format("%Y%m%d_%H%M%S_%3f").to_string()
}

#[cfg(target_os = "macos")]
fn shortcut_event_handler<R: Runtime>(
    app: &AppHandle<R>,
    _binding: crate::shortcut::ShortcutBinding,
    is_pressed: bool,
) {
    if !is_pressed {
        return;
    }

    let mut execute_start = false;
    let mut execute_stop = false;
    let mut config_output_dir = None;
    let mut config_file_name_prefix = None;

    {
        use crate::RecorderExt;
        let recorder = app.recorder();
        let mut runtime = recorder.runtime.lock().expect("runtime mutex poisoned");

        if let Some(last_press) = runtime.last_toggle_press {
            if last_press.elapsed() < Duration::from_millis(300) {
                return; // Debounce
            }
        }
        runtime.last_toggle_press = Some(Instant::now());

        println!("event=hotkey_toggle_pressed current_phase={:?}", runtime.state.phase);

        match runtime.state.phase {
            Phase::Idle | Phase::Error => {
                execute_start = true;
                config_output_dir = runtime.hotkey_recorder_config.output_dir.clone();
                config_file_name_prefix = runtime.hotkey_recorder_config.file_name_prefix.clone();
            }
            Phase::Recording => {
                execute_stop = true;
            }
            Phase::Transcribing => {}
        }
    }

    if execute_start {
        println!("action=hotkey_start_recording");
        use crate::RecorderExt;
        if let Err(e) = app.recorder().start_recording(
            config_output_dir,
            config_file_name_prefix,
            TriggerSource::ShortcutToggle,
        ) {
            eprintln!("error=hotkey_start_failed message={}", e);
        }
    } else if execute_stop {
        println!("action=hotkey_stop_recording");
        use crate::RecorderExt;
        if let Err(e) = app
            .recorder()
            .stop_recording(None, TriggerSource::ShortcutToggle) {
            eprintln!("error=hotkey_stop_failed message={}", e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_validation_rejects_absolute_subdir() {
        let destination = OutputDestination {
            policy: DestinationPolicy::AppData,
            base_dir: None,
            subdir: Some("/absolute/path".to_string()),
            file_pattern: None,
        };

        let error = validate_destination(&destination).expect_err("validation should fail");
        match error {
            crate::Error::Plugin { code, .. } => assert_eq!(code, "output_destination_invalid"),
            _ => panic!("unexpected error variant"),
        }
    }

    #[test]
    fn timestamp_pattern_expands_for_filename() {
        let destination = EffectiveOutputDestination {
            policy: DestinationPolicy::Temp,
            base_dir: None,
            subdir: None,
            file_pattern: Some("recording_{timestamp}.wav".to_string()),
            resolved_base_dir: Some(std::env::temp_dir().to_string_lossy().to_string()),
        };
        let path = build_recording_output_path(&destination, "session-x");
        assert!(path.ends_with(".wav"));
        assert!(path.contains("recording_"));
    }
}

#[cfg(target_os = "macos")]
fn get_mac_mic_permission() -> crate::models::PermissionState {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(AVMediaTypeAudio.unwrap()) };
    match status {
        AVAuthorizationStatus::Authorized => crate::models::PermissionState::Granted,
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => crate::models::PermissionState::Denied,
        _ => crate::models::PermissionState::Unknown,
    }
}

#[cfg(not(target_os = "macos"))]
fn get_mac_mic_permission() -> crate::models::PermissionState {
    crate::models::PermissionState::Unknown
}
