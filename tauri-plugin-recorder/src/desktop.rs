use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::Utc;
use serde::de::DeserializeOwned;
use tauri::{plugin::PluginApi, AppHandle, Emitter, Manager, Runtime};

use crate::audio_capture::{finalize_recording_wav, AudioWorker, CaptureEngineError};
use crate::models::*;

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
}

impl RecorderRuntime {
    fn new() -> Self {
        let state = RuntimeState {
            phase: Phase::Idle,
            mic_permission: PermissionState::Granted,
        };

        Self {
            readiness: compute_readiness(&state),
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
        self.readiness = compute_readiness(&self.state);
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
            trigger_source: TriggerSource::Manual,
            state,
            effective_output_destination: effective,
        })
    }

    pub fn stop_recording(&self, session_id: Option<String>) -> crate::Result<StopRecordingResponse> {
        let (captured, recording_path, elapsed, finalized_session_id) = {
            let runtime = self.runtime.lock().expect("runtime mutex poisoned");
            let (active_session_id, active_started_at, active_destination) = match runtime.active_session.as_ref() {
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

            let output_path =
                build_recording_output_path(&active_destination, &active_session_id);
            (
                captured,
                output_path,
                active_started_at.elapsed(),
                active_session_id,
            )
        };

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
            runtime.state.phase = Phase::Idle;
            runtime.refresh_readiness();

            let result = RecordingResult {
                recording_wav_path: recording_path,
                duration_ms,
                sample_rate_hz: captured.sample_rate,
                channels: 1,
                bit_depth: 16,
                delivery_mode: DeliveryMode::File,
                trigger_source: TriggerSource::Manual,
            };

            let complete_event = CompleteEvent {
                contract_version: CONTRACT_VERSION.to_string(),
                event_id: runtime.next_event_id("complete"),
                session_id: finalized_session_id,
                trigger_source: TriggerSource::Manual,
                emitted_at_ms: now_ms(),
                result: result.clone(),
            };
            let state_event = build_state_event(&mut runtime);

            (result, complete_event, state_event)
        };

        self.emit_complete_event(&complete_event);
        self.emit_state_event(&state_event);

        Ok(StopRecordingResponse {
            contract_version: CONTRACT_VERSION.to_string(),
            result,
        })
    }

    pub fn set_hotkey_bindings(
        &self,
        _bindings: HotkeyBindings,
        _recorder_config: RecorderConfig,
    ) -> crate::Result<SetHotkeyBindingsResponse> {
        let err = crate::Error::new(
            "out_of_scope",
            "Hotkey management is out of scope for CODIN-243.",
            false,
        );
        self.emit_error_event_from_error(&err);
        Err(err)
    }

    pub fn capture_hotkey(&self, _timeout_ms: u64) -> crate::Result<CaptureHotkeyResponse> {
        let err = crate::Error::new(
            "out_of_scope",
            "Hotkey capture is out of scope for CODIN-243.",
            false,
        );
        self.emit_error_event_from_error(&err);
        Err(err)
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
        let _ = self.app.emit(STATE_CHANNEL, event);
    }

    fn emit_complete_event(&self, event: &CompleteEvent) {
        let _ = self.app.emit(COMPLETE_CHANNEL, event);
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

fn compute_readiness(state: &RuntimeState) -> Readiness {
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
        shortcut_ready: false,
        checks,
        issues,
    }
}

fn build_recording_output_path(destination: &EffectiveOutputDestination, session_id: &str) -> String {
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
