# Lucia Python + MDN cross-site research — focused repair and acceptance

**Date:** 2026-11-28 UTC  
**Worktree:** local `C:\Users\himan\Downloads\Browsphere`, dirty tree retained. No commit, push, PR or merge.

## Baseline failure

The initial genuine local-model phase-3 case `compose-two-sources` used Qwen3.5 0.8B for actions, LFM3 1.7B for planning, native Windows Tauri/WebView2, real Python/MDN websites and independent cross-site proof requirements.

One run (executable SHA-256 `fc9296b7c99e53d0bd1b6b2168e03410793663f1cb97d77cb4ffb5f4321c53c6`) **failed** at 167.16 seconds: action trace contained a Python.org brand-homepage detour and recurring model-directed navigation while the first documentation stage stayed active; no exact Python+MDN source findings and no final independent verification. Diagnostic `sourcePath` and `targetPath` values were redacted to origin/path, excluding URL credentials/query/fragment. Report: `logs/lucia-research-focused-20261128/run-20261128T080748016280Z/results.json`.

## Implemented (local only)

1. `src-tauri/src/agent/loop_runner.rs`: `starting_documentation_stage_action_allowed` restricts a first **browser** stage explicitly described as starting from a documentation homepage to the native observed HTTPS documentation host. It blocks a model-selected Python.org brand-homepage detour or premature unrelated-domain navigation. Later stages and unrelated tasks remain governed by the normal native policy. This never grants permission or counts completion.
2. `tests/e2e/lucia-cross-site-live.cjs`: incremental run-ID event collection instead of a last-400-event window; sanitized action source/target paths and observation-phase diagnostics. No weakened independent oracle.
3. `src-tauri/src/router/model_router.rs`: accept a model's explicit top-level scroll/navigate action shape through the same **strict shared schema and alias validator** already used for nested actions. No invented action, URL, alias, or permission.
4. `tests/e2e/run-lucia-phase3.py` and `run-lucia-cross-site-live.ps1`: opt-in, isolated native action-adapter diagnostics. Only a known flag is forwarded through the restricted environment. Native diagnostic output describes JSON shape and observed-control reference class without logging raw model output, page content, URLs or credentials.
5. `tests/e2e/check-lucia-doc-stage-boundary.py` plus native Rust regression tests for first-stage documentation host restrictions and top-level explicit action parsing, including negative cases.

## Verified checks

- Native Rust `cargo test --workspace --locked --jobs 1 starting_documentation_boundary_regression`: **1 passed**.
- Native Rust `cargo test --workspace --locked --jobs 1 top_level_model_actions_still_require_the_shared_observed_contract`: **1 passed**.
- Low-memory extracted production Rust guard smoke: **1 passed**.
- Independent complex/model/failure evaluator Node suite: **11 passed**.
- `cargo build --locked --jobs 1`: **passed** for source-boundary executable SHA `b532543416adbe2652068d3dbd2ed135e096c6c00ab9600ef0455d865724ebb3` and later adapter executable SHA `9b1c81acdd0e04957621a2881bf3fb1330e02e508fee7f13a58ef51cd2337257`.
- Latest Python syntax, JS syntax, PowerShell AST parser, and `git diff --check`: **passed**.

## Live acceptance after repair (important)

- **Source-boundary build** SHA `b5325434...`: one admitted genuine model test **FAILED**, ~59 seconds: Qwen could not emit a valid shared-schema browser action after two attempts. No source-backed completion. Report: `logs/lucia-research-doc-boundary-20261128/run-20261128T081743427330Z/results.json`.
- **Adapter build** SHA `9b1c81ac...`: one admitted genuine model test **FAILED**, ~49.89 seconds with the same class of action-schema error. No verified Python+MDN completion. Report: `logs/lucia-research-adapter-fixed-20261128/run-20261128T082301083257Z/results.json`.
- Diagnostic reruns were **RESOURCE_BLOCKED before launch**, not model failures: free RAM 2523 MiB, 2526 MiB and 2438 MiB against the runner's 2560 MiB prelaunch threshold. Their reports are under `logs/lucia-research-adapter-diagnostic-20261128`, `logs/lucia-research-adapter-retry-20261128`, and `logs/lucia-research-diagnostic-captured-20261128` respectively.
- The safe adapter diagnostic was wired in, but the last live attempt with the whitelisted flag was resource-blocked. The precise live invalid model-output shape has **not** yet been confirmed. Do not infer it from the new normalization unit test.

## Gate decision

**Complex multi-step cross-site research: FAILED / NOT DONE.** Full verified completion is not established by the Rust unit tests or successful debug build. The next gate is a resource-admitted real diagnostic run, inspect the sanitized `LUCIA_TEST_ACTION_ADAPTER` shape and alias classifications, fix only a demonstrated provider-neutral parsing/grounding mismatch, then rerun at least three independently checked Python+MDN completions. Afterward test unrelated research sites, dynamic forms, bounded recovery, and the installed Windows release. Installer, clean-machine behavior, security and measured performance remain open.
