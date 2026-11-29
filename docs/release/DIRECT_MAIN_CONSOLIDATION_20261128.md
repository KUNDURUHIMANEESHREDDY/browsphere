# Direct-main consolidation: 2026-11-28

This consolidation preserves all known local branch histories without overwriting the newer main implementation. It is a history-preservation merge, not a claim that the entire local Lucia implementation has been reconciled or validated.

- Previous main: `2f7ff93`.
- Local 180-file snapshot: `b00551b`.
- Archived 20-file BRPR source snapshot: `22851cc252c36c4a8280ec1e1e791ae1d37340bc` (separate merge parent, not runtime code).
- Other local branch tips preserved as merge parents or ancestors: `7897311`, `1995ed3`, `e072a8f`, `04bfb06`, `f7cd541`.
- Active tree intentionally retains the main runtime and security policy. The frontend window-control change, accessibility CSS, new historical engineering notes and local-cache exclusions are integrated into the active tree. Imported engineering notes describe their original source snapshots, not validation of this combined checkout.
- A merge preview of the 180-file snapshot against main reported 21 conflicts, including the agent loop, action grounding, evidence verifier, MCP permission handling, policy and model router. Those runtime changes remain available in the snapshot commit for deliberate reconciliation. No blanket conflict overwrite was used.
- Targeted Node tests: 18 passed, zero failed (window controls, mock form controls and real-Qwen configuration). These are not live model-driven website tests.
- Full Windows build, installed application, security review, measured performance and repeated unfamiliar-site acceptance remain unverified on this combined checkout. Do not treat this merge as production readiness.
- Local backup executables, test logs, prototype directories and generated dependency caches remain local; no secrets or binary archives were intentionally published. A limited credential-pattern scan found no matches in the unpublished commits and archived source files; this is not a comprehensive secret audit.
