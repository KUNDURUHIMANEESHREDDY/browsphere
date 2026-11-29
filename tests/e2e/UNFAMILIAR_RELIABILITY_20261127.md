# Lucia unfamiliar-site reliability gate — 27 November 2026

## Scope
Branch: `feat/lucia-goal-progress-20261126` (base commit `18f4a83`).
Read-only public sources: `web.dev/learn/accessibility` and
`www.w3.org/WAI/tutorials/images`. No personal profile, accounts, submissions,
cloud credentials, or side-effecting MCP actions are needed.

## Changes
- Added `run-lucia-unfamiliar-reliability.ps1`: repeated native chatbox
  execution using one disposable WebView2 profile and unique CDP port per run.
  Every run requires a real run ID, terminal `completed` status, independent
  `evidence_checked` report, source-host matching, and source findings.
  Resource-blocked and timed-out runs do not count as passes.
- Updated `lucia-orchestrator-unfamiliar-live.cjs` to distinguish terminal
  status from intermediate status; fail fast on task-admission rejection; omit
  unrelated UI text from admission logs; and report specialist transitions,
  supervisor reviews, stalled observations and failed actions.
- Extended optional `BROWSER_COMPAT_UNFAMILIAR=1` compatibility coverage
  with two new public documentation sources. The default compatibility test
  remains unchanged.

## Verified results
- WebView2 native cross-site compatibility (including both unfamiliar sites,
  URL readback, permissions and popups): **21/21 passed**.
  File: `logs/unfamiliar-browser-compat-20261127.log`.
- Relevant browser-UI JavaScript tests: **15/15 passed**.
- Rust recovery-focused tests (`cargo test --workspace --locked recovery`):
  **30/30 passed**. File: `logs/p1-recovery-regression-20261127.log`.

## Blocker: genuine local model execution
- The first real chatbox task was correctly rejected *before browsing*:
  local-memory preflight reported **1072 MiB available vs 2048 MiB minimum**.
- Two repetition attempts were correctly classified `resource_blocked`
  (1166 and 1153 MiB), **not** counted as model-driven task results.
  JSON: `logs/lucia-unfamiliar-reliability.json`.
- At inspection time, Ollama held multiple resident local models, alongside
  active user applications. The test did **not** stop or evict unrelated models.
- A follow-up native chatbox run also failed at admission: 1641 MiB free
  after browser startup, below the 2048 MiB inference floor. This confirms
  that measuring prelaunch RAM alone underestimates the browser's footprint.
- The repeatability runner now reserves an extra 1024 MiB for browser startup
  (3072 MiB prelaunch gate); this is not a guarantee that a 3B model will fit.
  The latest prelaunch check safely skipped at 2261 MiB, keeping the report
  resource_blocked instead of claiming an autonomy failure or a pass.
- No unfamiliar-site model autonomy or multi-agent recovery has passed an
  end-to-end test in this session. Browser compatibility is a different result.

## Live execution after memory recovery (27 November)
- A real local-model web.dev task reached native chatbox dispatch and ran 23
  browser actions, with one supervisor intervention, one objective replan, and
  nine stalled observations. The task had zero source findings and no verified
  terminal completion; **failed**, not a pass.
- The trace showed repeated confirmed navigation to `https://web.dev` even
  though the user supplied `https://web.dev/learn/accessibility`. Model clicks
  never resulted in grounded guide evidence. This is an orchestration/navigation
  failure, separate from the earlier RAM admission failures.
- Source fix: reject compound instructions as simple navigation, extract the
  exact public HTTPS path only for read-only source entry, and hand off to
  evidence verification only after reading the requested page. Existing browser
  permission and verifier gates remain intact.
- Targeted Rust regression `compound_read_only_url` passed (1/1). The harness
  also checks the exact source path, not only the domain.
- Patched `cargo build --release --locked` completed successfully and created
  `target/release/browsphere-core.exe`. JavaScript regression: 44/44 passed.
- An immediate patched-binary retest was safely skipped due to only 1077 MiB
  free RAM before browser launch (harness requires 3072 MiB prelaunch).
  Therefore the **patched live end-to-end result remains unverified**, not passed.
- The broader Rust suite command did not produce a result while resources were
  constrained and was stopped; do not count that suite as passing. The targeted
  Rust compound-source regression passed.
- A passing unit test or build is not proof of repaired autonomy.

## Six-run repeatability gate on patched binary
- Ran the requested harness for **3 web.dev + 3 W3C** cases on 27 November.
- All six attempts were skipped by the prelaunch RAM policy. No browser
  actions or model-driven trial took place, so executed=0, passed=0,
  resource_blocked=6, and failed=0 (all_passed=false).
- Corrected the JSON report summary to count RAM-blocked attempts separately
  from actual execution failures. The result is saved at
  `logs/lucia-six-run-acceptance-20261127.json`.
- Windows had less than 500 MiB free by the second gate check, with Ollama
  models resident. No running applications or models were forcibly stopped.
- This is not acceptance: six genuine completed trials with independent
  source evidence are still required.

## Acceptance criteria still open
1. Run each unfamiliar-site case multiple times with a fresh native profile
   when safe local-model headroom is available, or with an explicitly
   configured/authorized provider. Capture full action and specialist traces.
2. Require a real source-backed fact and independent verifier report from each
   source, not merely a loaded page or an action acknowledgement.
3. Reproduce a genuine stalled or failed action, observe a bounded replanning
   or supervisor intervention, and independently verify successful recovery.
4. Any failure or uncertain result remains failed; do not publish a demo-ready
   or production-ready claim until repetition and different-site proof pass.
5. Preserve other working changes in the repository; do not merge or ship
   unverified functionality to `main`.

## Recovery acceptance check
The live harness now requires at least one cited finding. If a trace contains a
failed action or stalled observation, it requires a later supervisor review or
objective replan, followed by an independent `evidence_checked` report and
terminal completion. `-RequireRecovery` makes this sequence mandatory for a
dedicated recovery run, so an ordinary success cannot count as recovery proof.
This checks the order of observed events; a controlled live failure and a
successful 0.8B run are still outstanding. The latest machine check found
approximately 1.1 GiB free, below the 3 GiB browser launch gate.

## Local command
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tests/e2e/run-lucia-unfamiliar-reliability.ps1 -Scenario all -Repetitions 3
```

## Follow-up: genuine Qwen 0.8B failures and bounded verifier repair

Two **executed** native chatbox runs using `qwen3.5:0.8b` were recovered from
`logs/lucia-unfamiliar-08b-now.json`: web.dev failed after 9 actions because
the independent verifier rejected a claim that was not supported by its quote;
W3C failed after 7 actions because the repeated-action guard halted a renewed
verification attempt. Both are **failed**, not successes. The separate six-run
repeatability attempts had **0 executed / 6 RAM-blocked** and must not be
combined into a model-driven success rate.

Surgical working-tree changes in `loop_runner.rs`:
- After the *one* allowed verification-to-research recovery, let a repeated
  `Verification` / `Complete` action reach the ordinary independent evidence
  checker instead of being stopped by the generic browser action loop guard.
  Navigation, clicks, submission and all further recovery attempts remain
  subject to the original guards.
- Strengthened the retry prompt for unsupported claims to require a directly
  matching contiguous quote and to fail if a relevant passage was not observed.
  No verifier thresholds, source-matching rules or completion criteria changed.
- Added `verification_recheck_is_bounded_and_never_exempts_browser_actions`
  as a Rust regression case.
- Corrected the PowerShell runner's stderr handling so `LASTEXITCODE` is
  captured even when a genuine Node failure writes stderr.

Local checks: `node --check` passed, PowerShell AST parser reported **0**
errors, `git diff --check` reported no patch whitespace errors, and the
runner's native-stderr exit probe correctly preserved **exit 7**. A targeted
`cargo test --workspace --locked --jobs 1 verification_recheck_is_bounded_and_never_exempts_browser_actions`
started compiling the app but was terminated to avoid resource exhaustion
after free Windows RAM dropped to ~365 MiB; **no Rust test pass is claimed**.

**Acceptance remains blocked**. The patched Rust binary has not been built
and the real Qwen chatbox cases have not been rerun on it. Once safe
headroom is available, build with one job, execute 3 fresh-profile trials
each on web.dev and W3C, inspect every independently checked source report,
and run one additional genuine failed-action recovery test. Do not merge or
claim production readiness on the strength of unit tests or admission skips.

## Follow-up: low-memory Rust check and stale-executable gate

- Inspected the current Windows checkout on `feat/lucia-goal-progress-20261126`.
  It retains all existing uncommitted changes; no merge or user-app
  termination was performed.
- Windows free physical RAM was ~0.8–1.4 GiB while inspecting. The machine
  does not meet the 3072 MiB live-run prelaunch policy. **No new Qwen
  end-to-end attempt executed or completed in this follow-up**.
- A lightweight low-memory smoke test, `tests/e2e/check-lucia-verification-recheck.py`,
  extracts the actual Rust `bounded_verification_recheck` helper and its
  `verification_recheck_is_bounded_and_never_exempts_browser_actions` test
  from `loop_runner.rs` and compiles them with minimal type stubs using
  `rustc --test`. Result: **1 passed, 0 failed**. This is NOT a full
  `cargo test` and does not prove integration, linking, or live behavior.
- `node --check tests/e2e/lucia-orchestrator-unfamiliar-live.cjs` passed.
  The PowerShell AST parser reported **0 errors** and `git diff --check`
  returned no patch whitespace errors.
- `target/release/browsphere-core.exe` is present but **stale**: its
  modification time predates edited Rust source. The repeatability runner now
  rejects that executable before launching any model. Observed
  `FRESHNESS_GATE_EXIT=1` with the expected stale-executable message.
- Full Cargo regression, new release build, and 3+3 genuine Qwen
  independently verified completions remain **blocked/unverified**.
  Do not count stale-binary rejection as a model-task failure.

After memory headroom is available:
```powershell
cd C:\Users\himan\Downloads\Browsphere
$env:CARGO_BUILD_JOBS = '1'
cargo test --workspace --locked --jobs 1 verification_recheck_is_bounded_and_never_exempts_browser_actions
cargo build --release --locked --jobs 1
powershell -NoProfile -ExecutionPolicy Bypass -File tests/e2e/run-lucia-unfamiliar-reliability.ps1 -Scenario all -Repetitions 3 -ActionModel 'qwen3.5:0.8b'
```
Only run the resource-intensive steps when safe headroom exists. A build
passing alone is not proof of live task completion.

## P0 fix 1/7: Qwen choosing wrong source-navigation actions

Evidence: earlier real-Qwen runs reached the web.dev and W3C verifier with
no independently accepted source facts; another trace navigated from the
explicit guide URL back to the site homepage. Source navigation was
grounded in a live link but not necessarily in the *requested* source path.

Changes in the working tree (not committed or merged):
- `action_intelligence::outside_requested_source_page` rejects navigation and
  observed-link clicks away from a **single user-specified deep HTTPS source**
  for read-only goals asking for a citation, quote, or passage. Same-page
  and descendant links remain allowed; exploratory requests without that
  requirement and root-only goals are not scoped.
- `better_observed_link` no longer replaces a model proposal with an
  out-of-scope link.
- `loop_runner` validates that scope on initial proposal, on one bounded
  model repair, and again at the final policy gate after substitutions.
  The standard DOM, route, approval, and independent evidence gates remain.
- Added Rust unit regression
  `explicit_deep_source_never_becomes_a_homepage_or_sibling_navigation`.

Validation on the connected Windows checkout:
- Extracted the actual Rust source-scope helper and actual
  `requested_compound_page_entry_url` parser and compiled with cached
  `url` dependency and minimal test-only type stubs: **1/1 passed** in
  `python tests/e2e/check-lucia-source-scope.py`. Tested homepage/sibling,
  lookalike host, descendant and same-page links, including observed clicks.
- `rustfmt --edition 2021 --emit stdout` successfully parsed both edited
  Rust modules, and `git diff --check` passed.
- This is a **source-level smoke test** with stubs, not `cargo test`.
  Available RAM was around 1.2-2.0 GiB, so no new full Rust build or live
  Qwen 3+3 native-chatbox acceptance was attempted.

Result: **Code-level source-scope fix implemented; live task completion
unverified**. The next step is a resource-safe full Cargo regression/build,
then repeated genuine Qwen trials against unfamiliar sources. If the tests
still fail, diagnose the next observed action/verification failure; do not
claim a pass based on code compilation or a loaded website.
