# Lucia P0: action-to-result grounding (local working tree, 2026-11-28)

## Goal and invariant
WebView2 dispatch acknowledgments are **not** task progress. For each browser action, compare fresh native state from the same task tab to a pre-action observation. Require the intended effect to be stable and relevant before advancing an objective. Never automatically replay an uncertain submit/Enter/action, and never let the model's confidence override a missing receipt.

## Existing architecture preserved
- Rust/Tauri 2 and Microsoft WebView2 remain Lucia's authoritative executor and policy boundary.
- Reused Playwright patterns for ephemeral observed controls and independent readback. Existing pinned Playwright interop is limited to isolated Windows CI, not added to the consumer runtime. No upstream source files were copied or vendored.
- The existing independent source, form, navigation and completion verifiers remain authoritative; this patch narrows routine action accounting and native readback.
- The repository's other dirty changes were preserved; no commit/push/PR.

## Implemented
- `src-tauri/src/agent/dom_extractor.rs`: optional native `structure.scroll_y` captured by WebView2; non-sensitive public text inputs and editors expose occupancy-only `search_state` (empty/filled), never actual input values.
- `src-tauri/src/agent/action_intelligence.rs`: action-specific effect check. Typing requires the targeted public field/editor to change; select/toggle must reflect the exact requested state; scroll requires changed native scrollY. Click/key requires a new destination, targeted state, newly relevant control/dialog, dialog closure or stronger relevant observed content. A cosmetic repaint or unrelated control is not progress. SPA control rebinding is permitted only if the semantic target is unique.
- `src-tauri/src/agent/loop_runner.rs`: include scroll position in semantic fingerprint; reobserve after scroll and ordinary actions, bounded wait and two matching stable observations; mark missing/nonmatching effects unverified instead of successful; only record verified effects in orchestrator counters and recovery flags. Move verified-step accounting ahead of stage completion checks to avoid blocking single-step verified navigation/submission. Preserve separately verified exact-link, search, form, navigation and completion gates.
- Added regression tests for fake repaints, wrong control, dropdown/checked-state, scroll, and settling without action replay.

## Verification
- `cargo test --offline --manifest-path src-tauri/Cargo.toml --bin browsphere-core --jobs 1 action_intelligence::tests:: -- --nocapture`: **14 passed, 0 failed**, before the final loop accounting adjustment. Local log: `logs/lucia-action-result-unit-20261128.log`.
- `cargo test --offline --manifest-path src-tauri/Cargo.toml --bin browsphere-core --jobs 1 post_action -- --nocapture`: **1 passed, 0 failed**, compiled before the final recovery-flag cleanup. Local log: `logs/lucia-action-result-post-action-20261128.log`.
- `node --test tests/interop/playwright-interop-policy.test.cjs`: **1 passed**, CI-only local-CDP safety policy, not a WebView2 live trial.
- `rustfmt --edition 2021 --emit stdout` on each changed Rust file parsed successfully, and `git diff --check` passed.
- Final source-level Rust regression run also passed after the completion-ordering change: **14/14** `action_intelligence::tests::`, **15/15** `live_loop_recovery_tests::`, and **24/24** `orchestrator::tests::` (**53 passed, 0 failed**). Compiler warnings only. Log: `logs/lucia-action-result-final-regressions-20261128.log`.
- Repeatable live native Windows app tasks remain an acceptance gate. The existing debug executable predates the current source; available RAM was about 2.3 GiB with other Rust jobs and a browser process present, below the harness's 2.5/3 GiB prelaunch gate. I did not bypass that gate or claim a current live run.

## Known limitations / acceptance gates
- Input readback is redacted to public field occupancy; replacing one nonempty value with another is not independently established by occupancy alone, and sensitive-field value matching is deliberately not exposed.
- `scroll_y` tracks window scrolling; nested scrolling containers need a separate bounded native receipt.
- Download queued is not download completed; existing download-completion and final task-verifier gates still apply.
- Refresh native executable; run repeated genuine-model tasks on multiple unfamiliar sites and real recovery cases, recording independent pass/fail counts; measure action-to-observation p50/p95/p99 and memory impact.
- Review permissions, untrusted page data, secrets and MCP routes; check offline Windows installer on a clean machine before any production-readiness claim.
