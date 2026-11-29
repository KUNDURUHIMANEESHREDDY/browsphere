# Lucia upstream integration matrix — 2026-11-28

All local, no commits/push/PR or production installer replacement. Existing dirty checkout preserved.

| Capability | Reused upstream implementation | Actual integration boundary |
|---|---|---|
| Intent and action selection | Browser Use 1.0.9 | Existing isolated CI comparator; genuine prior Windows Qwen run 0/2. Not promoted into native runtime, because the model-executable Python loop requires isolation and did not establish superiority. |
| Planning and recovery | LangGraph 1.2.20 | NEW `integrations/langgraph-receipts` actual StateGraph and InMemorySaver receipt replay; original native graph and stage-scoped recovery scheduler retain execution authority. No native runtime graph replacement yet. |
| Perception | Stagehand 4.5.0 | Existing optional read-only MCP observe/extract/inspect adapter; separate browser, untrusted proposals only. Not used as native WebView2 observation or automatic recovery. |
| Execution | Playwright Core 1.65.1 and WebView2 | Existing isolated CI interop adapter, native WebView2 execution remains authoritative. No permanent debugger or private profile attachment. |
| Evaluation | BrowserGym Core/MiniWoB 0.14.3 | Existing pinned CI comparator; synthetic environments are supplemental, not live-site or native completion evidence. |

New LangGraph tests 6/6 with installed upstream library; actual native failed graph audited successfully with only two internal completed stages, one checkpoint resume, active MDN stage, pending verification; no verified task. Existing adapter contract tests Browser Use 6/6, BrowserGym 6/6, Stagehand 2/2, Playwright 1/1. These 15 contract tests did not execute upstream browser engines or models. Logs `upstream-langgraph-receipt-tests-20261128.log`, `upstream-langgraph-native-trace-audit-20261128.json` and `upstream-*-contracts-20261128.log`. Prior native recovery planner focused tests 13/13, not full suite.

Current local free memory 1266 MiB, an existing native browser process PID 26088 untouched. New live model and browser runs blocked by the 2560 MiB admission rule; no fresh release. No claim that all seven capabilities are integrated into default production execution. Remaining work: real cross-site model tests of native recovery and source binding; compare upstream task success, latency and memory on isolated public profiles; verify any advisory adapter can map to a fresh native observed control without authorization expansion; independent security/licensing and clean Windows installer checks. P0 NOT_DONE.
