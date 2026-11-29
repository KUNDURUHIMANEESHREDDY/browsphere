# Lucia two-source native reliability retest — 2026-11-28

**Scope:** local Windows Rust/Tauri 2/WebView2 project, genuine local model inference, actual Python documentation + MDN complex task, independent Phase3 evaluator. Do not interpret compilation or synthetic tests as cross-site research success.

## Root failures inspected

The previous real LFM3/Qwen run (under `logs/lucia-two-source-research-v2-20261128/`) **failed** after ~167 seconds. It had 13 policy-denied, repeated Python brand-homepage navigation proposals; no observed technical findings on either requested reference. Its first stage never completed.

## Local source fixes made

In `src-tauri/src/agent/loop_runner.rs`:
- `denied_read_only_navigation_fingerprint` tracks normalized denied source/destination route and active stage, excluding URL query, fragment, secrets and volatile DOM states. Added bounded pre-dispatch rejection of four repeated denied routes. This is failure-only, not a permission change.
- Added `observed_model_search_submit_followup`: after a genuine acknowledged model-selected `TypeText` on a non-sensitive observed public search field, allow one *proposal* to press Enter on the uniquely observed **filled** search field in a matching read-only search stage. It never invents a query or selector, stores no typed contents, and still passes all native policy, binding, fresh readback, and independently checked destination rules.
- The contemporaneously edited `repeated_stage_navigation_budget_exhausted` call/test mismatch was reconciled; the existing updated four-argument navigation-budget test passed.
- Added tests `denied_read_only_route_regression` and `observed_model_search_submit_regression`.

## Genuine results — all still FAIL, no success claim

| Fresh Windows debug EXE | Action / planner | Report | Actual result |
| --- | --- | --- | --- |
| `d1df6b2d6ac718cc2b16f1de79089316b3f568c1be6b75831c1d4f4d985ddae4` | Qwen3.5 0.8B / LFM3 1.7B | `logs/lucia-research-denial-bounded-20261128/` | **FAILED timeout** (168.02s); 6 genuine model actions; advanced to Python documentation search stage, but repeated typing and no actual Python+MDN findings |
| `1c4397c0065b419a18ee5ab54454d88d4eec19b64fcef7e55e738ac6c5f5824c` | Qwen3.5 0.8B / LFM3 1.7B | `logs/lucia-research-search-submit-20261128/` | **FAILED** (~63.62s); no action accepted, two proposed actions violated the observed-control schema/alias gate, so search-submit followup was not exercised |
| Same `1c4397...` | LFM3 1.7B / LFM3 1.7B | `logs/lucia-research-search-submit-lfm3-20261128/` | **FAILED** (~140.56s); 4 genuine model actions, one observed change; brand Python homepage detour and repeated denied navigation (13 proposals) before eventually returning to docs and failing model action-schema gate; no verified findings |

For each run, the independent evaluator flags `completed=false`, `independentlyVerified=false`, `correctPythonSource=false`, `correctJavaScriptSource=false`, `distinctTechnicalFindings=false` and `distinctVerifiedSources=false`.

## Checks actually passed

- `cargo test --workspace --locked --jobs 1 denied_read_only_route_regression`: **2/2 passed**.
- `cargo test --workspace --locked --jobs 1 observed_model_search_submit_regression`: **2/2 passed**.
- `cargo test --workspace --locked --jobs 1 repeated_accepted_navigation_budget_regression`: **1/1 passed**.
- `cargo build --locked --jobs 1`: **passed** for the final native debug EXE SHA `1c4397c...`. Warnings remain.
- Rust parse via rustfmt stdout and `git diff --check`: passed.

## Remaining blockers and acceptance

1. Identify the genuine LFM3/Qwen invalid response structure via sanitized test-only `LUCIA_TEST_ACTION_ADAPTER` diagnostics, then repair the **shared** model-output-to-live-control mapping without loosening approval, cross-origin, or observed-reference restrictions.
2. Investigate why Python brand-homepage clicks bypass the initial documentation-host guard and why the read-only pre-dispatch circuit breaker did not stop the 13 denied proposals in the LFM3 run. In particular compare real policy `Deny` versus `RequireApproval` before sanitization; don't invent causes.
3. Repeat real Python+MDN research 3/3 with independent exact-source fact verification and no fallback-to-script masquerading as model actions. Test different models and unfamiliar multi-step sites; mere navigation or valid JSON is insufficient.
4. Run upstream BrowserGym on an **ephemeral CI runner only**. The new workflow is local-only and **has not run**; publication would require separate authorization to push despite the user’s local-only constraint.
5. Installed Windows app, clean-machine installer, security, memory/latency p50/p95/p99 and reliable failure recovery gates remain **OPEN**.

All changes remain in the existing local dirty working tree. No commit, push, PR, merge, or deletion.
