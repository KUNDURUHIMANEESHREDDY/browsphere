# P0 conflict reconciliation — first verified checkpoint

Base: main 38310dd; preserved local source: b00551b; original pre-consolidation main: 2f7ff93.

The 21 paths below came from the original three-way merge preview, not from the current Git index (the previous history-preservation merge intentionally left the active runtime unchanged). This checkpoint integrates selected changes without undoing the newer security and verification logic. "Partial" is not a completed acceptance gate.

| Original conflict path | Disposition |
| --- | --- |
| .github/workflows/build-windows.yml | Integrated real-site capability/bridge gate and explicit evidence-contract checks; retained existing native visual, Playwright MCP, Rust and installer gates. |
| .gitignore | Already combined in main, retained cache/archive exclusions. |
| docs/LUCIA_UNIFIED_MODEL_ORCHESTRATION.md | Appended earlier evidence as explicitly historical notes, not current verification. |
| docs/UPSTREAM_REUSE_PLAN.md | Retained main's additional documented upstream failures and acceptance boundaries. |
| docs/integrations/STAGEHAND_RMCP.md | Retained main's documented hostname policy, redirect regression and unresolved SSRF limits. |
| integrations/stagehand-mcp/stagehand-readonly.mjs | Retained pre-navigation domain restrictions, same-source readback and exact extraction source checks. Did not adopt the older removal of these safeguards or unverified model-optional initialization. |
| src-tauri/src/agent/action_intelligence.rs | Open: reconcile exact per-control readback and observed search-result grounding without weakening main's cited-source restrictions. |
| src-tauri/src/agent/evidence_verifier.rs | Open: reconcile the split verifier and source-evidence logic against main's newer checks. |
| src-tauri/src/agent/loop_runner.rs | Partial: sanitized browser audit now distinguishes observed objective progress from dispatch success and unrelated navigation; remaining recovery/stage integrations open. |
| src-tauri/src/agent/mcp.rs | Open: reconcile the local changes against main's expanded MCP permission and readback paths. |
| src-tauri/src/agent/policy.rs | Open: named-link and next-source search policy must be integrated with native evidence and permissions, not blindly copied. |
| src-tauri/src/agent/vision.rs | Retained main's continuous live frame stream and bounded failure handling instead of reverting to single screenshots. |
| src-tauri/src/router/compact_decision_adapter.rs | Integrated bounded observed control criteria, alias-only non-authoritative hints, literal loopback endpoint validation, proxy/redirect isolation; new Rust unit tests added but not executed locally. |
| src-tauri/src/router/model_router.rs | Partial: updated compact-advisor call; remaining provider-independent routing and output normalization changes open. |
| tests/e2e/lucia-local-model-server.cjs | Retained main's request-local alias support, modal recovery and separate semantic-review fixture. |
| tests/e2e/lucia-orchestrator-unfamiliar-live.cjs | Partial: require confirmed selected-model browser progress in addition to the existing independent evidence, artifact and recovery gates; remaining link/research cases open. |
| tests/e2e/model-route-contract.cjs | Integrated strict progress accounting using native confirmed status; sanitized origins are not full URLs and dispatch acknowledgments do not prove effects. |
| tests/e2e/model-route-contract.test.cjs | Added negative completion-only, scroll, denied, wrong model and dispatch-only cases. |
| tests/e2e/run-lucia-installed-model-matrix.ps1 | Partial: unique per-trial reports and fail-closed zero eligible/unresolved results; expanded named-link scenario coverage deferred. |
| tests/e2e/run-lucia-multistep.ps1 | Retained newer CI-only upstream Playwright MCP and CDP interop routes, plus native vision and installed interop options. |
| tests/e2e/run-lucia-unfamiliar-reliability.ps1 | Partial: per-trial logs/ports/profiles, restored environment, executable hash, separate resource/admission/UI/harness failures and explicit model progress gate. Named-link case expansion deferred. |

## Evidence from this checkpoint

- Windows Rust cargo check --manifest-path src-tauri/Cargo.toml --locked --offline --jobs 1: passed; 24 warnings, no compile errors. This is typechecking, not a linked application or Rust test run.
- Targeted Node test suites: 28 passed, 0 failed (model route/evidence contract, native alias and mock form controls, real-Qwen configuration, window controls, capability UI, Playwright loopback policy and Stagehand URL/MCP contracts).
- Rust syntax parsing (three edited runtime modules), PowerShell syntax parsing (two acceptance scripts), Windows CI YAML parsing, and git diff --check: passed.
- No full Rust unit/regression test run, new installer, clean-machine run, live model-driven public-site acceptance or measured performance result was obtained. Available RAM was approximately 2550 MiB at the last check, below the existing 3072 MiB default real-model launch gate. Do not lower that gate to manufacture a pass.
- The earlier source snapshots and the archived BRPR code remain reachable in main history. No credentials, archived executables or local test logs are added here.

P0 remains open. The remaining changes need explicit functional reconciliation and fresh tests, especially action-specific target effects, the independent verifier, recovery/stages, MCP policy and provider routing. No production-readiness claim is made.
