# Browsphere fresh Windows executable — 28 November 2026

## Scope
Rebuilt the **local** Rust/Tauri 2/WebView2 desktop browser from the existing dirty source tree, without resetting changes, changing branches, committing, pushing, merging or creating a PR. No upstream code was copied: the existing source built successfully.

## Build
- Command: `cargo build --locked --offline --manifest-path src-tauri/Cargo.toml --bin browsphere-core --jobs 1`
- Windows local path: `C:\Users\himan\Downloads\Browsphere\target\debug\browsphere-core.exe`
- Result: **PASS**, exit code 0; dev profile; 24 compiler warnings, 0 compiler errors.
- Executable size: **37,373,440 bytes**
- Executable LastWriteTimeUtc: **2026-11-28 13:44:22 UTC**
- SHA-256: **72B3A894C63732FF6B64FF1330D013BC32C9EA190FC7A206D1CE4B737E5C3677**
- Latest Rust file before verification: `src-tauri/src/agent/action_executor.rs`, **2026-11-28 13:42:05 UTC**. The executable was newer than the then-current Rust files.
- Build log: `logs/lucia-rebuild-executable-20261128.log`
- Build result: `logs/lucia-rebuild-executable-status-20261128.txt` — `BUILD_EXIT=0`

## Lightweight follow-up
- `node --test tests/lucia-unified-model-contract.test.cjs tests/lucia-model-capability-ui.test.cjs`: **3 passed, 0 failed**.
- `git diff --check`: **passed** (Git reported line-ending conversion warnings separately).
- Existing source tree had extensive user changes; all were preserved.

## What is **not** established
- The development binary is **not** the signed release/NSIS installer and was not clean-machine installed.
- Build success does **not** establish real Lucia task completion, automated wrong-action recovery or multi-model reliability.
- No fresh real-model WebView2 trial was started: machine was running other Cargo work and had ~1-2 GiB free during parts of the build, below Lucia test harness launch threshold (2.5/3 GiB).
- Fresh executable should be tested only after sufficient memory headroom, using existing real-site, independently verified acceptance scripts, and the source freshness gate should be checked again if other work changes Rust files.

## Next gate
Start with one real WebView2 W3C link-navigation trial, then 3 repetitions each on W3C, MDN and web.dev with independent evidence verification and clear failure counts. Keep native source, policy, model routing, and install/security/performance outcomes separate.
