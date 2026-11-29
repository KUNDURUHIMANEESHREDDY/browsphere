# Lucia: observed action grounding from upstream patterns — 2026-11-28

## Scope and upstream reference

Native Windows Rust/Tauri 2/WebView2 Lucia action execution, preserving its existing policy and independently verified completion gates.

- Stagehand: observe a possible action before acting; the existing `integrations/stagehand-mcp` bridge remains a **separate, experimental, read-only browser** and was not given access to the user’s Tauri WebView2 tab.
- Playwright MCP: treat snapshot control references as ephemeral; stale or changed references must fail rather than silently resolve to another element.
- These are *adapted design principles*, **not a claim that the Stagehand or Playwright MCP packages are deployed in Lucia's production runtime**. No upstream source was copied or vendored.

## Source changes (local working tree)

- `src-tauri/src/agent/loop_runner.rs`:
  1. `current_control_matches_observed_action` checks that a proposed click, type, keypress, option selection or checkbox operation still points to the same uniquely identified native control, and that URL, tag, role, visible label, destination, submit/sensitivity flags, input/search state, checked state and options have not changed.
  2. After inference, model proposal, any recovery substitution and policy checks, the runner takes a **new native WebView2 DOM observation** immediately before an allowed control action. It mirrors the original source-specific snapshot mode, including explicit-link and named-research snapshots.
  3. If the target disappeared, changed or cannot be read, the action is **denied**. This is a rejection-only control; no action is auto-invented, no approval granted, no completion assumed.
  4. `child_click_dispatch_allowed` prevents child-workflow's specialized link executor from bypassing that final native rejection. Child scope and independent post-action effects remain required.
  5. Added Rust regressions `observed_reference_pre_dispatch_regression` (stale link, changed href/label/sensitivity/submit, missing/ambiguous ID, changed form state and options) and `scoped_click_policy_regression` (denied child link cannot dispatch).

## Actual test results

| Gate | Result |
| --- | --- |
| `rustfmt --edition 2021 --emit stdout src-tauri/src/agent/loop_runner.rs` | Parsed successfully |
| `git diff --check -- src-tauri/src/agent/loop_runner.rs` | Passed |
| `cargo test --workspace --locked --jobs 1 observed_reference_pre_dispatch_regression -- --nocapture` | **3/3 passed** |
| `cargo test --workspace --locked --jobs 1 scoped_click_policy_regression -- --nocapture` | **1/1 passed** |
| `node --test tests/interop/playwright-interop-policy.test.cjs integrations/stagehand-mcp/url-policy.test.mjs` | **3/3 passed** |
| `cargo build --locked --jobs 1` | **Passed** (warnings), after separate test wrapper naturally released a locked EXE |
| Real native Windows W3C Images-link trial, Qwen3.5 0.8B / LFM3 1.7B | **1/1 independent verified completion** |

Fresh built executable SHA-256: `01fe2c983e055dd3890c28330a4617d4372ccb066c20f4d6f1a8469a2e320223`, `target/debug/browsphere-core.exe`.

Live W3C test command:
```powershell
.\tests\e2e\run-lucia-unfamiliar-reliability.ps1 -Scenario w3clink -Repetitions 1 -ActionModel 'qwen3.5:0.8b' -SupervisorModel 'lfm3:1.7b' -ExecutablePath 'C:\Users\himan\Downloads\Browsphere\target\debug\browsphere-core.exe' -ReportPath 'C:\Users\himan\Downloads\Browsphere\logs\lucia-grounded-snapshot-w3c-20261128.json' -MeasuredStartupHeadroom -CollectVerifierDiagnostics
```
Independent report: `logs/lucia-grounded-snapshot-w3c-20261128.json`. Report says `executed=1`, `passed=1`, `final_status=completed`, `model_actions=1`, `observed_requested_link_clicks=1`, `source_path_verified=true`, `findings=1`, `denied_actions=0`, `failed_actions=0`, `seconds=66.1`, same EXE hash.

## Still open — do not claim production readiness

- This establishes only **one successfully completed real short navigation-and-finding trial** after the new guard. Repeated cross-model trials on more unfamiliar sites are still needed.
- **Multi-step cross-site Python + MDN research remains failed/unverified**, as do dynamic forms and real recovery under live conditions. This change does not cure Qwen's prior invalid-action JSON errors by itself.
- A fresh snapshot reduces stale-reference risks but is not an atomic browser action; additional per-element in-page invariant checks would further narrow the remaining readback-to-dispatch race.
- Performance impact of the extra pre-dispatch DOM capture has not been benchmarked at p50/p95/p99. No clean-machine installer, code signing or full MCP/credentials security acceptance was done.
- The existing Stagehand read-only test bridge was **not** promoted into Lucia's consumer runtime. Playwright interop remains a test-only upstream adoption.

Everything remains in the user's local working tree. **No git commit, PR, merge, push, file deletion, or process termination** was performed.
