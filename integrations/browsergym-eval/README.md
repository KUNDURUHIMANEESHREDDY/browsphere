# BrowserGym independent comparator (manual CI only)

This integrates the **real** upstream [`browsergym-miniwob`](https://github.com/ServiceNow/BrowserGym) environment and model-selected actions with external task reward. It is **not** an integration with Lucia's Windows WebView2 runtime, a production browser component, or evidence of native Lucia success.

The runner uses a disposable browser on a credential-free GitHub Actions worker, plus local Qwen via Ollama. It reads a fresh accessibility tree on every step and offers the model only numbered observed IDs. The model returns an ID; the harness executes only `click("<observed BID>")`. It cannot execute arbitrary model-produced Python, OS commands, download requests, or raw selectors. The upstream Python runtime remains outside the installer.

Run unit tests locally without installing BrowserGym:

```powershell
python -m unittest discover -s integrations/browsergym-eval -p test_benchmark.py -v
```

Trigger `.github/workflows/lucia-upstream-browsergym.yml` manually to install pinned `browsergym-core==0.14.3` / `browsergym-miniwob==0.14.3`, check out MiniWoB++ at commit `7fd85d71a4b60325c6585396ec4f48377d049838`, and execute two genuine Qwen-model synthetic tasks at seeds 42/43/44. The independent **BrowserGym reward, terminal state, and observed model action** are all necessary for a pass (6/6 total). Missing dependencies, model failures, crashes, and incomplete episodes are failures, not zero-cost successes.

The results are stored in a JSON artifact containing task IDs, seed, actions count, aggregate outcome and sanitized error types. Neither webpage text nor raw model responses are persisted. Do not treat a BrowserGym pass as proof of Lucia production readiness: the native Python/MDN cross-site research gate, installer, security, multi-model repeatability and RAM/performance gates remain separate.

Other upstream work already in this repository: `integrations/stagehand-mcp` is an experimental read-only, separate-browser bridge; `integrations/browser-use-qwen` runs an upstream Browser Use agent in disposable CI; `tests/interop` uses Playwright; `src-tauri/src/agent/loop_runner.rs` already uses stable native action references and last-moment DOM re-observation, applying the agent-browser snapshot/ref discipline without shipping agent-browser's external browser daemon.
