# Lucia: bounded restart from verified intermediate research — 2026-11-28

## Why this exists
Browser Use and LangGraph motivated preserve/verify/continue rather than replay/restart. This is **native Rust/Tauri/WebView2** code, not the upstream Python Browser Use or LangGraph runtime.

## Current scope: exactly one read-only source stage
- When the **first** browser/research stage has passed native StageGate and a **second** browser/research stage remains, Lucia records a narrow resume receipt in `workflow-checkpoints.sqlite3`.
- The `research_stage_receipts` table holds only SHA-256 digests of the **original goal, ordered specialist plan, URL+title+visible source excerpt**, plus the next stage number and expiry. No webpage URL, quote, user message, model output, actions, secrets, form values or credentials are persisted.
- The existing graph journal remains separate. Both receipt types expire in 24 hours, have bounded record counts, and are cleared together with the checkpoint-clear operation.
- A user can explicitly ask: `resume research <original run UUID> <exact original task text>`. They must open the same public source page again in the current Browsphere WebView before requesting resume.
- Lucia first requests **fresh WebView2 DOM**. It independently regenerates the original specialist plan, checks that the plan and the entire captured page exactly match the receipt, then rehydrates only stage 0's observed source from the **fresh** snapshot and advances to the pending stage.
- Previously completed actions are **not** replayed. Any change in goal, model-generated plan, source page, restricted page, login/sensitive fields, expired/missing receipt, private mode, inherited tools, or unsupported stage fails closed.
- Final factual success is still subject to the existing independent source verifier; restored stage state is not a verified final report, not a claim that a model performed a new action, and not proof of source authenticity.

## Code
- `src-tauri/src/agent/checkpoint.rs`: hashed receipt, 24h TTL, checked load, clean-up, regression tests.
- `src-tauri/src/agent/orchestrator.rs`: restore previously observed source into current in-memory evidence without inventing action receipts.
- `src-tauri/src/agent/loop_runner.rs`: opt-in resume command; native planner check before action; save new receipt only after source-stage gate, never after a denied navigation.
- Existing stage-specific evidence retention and verifier-targeted recovery remain intact.

## Confirmed tests
- New restart receipt validation: 2/2 passed initially.
- Legacy checkpoint tests: 4/4 passed.
- Source-retention and targeted-recovery tests: 3/3 passed.
- Native Windows debug build: passed. Initial build SHA-256 `76cf0f106bc874084f4d11c3abf93545c31fa329061d36757af9ff4f50300769`.
- Final restart, safety, and checkpoint deletion regression: **3/3 passed**.
- Final `cargo build --locked --jobs 1`: **passed**; executable SHA-256 `3cc673513c48fd0dcdabfa2ad389d7a4a50a9f87ab69b2af4aa81ca9e6613729` (30 compiler warnings).

## Unverified or limited
- No **live installed-app** restart acceptance run yet, and no verified 3/3 complex Python+MDN autonomous research. Most recent existing real Qwen test `logs/lucia-browser-use-langgraph-20261128` **failed by timeout**.
- Only **one** verified intermediate public source stage is resumable. Arbitrarily many sources, navigation after a model plan shifts, and full crash recovery of an interrupted form/task are intentionally **not supported**. Source content changing invalidates the checkpoint.
- Model planning consistency, per-source factual quotes, and multiple genuine model-selected steps must pass independently on unfamiliar sites before increasing checkpoint scope.
- Installer, clean-machine checks, security audit and p50/p95/p99 measurements remain open.

No pushes, commits, merges or pull requests were performed. All changes remain in the current local worktree.
