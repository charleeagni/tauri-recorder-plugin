# HLD: CODIN-247 Validation, smoke tests, and architecture handoff docs

## Scope
Define a pragmatic testing strategy for `tauri-plugin-recorder` that validates recorder lifecycle, transcription handoff, hotkeys, and overlay behavior without over-relying on one heavyweight end-to-end suite.

## Problem Statement
Current tests are minimal unit checks. The story requires explicit readiness/start/stop/transcribe/error coverage, plus regression checks for hotkeys and overlay lifecycle.

## Core Decision
Use a layered strategy instead of only one app-level E2E flow.

A sample host app E2E test is the right strategy for final confidence, but it should be the top layer only.

## Test Layers
### Layer 1: Fast deterministic unit tests
Validate pure logic and state transitions in Rust modules.

### Layer 2: Plugin integration tests
Validate command contracts, event emission order, and artifact outputs through plugin runtime boundaries.

### Layer 3: Host-app smoke E2E
Boot a minimal Tauri sample app that consumes the local plugin and executes critical user journeys.

### Layer 4: Manual platform verification checklist
Target macOS-specific concerns that are hard to fully automate in CI (permissions, global hotkey conflicts, overlay behavior across spaces/displays).

## Why This Split
- Keeps PR feedback fast and stable.
- Avoids flaky UI/system-test over-dependence.
- Preserves confidence for real runtime wiring with one focused E2E lane.

## Coverage Goals Mapped to Story
- Readiness validation: runtime initialize and readiness snapshots.
- Lifecycle validation: `idle -> recording -> transcribing -> idle` and stop/error recovery.
- Transcription handoff validation: post-stop flow, success and failure paths.
- Hotkey regression validation: binding, capture, debounce, start/stop trigger behavior.
- Overlay validation: phase mapping and graceful degradation on failures.
- Handoff docs: architecture references and phased sequence references from spec artifacts.

## Execution Model
- PR lane: Layer 1 + selected Layer 2 tests.
- Merge lane: full Layer 2 matrix + smoke E2E happy path.
- Nightly lane: expanded E2E + resilience/failure scenarios + manual checklist sync.

## Deliverables
- Detailed LLD for test harness and suite composition.
- Smoke matrix with explicit steps/expected outcomes.
- Architecture handoff notes linking existing component/sequence diagrams in the recorder spec area.

## Non-Goals
- Broad UI automation for every host app variant.
- Full cross-platform parity in this task.
- Refactoring recorder runtime solely for test purity, unless required blockers are found.
