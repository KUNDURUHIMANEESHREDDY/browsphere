# Browsphere Windows release candidate — 2026-11-28
Status: production-mode packaging passed; production certification NOT DONE.

## Build and scope
Local checkout at HEAD 18f4a83bf438856dc2844a27268a1e7d564e7e90 with existing staged/unstaged/untracked source changes preserved. No commit, push, PR, installation over existing user installation, or distribution. Standard x64 NSIS installer, not bundled offline models. Tev1 redistribution licensing remains unresolved in the offline packaging safeguards. Build command from src-tauri: `cargo tauri build --bundles nsis --ci -- --locked` with CARGO_BUILD_JOBS=1. UI stylesheet compiled using existing locked project dependencies. Release compiler completed in 9m07s with 24 warnings; NSIS packaging finished successfully. The candidate manifest includes a 115-file build-input hash list (not a complete reproducible build proof); all listed files matched after packaging.

## Candidate artifacts
`dist/Release-Candidate-20261128/Browsphere_0.1.0_x64-setup.exe`: 6,806,260 bytes, SHA256 B266E45B907BF6A748C303480F602AFA90E4ED6895DDA26765C905D933D91176, Authenticode NotSigned.
`target/release/browsphere-core.exe`: 28,580,864 bytes, SHA256 6CEDCF8A6E5AC416B84BD769972E18DD8E2149F5B2E9CBB8AF1CCE33C629334B.
`dist/Release-Candidate-20261128/candidate.json` records artifact identities and non-certified status. Copy hash matched. Logs: `production-ui-css-20261128.log`, `production-frontend-tests-20261128.log`, `production-rust-tests-20261128.log`, `production-nsis-build-20261128.log`.

## Tests and implementation
UI tests 53 passed, 0 failed; 10 JS syntax checks passed. Rust suite 663 passed, 0 failed, 12 ignored. Exact subject anchor ranking strengthened in semantic_core.rs and tested. No change to popup blocking or cross-origin permission policy. Second-source result dispatch remains unresolved; prior native trial timed out after advancing from the Python stages to MDN. No new upstream source imported in this iteration.
New `tests/e2e/run-standard-installer-acceptance.ps1` binds setup/executable checksums, requires a clean host and verifies installation, compatibility and uninstall. Syntax parsed without errors; preflight refusal on this already-installed host verified. Actual clean VM install/uninstall/upgrade not run. No signing certificate/toolchain verified. Security audit, repeatable complex Lucia acceptance, startup/memory/latency performance gates, and clean-machine install/update remain open.

## Fresh release live trial
Pinned candidate SHA as above. Qwen3.5 0.8B action model, LFM3 1.7B planner/supervisor; isolated native profile. Report `logs/production-lucia-live-20261128/run-20261128T152900050422Z/results.json`. Post-browser free memory 3266 MiB. Must record terminal oracle separately; a started run does not count as pass.

### Terminal result
The fresh optimized release trial FAILED: 168.14 seconds, timeout; final independent source and comparison checks false. Read-only isolated telemetry confirmed correct Python reference navigation and internal Browser/Data stage completion, then Bing discovery for MDN. The actual public results DOM contained an observed `Array.prototype.map () - JavaScript | MDN - MDN Web Docs` anchor whose destination was a Bing `/ck/a` link, with `target=_blank` and encoded destination parameter. The next click was unverified; existing native popup-deny policy was preserved. This is concrete evidence of the external result/tab routing boundary, not proof that a particular redirect decoder is safe. No manual website actions injected. Full task result remains NOT_DONE. Standalone release WebView2 compatibility test not admitted: 2391 MiB free versus 2560 MiB conservative prelaunch threshold. The complex runner's WEB_COMPAT_EXIT=0 does not certify independent compatibility because the compose case skips the separate compatibility suite. No release publication or installation performed.
