# Lucia P0 recovery sprint: step 1 (2026-11-28)
Local only. No push, commit, or PR. Existing work preserved.

## Source change
`src-tauri/src/agent/objective_gate.rs`: filter ranked replacement candidates that reopen the same HTTP(S) resource (same origin/path and unchanged or removed query/fragment). Distinct query values, section anchors and document paths remain eligible, subject to ordinary native policy. This is a deny-only recovery heuristic, not a new capability or a completion signal. Explicit model navigation and other recovery routes are unaffected.

## Verified source/build checks
- Focused objective gate tests: 12 passed, 0 failed, including two new regressions. `logs/hackathon-objective-gate-regression-20261128.log`.
- Full Rust suite: 658 passed, 0 failed, 12 ignored. `logs/hackathon-full-rust-regression-20261128.log`.
- Native debug build finished in 56.36 s, 24 warnings. `logs/hackathon-recovery-build-20261128.log`.
- Candidate SHA256 `c93ae25425242edf4323e7ebe91a3bb532920398a7909fa5b14045a3e32abefd`.

## Native live trial
Existing genuine-model two-source phase3 scenario, isolated WebView2 profile, Qwen3.5 0.8B action model, LFM3 1.7B planner and supervisor. Started with 3666 MiB free; post-browser measurement 3040 MiB. Report `logs/hackathon-recovery-live-20261128/run-20261128T143855625627Z/results.json`.
Read-only inspection of isolated CDP telemetry during trial: step 2 and step 5 emitted `no_verified_change` after Enter and wrong-action diagnosis. Ranked recovery navigated into unrelated Python documentation topics (What's New, command-line/configuration). The actual public Python docs DOM showed three search forms, all GET and same-origin `/3/search.html`, with a search input named `q` and a submit input. No manual interaction with the running agent or its website was performed. These observations demonstrate an unresolved search-submission issue; they do not prove why CDP Enter failed.
Next engineering target remains P0: investigate browser-native form submission behavior and restrict recovery ranking to the active subject, then repeat the independent complex oracle. Consider a narrowly validated GET search form submission via standard browser form semantics, with no automatic replay, no policy bypass, and independent post-action evidence. No replacement upstream source was copied in this step.
