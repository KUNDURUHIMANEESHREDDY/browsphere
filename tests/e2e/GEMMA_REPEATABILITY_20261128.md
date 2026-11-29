# Lucia real-model repeatability — 2026-11-28 UTC

## Scope and environment

- Local Windows checkout: `C:\Users\himan\Downloads\Browsphere`
- Branch: `feat/lucia-goal-progress-20261126` (dirty working tree preserved; no commit, push, or PR)
- Native executable: `target\debug\browsphere-core.exe`
- Native executable SHA-256: `75bc15cecaf298f9a290de028741eeaf16348bb30e8dbd511a0792a29a4afe7b`
- Genuine local action and supervisor model: `gemma3:1b`, running in isolated private Ollama CPU runtime.
- Browser: native Windows Browsphere WebView2. Each trial launched a separate process, fresh WebView2 profile, ephemeral loopback CDP port, and clean task run.
- Harness: `tests/e2e/run-gemma-three-site-real-acceptance.ps1` -> `run-lucia-unfamiliar-reliability.ps1` -> `lucia-orchestrator-unfamiliar-live.cjs`
- Required pass: native run admitted; model-selected progress action; observed destination change; exact expected source path; one independently checked supporting finding; terminal `completed`; no harness/transport error; exit code 0.

## Exact commands

```powershell
cd C:\Users\himan\Downloads\Browsphere
.\tests\e2e\run-gemma-three-site-real-acceptance.ps1 -Repetitions 3 -ExecutablePath 'C:\Users\himan\Downloads\Browsphere\target\debug\browsphere-core.exe' -Scenarios a11ylink,w3clink
.\tests\e2e\run-gemma-three-site-real-acceptance.ps1 -Repetitions 3 -ExecutablePath 'C:\Users\himan\Downloads\Browsphere\target\debug\browsphere-core.exe' -Scenarios mdnlink
```

## Live results

| Scenario | Model-selected verified completions | Trial seconds | Model progress actions | Observed requested-link clicks | Independently verified findings | Denied actions | Native link recoveries |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A11Y Project homepage -> Checklist | 3/3 | 40.7, 39.3, 40.6 | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 | 0, 0, 4 | 0, 0, 0 |
| W3C Tutorials -> Images | 3/3 | 48.2, 47.2, 47.1 | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 | 0, 0, 0 | 0, 0, 0 |
| MDN ARIA -> Roles reference | 3/3 | 40.5, 39.3, 40.4 | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 | 0, 0, 0 | 0, 0, 0 |

**Observed result: 9/9 fresh, verified, genuine-model completions across three public sites (100% in this small sample).** All nine runs have `source_path_verified=true`, `verified_task=true`, `status=completed`, exactly one model-selected progress action, and no failed browser actions. A11Y run 3 contained four denied actions before successful progress. W3C traces showed bounded evidence-selection retry warnings; all final reports passed.

Saved machine-readable reports:
- `logs/lucia-gemma-a11ylink-repeat-20261127.json`
- `logs/lucia-gemma-w3clink-repeat-20261127.json`
- `logs/lucia-gemma-mdnlink-repeat-20261127.json`

Each report includes per-run log paths, run IDs (in raw harness logs), native executable path and hash, independent verification fields and timing.

## Important limits and open gates

- A sample of nine successes on three **short link-following + single-finding tasks** does not demonstrate robust general-purpose web autonomy, complex research, form handling, or behavior on unfamiliar layouts.
- This result applies to `gemma3:1b` only. Repeatability for other selectable models (Qwen, LFM, etc.) is a separate acceptance gate.
- Correct results were obtained with the same code and executable; the tree contains other uncommitted source changes. This is not an installer-tested release candidate.
- Windows installer creation, installed-app testing on a clean machine, security review, resource/performance benchmarks, and repeated complex-task success are still not proven.
- Future reliability metrics should include both task success rate and denied-action/recovery counts, with all genuine model failures included in the denominator. Use independent user-goal verification, not valid JSON or mere navigation, as the pass criterion.
