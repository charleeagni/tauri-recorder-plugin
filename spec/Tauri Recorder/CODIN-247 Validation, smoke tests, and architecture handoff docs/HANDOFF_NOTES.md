# Architecture Handoff Notes: CODIN-247

## Purpose
Link testing strategy to architecture artifacts so implementation and QA share one reference set.

## Required Diagram References
Use these artifacts as source of truth for runtime boundaries and sequence expectations:
- `spec/Tauri Recorder/Define recorder plugin API contract and event schema/recorder_plugin_component_diagram.mmd`
- `spec/Tauri Recorder/Define recorder plugin API contract and event schema/recorder_plugin_contract_class_diagram.mmd`
- `spec/Tauri Recorder/Define recorder plugin API contract and event schema/recorder_plugin_sequence_runtime.mmd`
- `spec/Tauri Recorder/CODIN-243 Move recorder core modules into tauri-plugin-recorder/codin_243_component_plugin_runtime.mmd`
- `spec/Tauri Recorder/CODIN-243 Move recorder core modules into tauri-plugin-recorder/codin_243_sequence_start_stop.mmd`
- `spec/Tauri Recorder/CODIN-251 Implement macOS overlay runtime via tauri-nspanel/HLD.md`

## Runtime Phase Expectations for Test Assertions
- idle
- recording
- transcribing
- error

## Event Contract Assertions
- state events reflect every externally visible phase transition
- complete event includes artifact metadata for downstream consumption
- error events use typed error code patterns already established in plugin responses

## Handoff Completion Checklist
- smoke matrix is reviewed with implementation owner
- test ownership is assigned for each scenario
- CI lane mapping is agreed (PR/Merge/Nightly)
- diagram links above are validated and accessible in repo
