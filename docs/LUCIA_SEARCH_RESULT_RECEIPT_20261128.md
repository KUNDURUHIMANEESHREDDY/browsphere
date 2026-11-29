# Lucia search-result receipt verification — 2026-11-28

## Scope

Windows Rust / Tauri 2 / WebView2 native Lucia agent, local branch only. Added `src-tauri/src/agent/search_result_receipt.rs` and made surgical changes to `src-tauri/src/agent/loop_runner.rs`. Existing worktree modifications and model, policy, tab binding and independent source verifier were preserved. No commit, push or PR.

## Native changes

- After an acknowledged, permitted, non-sensitive public search Enter or Search submit, collect fresh same-tab WebView2 DOM snapshots without resubmitting.
- Classify: `result_links_observed`, `destination_changed_unverified`, `no_results_observed`, `no_verified_change`, `blocked`. Only a *new observed goal-relevant link* counts as result-list appearance; no source fact or task completion inferred.
- Emit metadata-only `agent:search_postcondition` (status + run/step IDs), not query text, DOM or URL.
- Do not credit a routine search-submit action unless its result receipt is valid, or the existing exact named-article native verifier has passed. Refrain from calling orchestrator observation on transitional search pages during post-action polling.
- Preserve duplicate Enter protection, native action policy, observation-to-control validation, and independent final research verification.

## Verification

- Rust full suite after changes: **626 passed; 0 failed; 12 ignored** (log `logs/lucia-search-receipt-gated-full-rust-20261128.log`).
- Fresh debug build initially blocked replacing in-use output EXE (`Access is denied`); second build passed without killing installed browser. Log `logs/lucia-search-receipt-gated-rebuild-20261128.log`.
- The genuine Qwen3.5 0.8B + LFM3 1.7B Python/MDN attempt with the original receipt-only build **FAILED** after ~167.84 s (log `logs/lucia-search-receipt-live-console-20261128.log`). It observed typing and Enter, prematurely advanced two stages, then repeated denied navigation. No independently verified Python/MDN source facts.
- The genuine attempt after strict stage-handoff changes on rebuilt EXE SHA256 `74f0f672fef91902658f6731daa9d30d7947454454f631b86db57dc852a7fbf4` **FAILED**, timeout ~168.08 s (log `logs/lucia-search-receipt-strict-live-console-20261128.log`). Despite stricter action receipt, orchestrator source milestones still advanced stage 0 and 1 before MDN, then repeatedly proposed denied recovery navigations. No independently verified source excerpts or two-source comparison.

## Remaining P0

The remaining logic is in the higher-level `searched_reference_milestone_observed`, `sourced_data_stage_ready` and recovery route selection. The current Stage 0/1 can apparently transition on a source milestone but the independent fact verifier rejects the Python source. Do not equate source-stage advancement or search receipt with a verified user task. Need explicit exact-target source evidence binding across stage handoffs, a bounded shared policy-denial circuit breaker and genuine repeated multi-site acceptance. Installer, performance, security and model-matrix gates remain open.
