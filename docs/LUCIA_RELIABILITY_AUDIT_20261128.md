# Lucia reliability review — 28 November 2026

Scope: local `C:\Users\himan\Downloads\Browsphere` checkout on `feat/lucia-goal-progress-20261126`. Preserve existing dirty work; no GitHub push, PR or branch replacement. This document records current evidence, not release approval.

## What is already demonstrated

- Native Tauri 2/WebView2 browser foundation and shared Rust action/model router exist.
- Qwen3.5 0.8B completed four independent model-driven 3-dropdown *fixture* acceptance runs. LFM3 1.7B completed one. Model-selected `select_option` was confirmed with exact native final control values, not only action JSON.
- Native delayed-link fixture passed once using deterministic observed-link action; missing-link safe-stop passed once. Neither proves recovery from an incorrect model-chosen action.
- One narrow real-site research checkpoint restart was demonstrated with a fresh WebView2 re-observation. It did not establish correct Python+MDN research synthesis.
- A W3C named-link real WebView2 run passed once with independently verified destination and model-chosen click.
- Strict multi-source Python list-comprehension + MDN Array.map model-driven research repeatedly failed or was blocked by low memory. Recent executed real-site attempts had no independently verified two-source research answer.

Source evidence: `tests/e2e/COMPLEX_GATE_RETEST_20261128.md`, `tests/e2e/LUCIA_NATIVE_RESTART_REAL_MODEL_20261128.md`, `tests/e2e/LUCIA_TWO_SOURCE_NATIVE_RETEST_20261128.md`, `tests/e2e/ACTION_GROUNDING_STAGEHAND_PLAYWRIGHT_20261128.md`.

## Primary technical weaknesses

1. **P0 Model-to-control grounding and observed outcomes.** Small models still propose off-goal navigation, fail native action schema, or loop on public search pages. Keep model proposals restricted to fresh observed aliases and trusted native allowlists, and treat the *post-action* DOM/navigation receipt as progress—not the action acknowledgement.
2. **P0 Multi-source evidence.** Research stages sometimes progress from homepages, search listings, or irrelevant quoted text. Require source-specific URL and article identity, exact passage readback, relevance to each original requirement, stage checkpoint, and a separate fact/synthesis verifier.
3. **P0 Bounded recovery.** Pause after repeated denied routes, stale controls, CAPTCHA or unresponsive pages; re-observe and change strategy once, without replaying transactions. Demonstrate genuinely model-selected recovery from a wrong click on real sites (not only delayed fixtures).
4. **P1 Model independence.** Keep one JSON/action contract and capability registry. Test each selected model with the same goal, observed page and permissions. Track unsupported capabilities and validation failures; no model-name-specific patches.
5. **P1 Security.** Treat all HTML, screenshot text, retrieved results, MCP payloads and model-supplied plans as untrusted. Keep permission checks, sensitive-field approvals, domain/URL restrictions, secret isolation, OAuth/MCP scopes and no automatic consequential actions. Audit `withGlobalTauri: true` origin scoping and broad `connect-src` before release; CSP is present, not null.
6. **P1 Agent code maintainability.** `loop_runner.rs` is around 486 KB; `evidence_verifier.rs` around 203 KB. Split observation, action binding, step dispatch, stage gates, recovery, and evidence verification into focused modules with behavior-preserving regression tests. Do not simultaneously rewrite WebView2, model router, and UI.
7. **P2 Performance.** RAM headroom on this 16-GB development machine repeatedly fell below 2 GiB, blocking local inference. Measure startup, WebView2 renderer counts, per-tab RSS, run p50/p95/p99, model warmup, cancellation and idle tab memory. Avoid loosening RAM gates without measurements.
8. **P2 Release.** Reproducible Windows NSIS build, updater signing/public key/endpoints, installer integrity, clean-profile install/update/uninstall, fresh-machine tests, and measured installed application behavior remain unverified. Main `tauri.conf.json` uses `downloadBootstrapper` for WebView2; validate offline claims separately.

## Open-source adoption plan (preserve native WebView2)

- **Microsoft Playwright / Playwright MCP (Apache-2.0):** reuse accessible-role snapshots and stale-control practices in *isolated* WebView2/CDP tests. Production CDP exposure must be permission-gated and localhost-only; do not grant an external MCP server uncontrolled access to the user's tabs. The project already has `tests/interop/` groundwork.
  - https://github.com/microsoft/playwright-mcp
  - https://playwright.dev/docs/webview2
- **Stagehand v4 (MIT):** evaluate `observe`, `act`, `extract` as an optional bounded read-only research adapter with the current Rust approval and evidence verifier. Existing `integrations/stagehand-mcp/` is test-only and must not silently become an autonomous privileged runtime.
  - https://github.com/browserbase/stagehand
- **Browser Use (MIT):** benchmark its observation/retry/task-state techniques against Lucia's existing Rust loop. A wholesale Python runtime substitution would add packaging and memory risk, so first adapt individual proven components behind interfaces.
  - https://github.com/browser-use/browser-use
- **LangGraph (MIT):** adapt durable stage-checkpoint and replay-protection ideas, which are already partly implemented in Rust, rather than replace Lucia's orchestration with a Python dependency.
  - https://github.com/langchain-ai/langgraph
- **BrowserGym:** isolated benchmark/evaluation harness only, not an authorization layer or substitute for real WebView2 task receipts.

Preserve upstream licenses, attribution and dependency notices whenever upstream source is actually copied. Design-pattern adaptation is not the same as vendoring upstream code.

## Local changes made in this review

File: `src-tauri/src/router/model_router.rs`.

- Deny unrestricted model `navigate` when the trusted `Allowed navigation JSON` field is absent or malformed. Valid allowlisted URLs remain available; observed DOM clicks remain available.
- Hide `complete` from the browser-action model when the original native completion gate is blocked. Keep the verifier role able to request independent review.
- Add regressions for missing/malformed/empty/valid navigation contracts and role-sensitive completion.
- Correct existing localhost cloud-routing test fixture to supply the same trusted allowed route that the native loop supplies.

Verification: targeted new tests passed, `cargo test --locked -p browsphere-core -- --test-threads=2` passed **635 / 0 failed / 12 ignored**, and 14 Node interop/evaluator contract tests passed. These are source-level and simulated checks, not a fresh real-model end-to-end acceptance pass.
Rust application build: `cargo build --locked -p browsphere-core` passed (22.86 seconds, 23 compiler warnings; no installed-app or real-model task verification). Log: `logs/lucia-strengthening-build-20261128.log`.

## Required acceptance gates

1. One genuinely model-selected action -> successful native dispatch -> fresh WebView2 receipt -> independently checked goal progress.
2. 5 unfamiliar public websites x 3 repetitions x 2 configurable models = at least 30 independently checked task runs; report per-task success/timeout/resource-blocked rates, not just aggregate code tests.
3. Real multi-source research with independently re-opened exact sources and semantically correct fact comparison, not copied homepages.
4. Dynamic forms and wrong-click recovery; no repeated consequential actions; explicit human handoff for unsafe or inaccessible cases.
5. Measured startup, memory, latency and cancellation p50/p95/p99 on target Windows hardware.
6. Security review plus clean-machine signed installer, update and uninstall checks.

Until these gates pass, Lucia is a promising advanced prototype, not production-ready.
