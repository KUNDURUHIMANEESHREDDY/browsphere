# Lucia named-link reliability gate — 2026-11-28 UTC

## Scope / provenance

- Local Windows Rust/Tauri 2/WebView2 checkout: `C:\Users\himan\Downloads\Browsphere`
- Branch: `feat/lucia-goal-progress-20261126`; original Git commit: `18f4a83`; working tree was already dirty and is preserved.
- No commits, pushes, branches, merges or PRs were created for this gate.
- Every live run used a fresh Windows WebView2 app/profile and an isolated loopback CDP port. Genuine Ollama action models selected the observed on-page click; a separate post-action observation and read-only evidence verifier checked the exact destination and excerpt.
- Resource blocks, runner/preflight errors, unit tests and native app launches are never counted as verified task completions.

## Observed failure before the correction

- W3C Images Qwen 0.8B, three genuine runs: **2/3 passed** (`logs/gate-w3c-qwen-3x-20261127.json`). The failed run reached independently verified W3C evidence but a model-attributed `objective_relevant_link` native substitution produced a denied URL navigation; LFM3 supervisor selected the successful observed click. It **did not** demonstrate a Qwen model-progress action.
- A11Y Checklist Qwen, three attempts: **0/1 executed passed; 2 resource blocked** (`logs/gate-a11y-qwen-3x-20261127.json`). The executed run issued four denied `prerequisite:ranked_recovery` URL navigations, then completed only via LFM3 supervisor-selected click.
- This was a shared native action-substitution/recovery conflict with the explicit user-named observed-link goal, not proof the model's raw proposal was an invalid navigation. Do not attribute the substituted action to a model without raw-proposal evidence.

## Local fix

In `src-tauri/src/agent/loop_runner.rs`, `pending_named_link_action_allowed` requires an exact, safe, fresh observed same-origin requested-link click while that follow-up is pending. It gates the native prerequisite/recovery candidate path and both `better_observed_link` substitution paths. Existing native DOM, objective and policy verification still apply. It never invents an action, bypasses approval, follows page instructions or counts a verified completion.

The named-link regression checks a genuine observed click, rejects same-origin direct-URL shortcuts and homepage reloads, and abstains when the requested link is no longer pending.

## Focused and complete Rust verification

- Focused `requested_link_followup_regression`: **2 passed, 0 failed** (`logs/gate-pending-named-link-rust-tests.log`).
- Current-source full Rust suite: **585 passed, 0 failed, 12 ignored** (`logs/gate-current-rust-full-tests.log`).
- Fresh Windows debug rebuild passed (`logs/gate-current-debug-build.log`).
- `Cargo.lock` gained `windows-core` from the already-modified crate manifest when the offline test/build refreshed the lockfile. It was not modified to bypass any test or policy.

## Real-site retests after the fix

| Site / requested action | Primary model | Strict independently verified | Model progress actions | Denied actions | Report |
| --- | --- | --- | --- | --- | --- |
| W3C Tutorials -> Images | Qwen3.5 0.8B | **3/3 passed** | 1 each | 0 each | `logs/gate-w3c-qwen-postfix-3x-20261127.json` |
| A11Y homepage -> Checklist | Qwen3.5 0.8B | **3/3 passed** | 1 each | 0 each | `logs/gate-a11y-qwen-current-3x-20261128.json` |
| web.dev Learn -> Images | LFM3 1.7B | **3/3 passed** | 1 each | 0 each | `logs/gate-webdev-lfm-3x-20261127.json` |
| MDN ARIA -> Roles | LFM3 1.7B | **3/3 passed** | 1 each | 0 each | `logs/mdn-lfm-three-repeat-20261127.json` |

All completed reported trials require `verified_task=true`, `source_path_verified=true`, a model-selected progress action, observed requested click and correct source excerpt. Per-site trial durations were approximately 40–55 seconds. Different report executable SHA-256 values document distinct successive local builds; these are **not** a single-build 12/12 general benchmark claim. A separate earlier Gemma 1B run reported 9/9 on three short link-followup tasks (`tests/e2e/GEMMA_REPEATABILITY_20261128.md`).

## Remaining release blockers

- General Lucia reliability still **NOT DONE**: need at least five websites, >1 true model-selected action in each complex task, natural-language two-source research/synthesis, dynamic search/form/filtering, negative/recovery cases, repeated trials across at least two models, full denominator and independent evidence.
- The completed installed-app smoke is same-host packaging evidence only. Clean-machine installation, independent security/privacy/permissions, repeatable resource/p50/p95/p99 measurements, updater/signing and real installed complex Lucia tasks remain separate gates.
- Fresh optimized Windows Rust/Tauri build and NSIS offline distribution: **PASS** (`logs/gate-current-offline-installer-build.log`). Distribution: `dist/Browsphere-Offline/Browsphere-Offline-setup.exe` plus bundled-ai sidecar (65 payload files). Final setup SHA-256: `4086238e8efa221e2ff44feaedd3ff543f0aca19617d5ee3465687d621c6cfcb`; release executable SHA-256: `21bde179c8cc26c73c67f5db355c4b1450e7778c8b7ae3f31a07fc4ca07d6adc`.
- **Checksum manifest packaging fix: PASS** (`logs/gate-offline-checksum-regeneration.log`). Existing `dist/Browsphere-Offline/SHA256SUMS.txt` was stale after an NSIS build. `build-offline-installer.ps1` now regenerates the manifest atomically and validates all 66 current distributed files before reporting success. The final setup hash above is the manifest's first entry, different from the previous NSIS build hash.
- **Final same-host isolated installed-app test: PASS** (`logs/gate-final-installed-checksummed-acceptance.log`, exit code 0). Checked all three bundled model blob manifests, verified 65 installed files, launched the installed app with separate profile and private runtime, discovered all three models, completed genuine installed Qwen inference (`READY`), and silently uninstalled app/payload. One process-tree cleanup warning for an already-exited child occurred; uninstall still reported success. The earlier pre-manifest-fix smoke result is retained in `logs/gate-current-installed-offline-acceptance.log`.
- **Not clean-machine certified.** Existing Windows development PC has Ollama and other apps; fresh disposable Windows VM, code signing, updater, upgrade/downgrade, security/permission audit, complex Lucia tasks and resource performance remain open.
