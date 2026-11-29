# Lucia — Real model-driven WebView2 checkpoint restart (2026-11-28)

## Acceptance verdict

**Narrow native checkpoint restart: PASS (one fully observed positive run, plus repeated positive continuation).**

- **Native acquisition:** A real Windows Tauri/WebView2 disposable browser profile loaded official Python pages. Qwen3.5 0.8B and LFM3 1.7B selected actual acknowledged actions, including LFM3 clicks and a Qwen scroll. No fake model or pre-baked action response was used.
- **Source StageGate:** Research stage 0 completed with a native `stage_gate` receipt. The graph also had two completed observation/recovery nodes. The research checkpoint was persisted in SQLite with only SHA-256 hashes and stage metadata; no raw page text, credentials, action scripts or URLs were persisted in the receipt.
- **Source digest:** The captured source at the checkpoint was `https://www.python.org/downloads/release/python-3152/`, title `Python Release Python 3.15.2 | Python.org`. Exact task-WebView2 SHA-256 digest matched the persisted `page_hash`.
- **Separate-process restart:** The first app process exited; the next Windows app process reused the disposable profile and the explicit `resume research <run-id> <original task>` command. Lucia re-observed the original public source, verified the goal and plan digests, marked the original research StageGate complete **without replaying browser actions**, and proceeded to the second research stage. LFM3 made **two successful model-selected clicks**. The graph reached completion and emitted an `evidence_checked` report. A subsequent positive run repeated this result.
- **Negative replay control:** A different currently observed page rejected with `Original goal, plan or fresh live source differs; no actions replayed`; zero replayed actions; no verified completion.
- **Independent two-source quote readback:** After the actual model-driven run, the test-owned observer reopened **five** citation entries from two official sites in fresh WebView2 pages, independently matched the URL and at least 30 characters of exact contiguous quoted source text: Python `www.python.org/downloads/release/python-3152/` (2 quotes) and Mozilla `www.mozilla.org/en-US/` (3 quotes). **5/5 quote readbacks and both site checks passed.** This is independent source-presence verification, not semantic or factual evaluation of the claims.

## Local changes

- `src-tauri/src/agent/checkpoint.rs`: accepts native-completed observation/recovery nodes in the persisted StageGate, still rejects incomplete or invalid recovery receipts.
- `src-tauri/src/agent/loop_runner.rs`: stable read-only named-source plan for digest matching; skip re-describing already completed graph nodes after rehydration.
- `tests/e2e/lucia-research-restart-live.cjs`: uses the real Lucia dedicated hidden task tab, re-observes via `capture_tab_snapshot(tabId)`, checks the SQLite hash, requires genuine model-selected actions, runs the separate-process negative replay check, and independently re-observes cited WebView2 sources.
- `tests/e2e/run-lucia-research-restart-live.ps1`: isolated native Windows launcher, separate prepare/restart processes, bounded RAM admission, isolated profile and logs.

## Verified commands and logs

- `cargo test --locked --jobs 1 research_stage_restart_regression`: **4/4 passed** including the added native recovery-graph regression.
- `cargo build --locked --jobs 1`: **passed** for the final Rust candidate; executable SHA-256 `472b2c540c19ed87e7dfbbd16397ea62f1c678447dc82933530ff709de9fef4b`.
- Positive/negative live log: `logs/lucia-research-restart-native-20261128/restart-native.log`.
- Acquisition log: `logs/lucia-research-restart-native-20261128/prepare-native.log`.
- The preliminary harness was corrected after detecting an active-tab/task-tab mismatch. Earlier failures, including an immutable-completed-graph-description bug, were genuine and are preserved by the code/test changes; do not count initial failures as successes.

## Important open limitations

1. **Cross-restart support is still only the first completed source stage**, not multiple persisted completed sources. The resumed run can acquire and verify a second source, but cannot yet resume from two saved independently revalidated source stages. Expanding this requires per-stage proofs plus **fresh re-observation of every restored page**; do not reuse old quotes merely from a hash.
2. The two cited pages are a Python release page and Mozilla's general homepage. They are not the exact Python list-comprehension and MDN Array.map references. Even though the native final report said `evidence_checked` and all five quotes were verified as present, **correct domain-specific technical comparison remains unproven**.
3. Only a small number of restarts on one known two-site scenario were run; no independently checked three-repeat unfamiliar-site acceptance matrix, changing-form recovery, or installed Windows clean-machine installer test.
4. Security review of browser actions/MCP permissions, model-independent performance p50/p95/p99, installer/updater and memory benchmarking remain open.

**No commits, pushes, PRs, merges, or Windows installer releases were made. Everything is in the existing local worktree.**
