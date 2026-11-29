# Lucia upstream browser-agent combination — local integration checkpoint
**Date:** 2026-11-28  
**Working directory:** `C:\Users\himan\Downloads\Browsphere`  
**Git policy:** No commits, PRs, merges, pushes or changes to user's existing Windows processes.

## Exact division of responsibility

| Upstream | Existing Browsphere code | Integration decision / evidence |
| --- | --- | --- |
| Stagehand (MIT) | `integrations/stagehand-mcp` | Separate, read-only upstream browser proposal/extraction bridge. **Not** attached to the user's WebView2 or shipped with the installer. Its source and network policy tests passed 2/2. |
| Browser Use (MIT) | `integrations/browser-use-qwen` | Genuine upstream Python agent comparator limited to disposable CI. Prior official real-model trial timed out (0/2), so it is NOT proof of autonomy. Source verification and CI-only test controls passed 6/6 this session. |
| agent-browser (Apache-2.0) | Native reference principles under `src-tauri/src/agent/loop_runner.rs`, `dom_extractor.rs` | Rust-native snapshot IDs, fresh element revalidation before dispatch and independent post-action observation are already implemented; the agent-browser CLI/daemon was **not** installed into consumer Browsphere. Previous independently verified W3C native Qwen link test passed 1/1 using fresh binary SHA `01fe2c...`; multi-site generalization remains unverified. |
| BrowserGym (Apache-2.0) | **New** `integrations/browsergym-eval`, **new** `.github/workflows/lucia-upstream-browsergym.yml` | Uses actual upstream `browsergym-miniwob==0.14.3` and `browsergym-core==0.14.3`, fixed MiniWoB++ commit `7fd85d71a4b60325c6585396ec4f48377d049838`. A native Windows installer is **not** involved. |

No third-party source files or browser binaries were copied into the Browsphere application. Before any redistribution, review the precise upstream dependency and its license/notice obligations.

## New independent BrowserGym model acceptance

The runner, `integrations/browsergym-eval/benchmark.py`, explicitly imports official upstream BrowserGym for two tasks: `miniwob.click-test-2` and `miniwob.click-tab-2`, with three distinct seeds each (42, 43, 44). A local Ollama Qwen3.5 0.8B model selects an ID from the **current** accessibility snapshot. The harness executes only a fixed `click(<observed_numeric_BID>)` action; it never executes model-provided Python, CSS, shell, URL navigation, arbitrary MCP tools or downloaded scripts. MiniWoB assets run behind a loopback-only static HTTP server inside disposable GitHub Actions Windows runners.

An episode passes only when there is at least one genuine selected, observed action and the **upstream BrowserGym environment** reports terminal positive reward with no truncation. The tab-navigation case additionally requires **at least two model-selected actions and an observed A11y tree change**. Six of six episodes are required for the comparator gate. This is benchmark competence in an isolated Chrome/Playwright browser, **not** Lucia native-task verification.

The CI workflow is **manual-only** (`workflow_dispatch`) with read-only repository permission; checkout does not persist credentials. It installs exactly pinned top-level upstream packages, clones MiniWoB++ to a frozen revision, prepares a disposable Chromium runtime, starts a local Ollama server and pulls Qwen. It writes sanitized model-action counts, external reward, completion status and error types only. It retains artifacts even on failure. No user passwords, user profile, external CDP port, private browsing data or model output are logged.

## Actually executed checks in this Windows working tree

| Check | Result |
| --- | --- |
| BrowserGym new policy, schema, action-reference and independent reward regression | **6/6 passed** |
| Existing Browser Use exact-source and CI-only contract tests | **6/6 passed** |
| Existing Stagehand read-only URL/provider policy checks | **2/2 passed** |
| Existing Playwright CI loopback policy check | **1/1 passed** |
| Python syntax | Passed |
| PowerShell CI-runner AST parse | 0 errors |
| BrowserGym GitHub Actions YAML parse/structural sanity | Passed |
| Actual upstream BrowserGym task execution with genuine model | **NOT RUN**: disposable CI workflow is local-only / not published |
| Actual Stagehand and Browser Use end-to-end task success | **NOT PROVEN** |
| Genuine native Lucia complex Python + MDN multi-step research | **FAILED previously; NOT RETESTED here** |

## Remaining gates

1. Run the manually dispatched BrowserGym upstream experiment **after** an authorized workflow publication; record all six actual reward/trace outcomes and compare by task category, not as a substitute for Lucia.
2. Run a genuine read-only Stagehand `observe/extract` comparison and Browser Use comparator in isolated CI. Do not attach those runtimes to private WebView2 or bypass native action permissions.
3. Use the native Rust agent-browser-style snapshot IDs and pre-dispatch readback already present; measure extra DOM readback latency, staleness recoveries, observed navigation progress and independent final source citations.
4. Re-run Lucia's real Python/MDN cross-site research repeatedly with different local models, independently verifying actual page interactions and both technical findings. Until then **complex autonomous research remains FAILED**.
5. Installed Windows application, clean-machine installer, updater/signature, MCP and credentials audit, memory p50/p95/p99, resource headroom, and reproducible cross-site recovery remain open.

**Status:** Modular upstream evaluation is prepared and local contracts pass. The actual BrowserGym experiment, repeated native research and production acceptance have not passed. Everything remains local.
