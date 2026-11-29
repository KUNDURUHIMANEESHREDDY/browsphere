# Lucia source-bound research stages and denied-route recovery — 2026-11-28

## Scope and constraints
All edits are local in `C:\Users\himan\Downloads\Browsphere`, on the existing dirty worktree. Do not commit, push, PR, merge or overwrite unrelated edits. The installed app and other user processes were not terminated. Backups are under `logs/source-binding-backups/`.

## Native changes
- `src-tauri/src/agent/orchestrator.rs`: added a source-specific reference receipt. For requested, original-goal-grounded reference acquisition, reject a bare homepage, search listing, index, short text or repetitive topical boilerplate. The acquired source must be from the exact current native DOM page, including matching URL, title and source excerpt. The first documented-site search stage also requires a same-origin original source.
- The Browser/Research stage only pins a reference source when its receipt meets that stage's objective; a Data stage following an exact reference must bind to that earlier source and satisfy its objective, not merely match some goal keywords somewhere in retained history.
- `src-tauri/src/agent/loop_runner.rs`: the same stage-scoped denied-navigation resource is keyed without query or fragment. An unrelated allowed interaction cannot reset denials; a verified new stage receives a separate budget. After its first denial, that destination is excluded from offered model navigation choices and from the ranked prerequisite/recovery paths inspected in this change. The existing third-denial guard remains an explicit unverified failure, not a false completion. No page text, token, query or secret is emitted in this ledger.
- Existing model-independent native action authorization, live-control binding, and independent claim/quote verifier remain in place.

## Tests
- Source binding regression: 3 passed, 0 failed (`logs/source-binding-regression-20261128.log`).
- Denied-route regression: 2 passed, 0 failed (`logs/denied-source-recovery-regression-20261128.log`).
- Full offline Rust suite after final recovery filtering: **633 passed, 0 failed, 12 ignored** (`logs/source-binding-denial-final-rust-20261128.log`).
- `git diff --check`: passed, only expected Windows LF/CRLF warnings.
- Fresh offline native Windows debug build: **passed** (`logs/source-binding-denial-final-build-20261128.log`). Executable SHA-256: `9524A5BC029812194FA85340212C2A42F6B0F042192B370751EFA158A572B318`.

## Live research acceptance
- A real Python list comprehension + MDN Array.map comparison trial was attempted with Qwen3.5 0.8B (action) and LFM3 1.7B (planner), targeting a freshly built executable.
- The harness blocked execution at prelaunch: **2306 MiB free / 2560 MiB required** (`logs/lucia-source-binding-recovery-console-20261128.log`).
- Inspection found memory used by WebView2/browser, Infina, Raycast, Windows services, and other applications; they were left running.
- Memory subsequently recovered to 3439 MiB free. A second genuine model-driven attempt using the final executable proceeded and **FAILED** after 169.55 seconds with agent state `timeout`. Evidence: `logs/lucia-source-binding-final-live-console-20261128.log` and `logs/lucia-source-binding-final-live/run-20261128T111257351573Z/compose-two-sources-attempt-1.log`.
- It executed genuine Qwen-selected navigation and text entry, and native search Enter interactions. It advanced the Python reference-search and extraction stages and navigated to Bing during the unfinished MDN stage. The independent acceptance evaluator reported zero verified sources and no validated Python/MDN technical findings; it did not complete the two-source task. Stage advancement does not prove the source meets the final fact/quote oracle.
- The run showed **no policy-denied navigations**, so the new deny/choice filter was tested in Rust, **not** exercised by the genuine live run. Denied-loop recovery efficacy remains unverified on real sites.
- Therefore **complex autonomous research remains NOT DONE**. Full installer, security, performance and repeated model/website acceptance gates remain open.

## Remaining priority
The next native engineering step is verified source extraction and cross-site discovery: ensure the Python stage provides source-exact factual quotations (not just a topical reference), then ensure Lucia selects and reaches the actual MDN reference and verifies its callback/new-array facts. Run repeated held-out research tasks, genuine policy-denial recovery trials and installed-app checks. Record independently verified outcomes separately from compilation and unit tests.
