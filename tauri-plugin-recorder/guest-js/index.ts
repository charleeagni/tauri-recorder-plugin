import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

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

export type Phase = "idle" | "recording" | "transcribing" | "error";

export type OverlayMode =
  | { type: "default" }
  | { type: "consumer"; consumerUrl: string }
  | { type: "disabled" };

export type PermissionState = "unknown" | "granted" | "denied";

export interface RuntimeState {
  phase: Phase;
  micPermission: PermissionState;
  activeToggleShortcut?: string | null;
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

export type CaptureHotkeyStatus = "captured" | "cancelled" | "timeout";

export interface CaptureHotkeyResponse {
  contractVersion: string;
  status: CaptureHotkeyStatus;
  shortcut?: string | null;
}

export interface RecorderConfig {
  outputDir?: string | null;
  fileNamePrefix?: string | null;
}

export interface HotkeyBindings {
  pushToTalk?: string | null;
  toggle?: string | null;
}

export interface ConfigDestinationResponse {
  contractVersion: string;
  outputDestination: OutputDestination;
}

export interface OverlayModeResponse {
  contractVersion: string;
  overlayMode: OverlayMode;
}

// Commands
export async function initializeRecorderRuntime(): Promise<InitializeRuntimeResponse> {
  return await invoke<InitializeRuntimeResponse>('plugin:recorder|initialize_recorder_runtime');
}

export async function startRecording(
  outputDir?: string,
  fileNamePrefix?: string
): Promise<StartRecordingResponse> {
  return await invoke<StartRecordingResponse>('plugin:recorder|start_recording', {
    outputDir,
    fileNamePrefix,
  });
}

export async function stopRecording(sessionId?: string): Promise<StopRecordingResponse> {
  return await invoke<StopRecordingResponse>('plugin:recorder|stop_recording', { sessionId });
}

export async function setHotkeyBindings(
  bindings: HotkeyBindings,
  recorderConfig: RecorderConfig
): Promise<SetHotkeyBindingsResponse> {
  return await invoke<SetHotkeyBindingsResponse>('plugin:recorder|set_hotkey_bindings', {
    bindings,
    recorderConfig,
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

export async function setOverlayMode(overlayMode: OverlayMode): Promise<OverlayModeResponse> {
  return await invoke<OverlayModeResponse>('plugin:recorder|set_overlay_mode', {
    overlayMode,
  });
}

export async function getOverlayMode(): Promise<OverlayModeResponse> {
  return await invoke<OverlayModeResponse>('plugin:recorder|get_overlay_mode');
}

// Events
export const CHANNELS = {
  STATE: "tauri-audio-plugin://state",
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

export interface OverlayRenderContext {
  state: RuntimeState;
}

export interface OverlayPhaseViews<T> {
  idle?: T;
  recording?: T;
  transcribing?: T;
  error?: T;
  fallback?: T;
}

export function resolveOverlayView<T>(
  state: RuntimeState | null | undefined,
  views: OverlayPhaseViews<T>
): T | null {
  if (!state) {
    return views.fallback ?? null;
  }

  if (state.phase === "recording") {
    return views.recording ?? views.fallback ?? null;
  }

  if (state.phase === "transcribing") {
    return views.transcribing ?? views.fallback ?? null;
  }

  if (state.phase === "error") {
    return views.error ?? views.fallback ?? null;
  }

  return views.idle ?? views.fallback ?? null;
}

export interface OverlayStateSubscriptionOptions {
  overlayMode?: OverlayMode;
  includeInitialState?: boolean;
}

export async function subscribeOverlayState(
  onState: (state: RuntimeState, readiness: Readiness) => void,
  options: OverlayStateSubscriptionOptions = {}
): Promise<() => void> {
  const mode: OverlayMode = options.overlayMode ?? { type: "consumer", consumerUrl: "index.html#overlay" };
  const includeInitial = options.includeInitialState ?? true;

  await setOverlayMode(mode);

  if (includeInitial) {
    const snapshot = await getRuntimeState();
    onState(snapshot.state, snapshot.readiness);
  }

  return await listen<StateEvent>(CHANNELS.STATE, (event) => {
    onState(event.payload.state, event.payload.readiness);
  });
}

export async function hideOverlay(): Promise<void> {
  await invoke('plugin:recorder|hide_overlay')
}
