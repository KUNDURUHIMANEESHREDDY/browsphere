# P0 — action and evidence grounding reconciliation

## Integrated from the preserved local snapshot

- Action progress now depends on the dispatched control, its observed state transition, or a relevant result. Node identity is checked across same-document snapshots; ambiguous replacements fail closed. Explicit cited-source restrictions are retained.
- Select and checkbox actions require the requested option or checked state. Scrolling requires actual viewport movement in the requested direction. Text fields use nonsensitive occupancy only, not raw private input values or a claim of exact typed-value verification.
- Evidence retrieval and verification share normalized identifier and singular/plural anchors. Recognizable navigation chrome is not accepted as factual evidence. Single-recommendation tasks require one actionable, directly supporting source-bound passage. Existing URL, exact quote, numeric, polarity, comparison and source coverage checks are retained.
- Six focused native regression tests were added, including ambiguous control replacements, unrelated repaints, target readback, navigation chrome and off-topic or multiple recommendation selections.

## Verification

- Windows cargo check --tests --locked --offline --jobs 1: passed (10 warnings).
- Native action_intelligence tests: 15 passed, 0 failed.
- Native evidence_verifier tests: 61 passed, 0 failed.
- Relevant JavaScript contract tests: 17 passed, 0 failed.
- git diff --check: passed.

These are type-checks and regression tests, not real-model public-site task completions. Exact text-entry value verification, deeper DOM effect attribution, named-link source handoff and Bing-result recovery involving the remaining policy/loop changes require further reconciliation. New Windows application/installer, repeated real-site acceptance, resource/performance and security release gates remain unverified. No production-readiness claim.

P0 remains open.
