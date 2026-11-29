# Lucia source-bound research gate — 2026-11-28

Local checkout: `C:\Users\himan\Downloads\Browsphere`, branch `feat/lucia-goal-progress-20261126`. Existing dirty tree preserved. No GitHub changes, PRs, or commits were made.

## Why this was changed

Previously, `reference_source_receipt` in `src-tauri/src/agent/orchestrator.rs` required a correct HTTPS identity, substantive length/diversity, original-goal topic terms, and a source-page milestone. However, topic terms in a sidebar/menu and unrelated factual prose elsewhere could jointly satisfy these conditions.

## Implementation

`reference_factual_passage(goal, stage, source)` now requires an exact contiguous original page passage selected through Lucia's existing `evidence_verifier::candidate_passages`. Its text must contain the original-goal reference topic in the same passage as a technical assertion. Navigation-only/listing phrases do not qualify. `reference_source_receipt` now additionally requires this evidence to exist, so model-selected source stages cannot advance from a merely topical navigation page.

This only gates **acquisition**. A passage is NOT a verified answer or semantic guarantee; original URL/source coverage, independently checked quotations, fact relevance, comparison, native permissions and final verification are still required.

## Upstream decision

Reviewed Playwright MCP's fresh snapshot / observed-reference approach, Stagehand observe/act/extract and Browser Use. Used the observed-contiguous-passage design principle with the current native Rust extractor. No upstream code was copied or vendored and the WebView2 runtime was not replaced.

- https://github.com/microsoft/playwright-mcp
- https://github.com/browserbase/stagehand
- https://github.com/browser-use/browser-use

## Validation

- New adversarial case with topic in navigation and an unrelated technical fact: rejected after a first stricter test exposed a false positive and the rule was corrected.
- Python list comprehensions and MDN Array.map source-bound technical samples: accepted as acquisition evidence.
- Source/regression group: 7/7 passed.
- Full Rust test binary (refreshed): 655 passed, 0 failed, 12 ignored, log `logs/lucia-source-fact-full-regression-v2-20261128.log`.
- An earlier full test run had an unrelated intermittent provider-action test failure, which passed independently and on the full rerun.
- Native build succeeded: `target/debug/browsphere-lucia-research-fact-v15.exe` SHA256 `127076D9ABDE4517C250F809C6EBAC3A4261FF39B3B2E989E1FC96F28EEFB966` (27 nonfatal warnings).
- Compilation log: `logs/lucia-source-fact-native-build-v15-20261128.log`.

## Real-site acceptance

Test: Python + MDN two-source research using Qwen3.5:0.8b and LFM3:1.7b, native disposable WebView2 profile. Output `logs/lucia-source-fact-v15-live-acceptance-20261128/`.

**v15 live outcome: FAILED**, 170.23 seconds, terminal timeout. Five genuine Qwen selected browser actions and native observation changes, but zero acquired official Python/MDN source pages, no independently verified technical facts and no final report. The trace repeatedly typed into the public docs search field, pressed Enter, and then used the ranked-recovery route to return to `docs.python.org/`. Model-action JSON and an acknowledged key dispatch were not proof that search results had appeared.

A follow-up source-only change in `src-tauri/src/agent/action_executor.rs` and `loop_runner.rs` routes separately authorized, freshly observed, read-only public search Enter to real WebView2 CDP `Input.dispatchKeyEvent` instead of a DOM-synthetic KeyboardEvent. The native pre-dispatch script independently checks the same-origin URL, non-sensitive single-filled search input, visibility, focus, hit target, no additional form fields and no cross-origin or consequential form. The existing independent search-result receipt remains compulsory. This change does not create a search query, read it into Rust, or authorize extra actions.

**v16 results:** `cargo test --locked -p browsphere-core native_public_search_enter_requires_safe_filled_native_input_without_synthetic_dispatch` passed 1/1; refreshed full Rust test binary passed **656 / 0 failed / 12 ignored** (log `logs/lucia-native-public-search-full-rust-v16.log`). Isolated native Windows `target/debug/browsphere-lucia-research-fact-v16.exe` compiled successfully with nonfatal warnings; SHA-256 `9A84818910F0311BE7482EF9C7C630079926842E7CC36F5367C5DCE5E7E9C8C5`. The genuine repeat of `compose-two-sources` was **RESOURCE_BLOCKED** before WebView2 launch at 2436 MiB vs 2560 MiB RAM required; zero model actions. See `logs/lucia-source-fact-v16-live-acceptance-20261128/`. Native public-search behavior on a real site and repeatable complex research remain **NOT VERIFIED**.

## Remaining gates

Genuine model-selected multi-source completion and exact factual comparison on real sites; 3-repeat tests with several public sites and models; wrong-click recovery, installed-app security, memory, performance and clean-machine installer. No production-ready claim.
