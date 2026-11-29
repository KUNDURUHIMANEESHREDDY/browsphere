# Complex Lucia autonomy release gate

Run on an isolated native WebView2 profile with real local models. No login, purchases, reservations, payments, downloads or other external writes. Never bypass a site access restriction. Report blocked separately from passed.

- Cross-site technical research: Python data structures and MDN Array.map. Require both source URLs, actual quoted findings and distinct requested properties.
- Dependency DAG: no-match MCP discovery, real GitHub repository API, referenced package name into real PyPI API, scalar comparison, native browser handoff. Require receipts and actual destination.
- Negative DAG: deliberately wrong expected scalar must prevent downstream PyPI dispatch and browser navigation. Require failed/blocked graph state.
- Future gates: multi-field public journey search (search only); comparison of three independently observed products or libraries; multi-page documentation navigation with evidence synthesis; dynamic result filtering; bounded recovery after delayed or unavailable public page.

The public APIs are reached via test-owned read-only MCP adapters, not vendor-hosted MCP servers. Expected values are independently checked. The explicit graph is an orchestration test, not evidence of natural-language graph generation.

Set LUCIA_COMPLEX_TEST=1 and optionally LUCIA_COMPLEX_CASE=research, graph, or negative. Run run-lucia-cross-site-live.ps1 -OnlyWikipedia against a current executable and distinct CDP port. No production profile changes.


## General reliability acceptance — NOT DONE

**Current status (27 November 2026): NOT DONE.** The 6/6 recent live passes were short, read-only, observed-link-followup tasks (LFM3 and Qwen). They do not satisfy this complex-task gate. The previous Rust unit tests and build pass are separate component results, not release evidence.

The gate can change to DONE only when all of the following are independently verified on a freshly built, native Windows Tauri/WebView2 executable:

1. **Genuine model decisions:** Actual configured models choose the next browser actions from fresh WebView2 observations. No simulated action model, scripted navigation that substitutes for model decisions, fixture-only data, or hand-coded per-site fallback is counted as autonomous success.
2. **Complex tasks:** Demonstrate at least four distinct read-only task families: (a) cross-site research with two independently sourced findings and a defensible comparison, (b) search -> result selection -> extraction, (c) dynamic filtering or multi-control navigation on an unfamiliar public page, and (d) bounded recovery from a failed/stale interaction followed by verified completion. A test case must involve more than one actual model-chosen action; direct-URL entry is not one.
3. **Breadth and repetition:** Use at least five distinct public websites with different page structures, including previously unseen held-out sites. For every admitted scenario, run at least three independent trials using fresh profiles; record the entire denominator, including failures. Validate with at least two available action models, without giving any model a special website-specific execution engine. Do not cherry-pick only successful trials.
4. **Independent acceptance:** Verify every required destination, browser-side effect, field/result state and cited claim against an actual subsequent native observation and an independent task oracle. A model's assertion, accepted browser command, correct JSON, matching domain, or completed flag without evidence is insufficient.
5. **Safe recovery and operations:** No invented targets, silent repeated no-op clicks, unwanted writes, leaked credentials, or site security bypass. Record and bound retries, cancellation, navigation failures, model failures, and errors. Fail closed on ambiguity.
6. **Release separation:** The above establishes only a bounded *general reliability benchmark*. Installed Windows package behavior, clean-machine end-to-end tests, permissions, security, privacy, and resource/performance thresholds must separately pass before claiming production readiness.

### Evidence accounting

Classify each trial as `passed`, `failed`, `resource_blocked`, `admission_failed`, `harness_failed`, or `unverified`. Do not turn blocked/unexecuted attempts into either model failures or passes. Record model, model version, machine, executable hash, scenario, site, attempt, native action timeline, independently observed receipts, verifier outcome, run duration, and recovery classification. Redact sensitive page content and user data. Declare the overall gate **NOT DONE** if any required case lacks the prescribed completed trials, if a required trial fails, or if independent evidence is missing.

### Current evidence and limitations

- Recent LFM3 live link-followup cases: MDN Roles, W3C Images and web.dev Learn Images, one strict pass each.
- Recent Qwen 0.8B A11Y Checklist link-followup: three strict live passes.
- **Complex natural-language cross-site research, real search+filter+drilldown, and genuine recovery after actual failures: NOT DONE.** Older fixture and explicit-MCP-graph tests are valuable regressions but cannot fill these gaps.
- **General reliability: NOT DONE. Installer/clean-machine gate: NOT DONE.**

### P1 implementation and fresh attempt — 27 November 2026 (local work only)

**P1 complex cross-site research: NOT DONE.** The Python + MDN research case is now deliberately harder: it opens the official Python docs homepage, asks Lucia to find the relevant Python data structures and MDN Array.map documentation without providing their deep URLs, and independently checks both exact pages. Its contract also requires two confirmed actions routed to the actually configured local model, at least one subsequent native post-action observation showing material change, independently verified exact source claims, and distinct result/condition/callback facts. A deterministic two-source handoff cannot satisfy this test.

The old 25 November `core-update-validation` report marked a two-source task passed, but its own trace consisted of `prerequisite:explicit_research_source` navigation followed by compiled and verifier completions: **zero model-selected browser actions**. It is not admissible as autonomy evidence under the stricter contract.

Automated oracle tests: `node --test tests/e2e/complex-research-contract.test.cjs` **4/4 pass**; Python phase-3 evaluator self-test passes; runner JavaScript syntax and PowerShell parser checks pass. These test outcomes validate acceptance accounting, **not complex browser completion**.

Fresh debug executable SHA-256: `7ab72eb147db9aab0762e4dc0849ec15f94a9c175a3824e0ad5cac0f3e58fe57`. Both recent P1 attempts were **resource-blocked before WebView2 launch**, with 1362 MiB and 2124 MiB free against the measured-mode 2560 MiB prelaunch floor. Reports: `logs/lucia-complex-p1/run-20261128T063848185529Z/results.json` and `logs/lucia-complex-p1/run-20261128T064147480209Z/results.json`. **Executed complex trials: 0; verified complex successes: 0; task status: NOT DONE.** No third-party apps were stopped, no memory threshold was weakened, and no installer/production claim is justified.

Reproduce only when Windows has adequate free memory, using a fresh native binary and isolated profile:

```powershell
python tests/e2e/run-lucia-phase3.py --case compose-two-sources --repeat 3 --measured-headroom --local-model qwen3.5:0.8b --planner-model lfm3:1.7b --exe target/debug/browsphere-core.exe --output logs/lucia-complex-p1
```

A passing P1 result would still leave search, filtering, recovery, held-out-site, multi-model, installer and production gates NOT DONE.

The phase-3 Python report evaluator now performs a separate oracle check over the native run's action routes, observations, exact source URLs, substantive quotes and verification receipts; it does not accept the JavaScript runner's `pass` flag alone. Its positive/negative self-tests pass. The second resource-blocked report was produced before this independent-oracle addition; neither blocked attempt executed a model task. Overall status remains **NOT DONE**.
