# Smoke Matrix: CODIN-247

## Purpose
Define concrete smoke scenarios with expected outcomes for recorder plugin validation.

## Matrix
| ID | Area | Scenario | Steps | Expected Result | Gate |
|---|---|---|---|---|---|
| SMK-01 | Readiness | Runtime initialization | Start host app, call initialize command | Readiness returned, phase is stable (`idle` or explicit error) | Merge |
| SMK-02 | Lifecycle | Start recording | Call start command from idle | Phase moves to `recording`, state event emitted | Merge |
| SMK-03 | Lifecycle | Stop recording | Call stop command for active session | Phase reaches `transcribing` then `idle`; complete event includes WAV path | Merge |
| SMK-04 | Artifact | WAV output existence | Run start/stop once | Returned WAV path exists and is non-empty | Merge |
| SMK-05 | Error path | Start failure handling | Simulate start precondition failure | Typed error surfaced; error/state events emitted; runtime remains recoverable | Nightly |
| SMK-06 | Error path | Stop failure handling | Simulate stop/finalize failure | Typed error surfaced; runtime transitions to stable state | Nightly |
| SMK-07 | Transcribe contract | Post-stop success handoff | Execute successful stop pipeline | Expected transcribe/handoff signal available to consumer boundary | Nightly |
| SMK-08 | Transcribe contract | Post-stop failure handoff | Simulate downstream transcribe failure | Failure is surfaced without crashing runtime lifecycle | Nightly |
| SMK-09 | Hotkey | Toggle start/stop | Configure toggle binding and press shortcut twice | First press starts recording, second press stops; debounce prevents rapid duplicate trigger | Nightly (macOS) |
| SMK-10 | Overlay | Phase visibility mapping | Move through recording/transcribing/idle/error | Overlay visible for active phases, hidden for idle/error, no lifecycle break on overlay fault | Nightly (macOS) |

## Exit Criteria
- All Merge-gate scenarios pass before task closure.
- Nightly scenarios pass for two consecutive runs before release tagging.
