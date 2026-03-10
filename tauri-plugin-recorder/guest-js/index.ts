import { invoke } from '@tauri-apps/api/core';

export const CONTRACT_VERSION = "0.1.0";

export type DeliveryMode = "chunks" | "file" | "both";

export type TriggerSource = "manual" | "shortcut_push_to_talk" | "shortcut_toggle";

export type DestinationPolicy = "app_data" | "custom_path" | "temp";

export interface OutputDestination {
  policy: DestinationPolicy;
  baseDir?: string | null;
  subdir?: string | null;
  filePattern?: string | null;
}

export interface EffectiveOutputDestination {
  policy: DestinationPolicy;
  baseDir?: string | null;
  subdir?: string | null;
  filePattern?: string | null;
  resolvedBaseDir?: string | null;
}

export type Phase = "idle" | "recording" | "error";

export type Mode = "push_to_talk" | "toggle";

export type PermissionState = "unknown" | "granted" | "denied";

export interface RuntimeState {
  phase: Phase;
  mode: Mode;
  activeTriggerSource?: TriggerSource | null;
  hotkeysEnabled: boolean;
  shortcutReady: boolean;
  micPermission: PermissionState;
  inputMonitoringPermission: PermissionState;
  pushToTalkShortcut?: string | null;
  toggleShortcut?: string | null;
  recordingFormat: string;
}

export type AggregateStatus = "ready" | "degraded" | "blocked";

export interface Check {
  checkId: string;
  scope: string;
  status: string;
  code: string;
  guidance?: string | null;
}

export interface Issue {
  code: string;
  message: string;
  guidance?: string | null;
}

export interface Readiness {
  aggregateStatus: AggregateStatus;
  recordingReady: boolean;
  shortcutReady: boolean;
  checks: Check[];
  issues: Issue[];
}

export interface RecordingResult {
  recordingWavPath: string;
  durationMs: number;
  sampleRateHz: number;
  channels: number;
  bitDepth: number;
  deliveryMode: DeliveryMode;
  triggerSource: TriggerSource;
}

// Responses
export interface InitializeRuntimeResponse {
  contractVersion: string;
  state: RuntimeState;
  readiness: Readiness;
  shortcutError?: any | null;
}

export interface StartRecordingResponse {
  contractVersion: string;
  sessionId: string;
  triggerSource: TriggerSource;
  state: RuntimeState;
  effectiveOutputDestination: EffectiveOutputDestination;
}

export interface StopRecordingResponse {
  contractVersion: string;
  result: RecordingResult;
}

export interface GetRuntimeStateResponse {
  contractVersion: string;
  state: RuntimeState;
  readiness: Readiness;
}

export interface SetHotkeyBindingsResponse {
  contractVersion: string;
  state: RuntimeState;
}

export interface CaptureHotkeyResponse {
  contractVersion: string;
  shortcut?: string | null;
}

export interface ConfigDestinationResponse {
  contractVersion: string;
  outputDestination: OutputDestination;
}

// Commands
export async function initializeRuntime(): Promise<InitializeRuntimeResponse> {
  return await invoke<InitializeRuntimeResponse>('plugin:recorder|initialize_runtime');
}

export async function startRecording(
  deliveryMode?: DeliveryMode,
  destinationOverride?: OutputDestination,
  triggerSource?: TriggerSource
): Promise<StartRecordingResponse> {
  return await invoke<StartRecordingResponse>('plugin:recorder|start_recording', {
    deliveryMode,
    destinationOverride,
    triggerSource,
  });
}

export async function stopRecording(sessionId?: string): Promise<StopRecordingResponse> {
  return await invoke<StopRecordingResponse>('plugin:recorder|stop_recording', { sessionId });
}

export async function setHotkeyBindings(
  pushToTalkShortcut?: string,
  toggleShortcut?: string
): Promise<SetHotkeyBindingsResponse> {
  return await invoke<SetHotkeyBindingsResponse>('plugin:recorder|set_hotkey_bindings', {
    pushToTalkShortcut,
    toggleShortcut,
  });
}

export async function captureHotkey(timeoutMs?: number): Promise<CaptureHotkeyResponse> {
  return await invoke<CaptureHotkeyResponse>('plugin:recorder|capture_hotkey', { timeoutMs });
}

export async function getRuntimeState(): Promise<GetRuntimeStateResponse> {
  return await invoke<GetRuntimeStateResponse>('plugin:recorder|get_runtime_state');
}

export async function setOutputDestination(
  policy: DestinationPolicy,
  baseDir?: string,
  subdir?: string,
  filePattern?: string
): Promise<ConfigDestinationResponse> {
  return await invoke<ConfigDestinationResponse>('plugin:recorder|set_output_destination', {
    policy,
    baseDir,
    subdir,
    filePattern,
  });
}

export async function getOutputDestination(): Promise<ConfigDestinationResponse> {
  return await invoke<ConfigDestinationResponse>('plugin:recorder|get_output_destination');
}

// Events
export const CHANNELS = {
  STATE: "tauri-audio-plugin://state",
  INTERIM: "tauri-audio-plugin://interim",
  CHUNK: "tauri-audio-plugin://chunk",
  ERROR: "tauri-audio-plugin://error",
  COMPLETE: "tauri-audio-plugin://complete"
} as const;

export interface StateEvent {
  contractVersion: string;
  eventId: string;
  emittedAtMs: number;
  state: RuntimeState;
  readiness: Readiness;
}

export interface InterimEvent {
  contractVersion: string;
  eventId: string;
  sessionId: string;
  triggerSource: TriggerSource;
  seq: number;
  emittedAtMs: number;
  elapsedMs: number;
  audioLevelRms: number;
}

export interface ChunkEvent {
  contractVersion: string;
  eventId: string;
  sessionId: string;
  triggerSource: TriggerSource;
  seq: number;
  emittedAtMs: number;
  encoding: string;
  sampleRateHz: number;
  channels: number;
  dataBase64: string;
}

export interface ErrorEvent {
  contractVersion: string;
  eventId: string;
  emittedAtMs: number;
  error: any;
}

export interface CompleteEvent {
  contractVersion: string;
  eventId: string;
  sessionId: string;
  triggerSource: TriggerSource;
  emittedAtMs: number;
  result: RecordingResult;
}
