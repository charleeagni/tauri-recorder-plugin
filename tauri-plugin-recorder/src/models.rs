use serde::{Deserialize, Serialize};

pub const CONTRACT_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMode {
    Chunks,
    File,
    Both,
}

impl Default for DeliveryMode {
    fn default() -> Self {
        Self::File
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TriggerSource {
    Manual,
    ShortcutPushToTalk,
    ShortcutToggle,
}

impl Default for TriggerSource {
    fn default() -> Self {
        Self::Manual
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DestinationPolicy {
    AppData,
    CustomPath,
    Temp,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OutputDestination {
    pub policy: DestinationPolicy,
    pub base_dir: Option<String>,
    pub subdir: Option<String>,
    pub file_pattern: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EffectiveOutputDestination {
    pub policy: DestinationPolicy,
    pub base_dir: Option<String>,
    pub subdir: Option<String>,
    pub file_pattern: Option<String>,
    pub resolved_base_dir: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Recording,
    Error,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    PushToTalk,
    Toggle,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PermissionState {
    Unknown,
    Granted,
    Denied,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuntimeState {
    pub phase: Phase,
    pub mode: Mode,
    pub active_trigger_source: Option<TriggerSource>,
    pub hotkeys_enabled: bool,
    pub shortcut_ready: bool,
    pub mic_permission: PermissionState,
    pub input_monitoring_permission: PermissionState,
    pub push_to_talk_shortcut: Option<String>,
    pub toggle_shortcut: Option<String>,
    pub recording_format: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AggregateStatus {
    Ready,
    Degraded,
    Blocked,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Check {
    pub check_id: String,
    pub scope: String,
    pub status: String,
    pub code: String,
    pub guidance: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Issue {
    pub code: String,
    pub message: String,
    pub guidance: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Readiness {
    pub aggregate_status: AggregateStatus,
    pub recording_ready: bool,
    pub shortcut_ready: bool,
    pub checks: Vec<Check>,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecordingResult {
    pub recording_wav_path: String,
    pub duration_ms: u64,
    pub sample_rate_hz: u32,
    pub channels: u32,
    pub bit_depth: u32,
    pub delivery_mode: DeliveryMode,
    pub trigger_source: TriggerSource,
}

// Commands schema
// Using snake_case default by serde config (needs #[serde(rename_all = "snake_case")] if struct but fields are already snake_case)

#[derive(Debug, Serialize)]
pub struct InitializeRuntimeResponse {
    pub contract_version: String,
    pub state: RuntimeState,
    pub readiness: Readiness,
    pub shortcut_error: Option<crate::error::Error>,
}

#[derive(Debug, Serialize)]
pub struct StartRecordingResponse {
    pub contract_version: String,
    pub session_id: String,
    pub trigger_source: TriggerSource,
    pub state: RuntimeState,
    pub effective_output_destination: EffectiveOutputDestination,
}

#[derive(Debug, Serialize)]
pub struct StopRecordingResponse {
    pub contract_version: String,
    pub result: RecordingResult,
}

#[derive(Debug, Serialize)]
pub struct GetRuntimeStateResponse {
    pub contract_version: String,
    pub state: RuntimeState,
    pub readiness: Readiness,
}

#[derive(Debug, Serialize)]
pub struct SetHotkeyBindingsResponse {
    pub contract_version: String,
    pub state: RuntimeState,
}

#[derive(Debug, Serialize)]
pub struct CaptureHotkeyResponse {
    pub contract_version: String,
    pub shortcut: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConfigDestinationResponse {
    pub contract_version: String,
    pub output_destination: OutputDestination,
}

// Events schema
#[derive(Debug, Serialize)]
pub struct StateEvent {
    pub contract_version: String,
    pub event_id: String,
    pub emitted_at_ms: u64,
    pub state: RuntimeState,
    pub readiness: Readiness,
}

#[derive(Debug, Serialize)]
pub struct InterimEvent {
    pub contract_version: String,
    pub event_id: String,
    pub session_id: String,
    pub trigger_source: TriggerSource,
    pub seq: u64,
    pub emitted_at_ms: u64,
    pub elapsed_ms: u64,
    pub audio_level_rms: f32,
}

#[derive(Debug, Serialize)]
pub struct ChunkEvent {
    pub contract_version: String,
    pub event_id: String,
    pub session_id: String,
    pub trigger_source: TriggerSource,
    pub seq: u64,
    pub emitted_at_ms: u64,
    pub encoding: String, // fixed to pcm16le
    pub sample_rate_hz: u32,
    pub channels: u32,
    pub data_base64: String,
}

#[derive(Debug, Serialize)]
pub struct ErrorEvent {
    pub contract_version: String,
    pub event_id: String,
    pub emitted_at_ms: u64,
    pub error: crate::error::Error,
}

#[derive(Debug, Serialize)]
pub struct CompleteEvent {
    pub contract_version: String,
    pub event_id: String,
    pub session_id: String,
    pub trigger_source: TriggerSource,
    pub emitted_at_ms: u64,
    pub result: RecordingResult,
}
