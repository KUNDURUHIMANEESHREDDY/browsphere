# Lucia cross-model and complex-task acceptance — 2026-11-28 UTC

## Tested revision and policy

- Local Windows checkout: `C:\Users\himan\Downloads\Browsphere`.
- All six completed Qwen/LFM **real-model short-task** trials and the first real complex-task trial used `target/debug/browsphere-core.exe` with SHA-256 `75bc15cecaf298f9a290de028741eeaf16348bb30e8dbd511a0792a29a4afe7b`.
- Native Tauri/WebView2 with isolated disposable profiles, fresh CDP ports, native Ollama, and independent post-action source verification. These were not mock browser/model runs.
- All work local. Existing dirty working tree preserved. No commit, merge, PR, push, installer execution, user-data access or third-party process termination.

## Fresh cross-model live trials

| Real website/task | Action model | Independent verified completion | Model actions | Observed requested link clicks | Source path / finding |
| --- | --- | ---: | ---: | ---: | --- |
| W3C Tutorials -> Images | qwen3.5:0.8b | 3/3 | 1 each | 1 each | verified, 1 finding each |
| web.dev Learn -> Images | lfm3:1.7b | 3/3 | 1 each | 1 each | verified, 1 finding each |

- Reports: `logs/qwen-w3c-repeatability-20261128.json`, `logs/lfm-webdev-repeatability-20261128.json`. Each has native executable SHA, attempts, checks, durations and raw log paths.
- Combined short-task result: **6/6 on this build**, in addition to the separately recorded genuine Gemma 9/9 suite. These tasks require a single model-selected navigation/click and one source-backed finding; they are NOT a complex autonomy pass.
- Commands:
```powershell
.\tests\e2e\run-lucia-unfamiliar-reliability.ps1 -Scenario w3clink -Repetitions 3 -ActionModel qwen3.5:0.8b -SupervisorModel lfm3:1.7b -ExecutablePath target/debug/browsphere-core.exe -ReportPath logs/qwen-w3c-repeatability-20261128.json -MeasuredStartupHeadroom -CollectVerifierDiagnostics
.\tests\e2e\run-lucia-unfamiliar-reliability.ps1 -Scenario webdevlink -Repetitions 3 -ActionModel lfm3:1.7b -SupervisorModel lfm3:1.7b -ExecutablePath target/debug/browsphere-core.exe -ReportPath logs/lfm-webdev-repeatability-20261128.json -MeasuredStartupHeadroom -CollectVerifierDiagnostics
```

## Genuine complex-task failure (not blocked)

- Command: `python tests/e2e/run-lucia-phase3.py --case compose-two-sources --repeat 1 --measured-headroom --local-model qwen3.5:0.8b --planner-model lfm3:1.7b --exe target/debug/browsphere-core.exe --output logs/lucia-complex-followup-20261128`.
- Goal: discover list-comprehension documentation starting at the Python docs homepage, discover official MDN `Array.map`, compare resulting values and filtering/callback behavior, and cite precise observed evidence.
- One admitted real model trial ran for **168.11 seconds**, `status=timeout`, `exitCode=1`, **FAILED**. Eight native model-routed `navigate` actions were recorded. No captured post-action observation, no exact source page verification, no Python/MDN findings, no completed research response. The independent Python oracle rejected it. The planner remained on its first navigation stage.
- Evidence: `logs/lucia-complex-followup-20261128/run-20261128T075733044014Z/results.json` and neighboring `compose-two-sources-attempt-1.log`.
- Important distinction: these navigation dispatch receipts were marked `confirmed`, but they **do not constitute objective progress**. The trace alone does not establish whether the destination page changed transiently or whether post-action telemetry was lost. Do not conflate an empty captured observation list with proof that WebView2 never changed.
- Candidate engineering focus: better stage-scoped progress and admission of new URL/observed destination, a bounded recovery or fail-fast result for repeated no-gain navigation, and durable post-action telemetry. The model plan's first stage coupled a Python docs homepage navigation with a much harder comprehension-section requirement, potentially preventing stage advancement. This is an observed diagnostic clue, not a proven single root cause.

## Local diagnostic improvement

- Edited only the existing test harness `tests/e2e/lucia-cross-site-live.cjs`: add `safePublicPath` and record sanitized observed `sourcePath`, model-proposed `targetPath`, and all observation phases for each attempt. It excludes URL credentials, queries and fragments. These fields are **diagnostics only** and do not relax the independent complex-task pass predicate.
- `node --check tests/e2e/lucia-cross-site-live.cjs` **passed**.
- Focused complex/model-route evaluator test suite **7/7 passed** after this edit; earlier combined evaluator/failure-classification suite **11/11 passed**. Unit tests cannot turn a live failure into a pass.
- Attempted one fresh rerun at `logs/lucia-complex-diagnostic-20261128`. The runner correctly marked it `resource_blocked` before WebView2 launch: **1632 MiB** free, required **2560 MiB**. No model trial executed, so this is not counted as another model failure.
- Concurrent build work altered `target/debug/browsphere-core.exe` between attempts, from SHA `75bc15...` to `0b82906729524f25e33dfba7c51ef54ccda836d71418902b237b41e3f8f145d3` (modified 08:02:06 UTC). At last check, two Cargo processes and rustc were present; available RAM had dropped to **1489 MiB**. These jobs were not killed. Repeat tests must pin a **fresh stable executable hash** after the local build contention has stopped.

## Installed-app, performance and security gates

- Existing `dist/Browsphere-Offline/Browsphere-Offline-setup.exe` and `dist/Installer-Acceptance-Target/debug/bundle/nsis/Browsphere_0.1.0_x64-setup.exe` were both `NotSigned` under Windows Authenticode. They predate the newest debug executable; the former contains older Qwen manifests and not the Gemma compact layout. No clean-machine/installed-app acceptance was performed. Current candidate installer **NOT VERIFIED**.
- Tauri default capability inspected: `core:default`, limited window controls and `updater:default`; `src-tauri/tauri.conf.json` has a non-null CSP. This is a **configuration spot-check**, not a penetration test or full page/MCP/credentials security review.
- Measured free-memory headroom for real trials, but no reproducible startup p50/p95, per-profile WebView2 resident-memory benchmark or fresh-installer RAM results. System-wide WebView2 working-set totals contain unrelated user apps and must not be represented as Browsphere-specific.
- The planned real-site dynamic-form, genuine failure recovery, five-held-out-site and complex multi-model three-repetition gates were NOT executed/NOT VERIFIED in this session due to the active complex failure and resource/build contention.

## Gate judgment

- Repeated, genuine **short site navigation** with Qwen and LFM: **PASS (3/3 each)** for these selected sites and executable hash.
- General complex-task reliability: **NOT DONE** (one admitted live failure).
- Robust new diagnostic telemetry: **source change implemented and syntax/contract checked; live diagnostic rerun blocked**.
- Fresh candidate installer, clean-machine E2E, signed distribution, security and performance: **OPEN**.
