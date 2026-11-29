# P1 — Model-independent decision grounding
Local engineering verification — 27 November 2026

## Scope and change

- `src-tauri/src/router/model_router.rs`: Unified the proposal context for every provider (Ollama, Bedrock, and OpenAI-compatible endpoints). Each gets the original user goal, current specialist objective, current title/origin, bounded visible page evidence, ranked observed controls, and the same Rust-enforced permitted-action schema and alias validation.
- `src-tauri/src/agent/decision_grounding.rs`: New shared semantic ranking, high-confidence preflight rejections (same-page repeat navigation, metadata or placeholder input, a clearly unrelated link when a topical link is visible), and independently observed post-action progress classification. No provider/model-name logic is in this module.
- `src-tauri/src/agent/loop_runner.rs`: Checks model-proposed actions after live DOM binding and before native policy dispatch, emits categorical grounding telemetry without page content or credentials, and feeds observed grounding into existing stall/recovery evidence rather than treating an acknowledged action as success.
- `src-tauri/src/agent/mod.rs`: Registers the shared module.
- `tests/e2e/lucia-cross-site-live.cjs` and `run-lucia-cross-site-live.ps1`: Instrumented the disposable native model-decision fixture to demand evidence of pre-action grounding and post-action meaningful progress. Skip unrelated browser compatibility cases in model-decision-only test mode.

## Tests actually run

| Check | Result | Notes |
| --- | --- | --- |
| Native Rust diagnostic binary build | PASS | `cargo build --locked -p browsphere-core --release` with a release-profile override lowering browsphere-core optimization to zero to fit available RAM. Not a production-optimized installer build. |
| Focused new grounding Rust tests | PASS, 7/7 | Recognizes without/avoid/excluding/instead of/rather than; ranks and excludes non-goal links across reordered controls, rejects wrong-page progress |
| Shared router Rust tests | PASS, original 3/3 + new excluded-alias test 1/1 | Common action context and schema; rejects excluded link from permitted aliases while retaining other controls |
| Related action-intelligence Rust tests | PASS, 13/13 | Existing evidence, loop and source safeguards |
| Router tiny-schema Rust tests | PASS, 4/4 | Alias, option, read-only field and completion gates |
| JavaScript regression tests | PASS, 79/79 | Existing browser and acceptance harness checks |
| Rust parse, Node syntax, PowerShell test harness parse, Git diff check | PASS | No compilation errors; unrelated warnings remain |
| Genuine Qwen + LFM3 native WebView2 decision matrix | FAIL: 2/8 cases passed | Six positive cases reached the expected article with model/grounding receipts, but none achieved independent verification; both missing-answer cases correctly withheld completion; 0 resource-blocked cases. Native recovery may have contributed to final navigation. |
| Repeated unfamiliar real-website completions | OPEN | At least three independent completions per site and more than one model required |
| Production installer, security audit, startup/RAM performance, clean-machine checks | OPEN | Do not classify production-ready |

## Acceptance gate remaining

The local decision matrix has executed for Qwen3.5 0.8B and LFM3 1.7B. Six positive layout cases reached the expected local fixture page with model and grounding receipts, but all six **failed the independent completion gate**. Both negative missing-answer cases passed fail-closed checks. No case was resource-blocked. Report: `logs/p1-grounding-model-matrix.json`; reproducible script: `tests/e2e/run-p1-grounding-model-matrix.ps1`. The fixture is a disposable local server, **not** an unfamiliar public website.\n\nThe next engineering gate is the stage-1 title reporting and independent verification handoff; a model opening the right article is insufficient. Strengthen per-action evidence correlation (model-selected action -> observed navigation -> goal progress -> verification) before claiming model-driven navigation successes, then repeat on unfamiliar public sites with both models. Measure latency and peak RAM, and independently audit policy/installer/clean-machine performance.

## Repository policy

Work remains in `C:\Users\himan\Downloads\Browsphere-BRPR-fix-20261127` only. The original user checkout is preserved. No commits, pushes, merges, PRs or remote changes have been made.
