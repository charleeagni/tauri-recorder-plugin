# LLD: CODIN-247 Validation, smoke tests, and architecture handoff docs

## Scope
Convert the high-level testing approach into executable suites, explicit case ownership, and clear acceptance boundaries for this repository.

## Existing Baseline
Current in-repo tests are limited to a few unit checks in `src/audio_capture.rs` and `src/desktop.rs`.

## Test Suite Design
### 1) Unit Suite (Rust)
Goal: validate deterministic logic with no OS/device dependency.

Coverage:
- capture lifecycle transition rules and invalid transitions
- output destination validation rules
- filename pattern expansion
- hotkey parsing/normalization helpers that can run without global listeners

Gate:
- run on every PR
- target sub-minute execution

### 2) Integration Suite (Plugin Runtime)
Goal: validate plugin command behavior and state/event contracts.

Coverage:
- initialize runtime returns readiness snapshot
- start/stop command transitions with expected phase progression
- complete event emitted with artifact metadata
- error path emits typed error and returns phase to stable state
- output path resolution in temp/app-data policy modes

Test boundaries:
- use temporary directories for artifact assertions
- avoid real microphone dependency where possible by isolating lifecycle-path tests from audio device behavior
- if direct isolation is blocked, mark device-dependent tests separately and keep them out of PR lane

Gate:
- run in merge/nightly lanes

### 3) Host-App Smoke E2E Suite (Recommended)
Goal: validate real consumer wiring from app to plugin.

Decision:
- keep one minimal sample Tauri app dedicated to plugin verification
- run focused scenarios, not exhaustive combinatorics

Smoke scenarios:
- app boot + plugin init + readiness visible
- start recording from command, then stop, verify WAV artifact exists
- verify state event sequence observed by host app subscriber
- verify transcribe/error path contract from host boundary (success and failure simulation)
- hotkey toggle start/stop regression check (macOS lane)
- overlay show/hide lifecycle check across recording/transcribing/idle/error (macOS lane)

Placement:
- sample app should live under repository-controlled test assets for reproducibility
- keep dependencies minimal and pin versions

Gate:
- happy-path smoke on merge lane
- expanded smoke on nightly lane

### 4) Manual Validation Checklist (macOS)
Goal: cover platform permission and desktop-runtime behaviors with known automation limits.

Checklist items:
- microphone permission denied/granted transitions
- global shortcut conflict behavior
- overlay behavior across displays/spaces and app focus changes
- recording stop during rapid toggle input

Cadence:
- execute before release candidates and after major runtime changes

## Test Data and Environment Rules
- use deterministic temp directories per run
- clean artifacts after each test
- freeze and document timeout constants used in tests
- separate flaky/device-sensitive scenarios from deterministic gates

## CI Matrix Proposal
- PR: unit suite + lightweight integration subset
- Merge: full integration + smoke E2E happy path
- Nightly: merge suite + failure-path smoke + long-run stability scenario

## Story Acceptance Mapping
- Smoke matrix covers readiness/start/stop/transcribe/error paths via integration + host-app smoke suites
- architecture diagrams are linked in handoff notes
- regression checks explicitly include hotkey and overlay lifecycle stability

## Deliverable Files for This Story
- `spec/Tauri Recorder/CODIN-247 Validation, smoke tests, and architecture handoff docs/HLD.md`
- `spec/Tauri Recorder/CODIN-247 Validation, smoke tests, and architecture handoff docs/LLD.md`
- `spec/Tauri Recorder/CODIN-247 Validation, smoke tests, and architecture handoff docs/SMOKE_MATRIX.md`
- `spec/Tauri Recorder/CODIN-247 Validation, smoke tests, and architecture handoff docs/HANDOFF_NOTES.md`
