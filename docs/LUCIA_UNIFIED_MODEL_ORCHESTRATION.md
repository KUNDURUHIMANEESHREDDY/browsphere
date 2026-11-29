# Lucia: one native orchestration loop, interchangeable model providers

Lucia's **production browser task runtime** is the Rust/Tauri 2/WebView2
`src-tauri/src/agent/loop_runner.rs` loop. It owns stages, fresh DOM
observations, retries, recovery budgets, untrusted-page boundaries, native
browser actions, user permission checks and independent evidence verification.

There is no per-model browser orchestrator in the installed application.
`ModelRouter::propose_specialist_action` switches only the **inference
transport**:

- Ollama `/api/generate` with one schema-constrained decode attempt, then
  one JSON-mode compatibility retry when necessary.
- Bedrock Converse as one action proposal.
- OpenAI-compatible endpoints (including Groq and LiteLLM) with their
  supported JSON request format and a bounded retry.

All three receive the **same compact observed-DOM action contract** and
their output goes through `validated_action_from_contract`. It verifies
the native allowed action types, observed request-local control aliases,
bounded parameters and completion eligibility before yielding an action.
Only then does the independent Rust DOM/action policy and verifier decide
whether to execute or finish. Models cannot authorize actions or change
the task success criteria.

This is *model-agnostic orchestration*, **not universal model reliability**.
A model must still be capable of obeying JSON/structured instructions,
reasoning about the observed page and responding inside resource and time
budgets. A provider returning invalid JSON, unsupported structured format or
empty output fails closed; it never bypasses security or invents evidence.
Models are not switched to cloud silently after local inference fails.

`integrations/stagehand-mcp` and `integrations/browser-use-qwen` are
isolated **upstream comparisons and optional read-only capabilities**, not
additional browser orchestrators enabled in the Tauri release. Browser Use
1.x permits model-generated Python, so its benchmark must remain on an
ephemeral credential-free runner until isolation is independently validated.

## Acceptance gates

1. Verify the shared Rust action schema/alias test and full Cargo tests on
   Windows. Run independent local and OpenAI-compatible mock E2E trials.
2. Build the signed/reproducible Windows installer and test native WebView2
   execution and evidence readback on a clean runner.
3. Execute genuine task trials with each *configured* model/provider on
   unfamiliar websites, at least three repeats per task, and record task
   completion and independent source matching; never infer task success from
   a passing build or one navigation.
4. Measure timeouts, prompt processing, RAM and process-tree resources. A
   model failing one of these checks is **not** certified as supported
   regardless of the common orchestration API.

No measured real-model success rate is claimed from this refactor alone.

> Historical snapshot notes below were preserved from b00551b. They describe the earlier working tree, not verified behavior of current main. See the consolidation report for current acceptance status.

## LEGO blocks: capability-first interfaces (2026-11-27 working tree)

The sole **task orchestrator** remains `agent/loop_runner.rs`. Browser/MCP
actions continue through the existing native executor and permission policy;
model output does not directly execute privileged operations. The verifier
continues to require original captured page evidence.

### P0: one provider-independent action contract

`ModelRouter::propose_specialist_action` presents the same observed native
control aliases and action schema to Ollama, Bedrock and OpenAI-compatible
adapters, then validates the returned proposal through the same
`validated_action_from_contract` binder before native execution. Model
transport differences (API request formats) do not create new orchestrators.

### P0: provider-advertised capability registry

`router/capability_registry.rs` inspects **installed** Ollama models using
the upstream read-only `/api/show` endpoint. This is a cached, bounded,
loopback-only discovery with no downloads, remote redirects or model
name heuristics. Missing metadata is **unknown**, not a fabricated capability.
The registry distinguishes advertised completion, vision, tools and thinking
from **unverified** structured JSON adherence and **unverified** real task
completion. The local action preflight and screenshot specialist reject
explicitly incompatible advertised modalities. The AI settings page has a
read-only Inspect selected model control.

A provider returning a model ID from `/models` establishes only discoverable
identity, not capability or task reliability. Cloud capabilities remain unknown
unless separately verified; never infer them from model names.

### P1: role-based, bounded escalation

A read-only verifier may *propose* a configured local planner/writer alternate
without a hard-coded vendor/model name. The installed model must advertise text
completion, the origin must remain on the configured local route, and the same
memory admission policy and independent source verifier apply. The saved
primary model is not changed. No unapproved cloud fallback occurs.

The pre-existing adaptive reasoning heuristic still contains legacy
name-specific compatibility cases; general capability-based routing and
predictable model switching across arbitrary roles are **not yet complete**.

### Acceptance gates still open

Source compilation and unit/contract tests are **not** proof of completion.
A real pass requires repeated genuine selected-model tasks on unfamiliar public
websites, action traces, independently grounded findings, correct recovery,
memory/performance measurements, and an installed Windows build. The model
marketplace, full life-cycle memory manager, unrestricted cloud capability
discovery, signed packaging and clean-machine verification remain pending.

## P0: Model-independent semantic action grounding (2026-11-27)

The previous alias/schema validation alone accepted an invalid *semantic* action:
Gemma 3 1B returned valid JSON choosing the observed **Search** button
\`c1\`, even though the user specifically asked to open the observed
**Strawberry** result link \`c2\`.

The experimental patch in \`src-tauri/src/router/action_grounding.rs\`
adds a **conservative, provider-independent rejection gate**:

- Extract an explicit target title from the host-provided original user goal
  and the current specialist stage, not from model-generated page instructions.
- Require that exactly one non-sensitive, non-submit observed link has a title
  that matches the stage's requested wording **and the original user goal**.
  Match only aliases included in the current native Rust action schema.
- If a model proposes a click on a different observed alias, reject it before
  native execution. Do **not** auto-execute the matched link, infer permission,
  bypass browser policy, or count task completion.
- If the observed page is ambiguous, the target is generic, stage instructions
  invent a new title, a modal is present or the user didn't ask to open a
  result, the additional gate abstains; the regular native policy still applies.
- Supply the same brief evidence-grounded alias cue to every provider's action
  prompt; local Ollama uses a bounded retry with a precise rejection reason.
  Cloud/Bedrock responses pass the same new semantic rejection after the
  unchanged parser, schema and alias resolver.
- The optional Tev1 decision adapter remains non-authoritative. A generic model
  can use the same grounding cue without having Tev1 installed.
- For local action inference, disable proxy forwarding and redirects, so
  untrusted DOM snippets cannot be sent through the operating system proxy.

This is a **partial high-confidence semantic gate**, not a general proof that
arbitrary language models infer correct actions or understand unfamiliar sites.

### Actual local model matrix — generated by real Ollama inference

\`scripts/release/test-universal-action-model-matrix.ps1\` works with any
installed local text model and isolated model directory. It retrieves
provider-advertised capabilities through \`/api/show\` and uses
\`think=false\` only for models advertising thinking support. It does not
hardcode model-specific action orchestration.

| Model | Repeated fixtures | Passed | Failed |
| --- | ---: | ---: | ---: |
| Gemma 3 1B | 8 | 8 | 0 |
| Qwen3.5 0.8B | 8 | 8 | 0 |
| LFM3 1.7B | 4 | 4 | 0 |

Fixtures use reversed observed alias ordering and two named result-link goals.
Every result was obtained from real Ollama model inference, not mocks.
Report files are in \`dist/Compact-Candidate/decision-matrix-*.json\`.

The *initial* Qwen3.5 run produced empty actions and **failed 0/8**.
Its \`/api/show\` metadata advertised thinking support; after the
model-independent capability flag was honored, it passed **8/8**.
Unguided Gemma still chose the wrong link in its baseline fixture. With the
shared goal-grounding hint it chose correctly without Tev1, and its additional
Tev-assisted fixture also passed. The basic three-model smoke test passed.

JavaScript provider/model contract tests: **4/4 passed**.
Rust code formatting and syntax parsing: **passed**.
Rust model-independent grounding unit tests have been added but
**not executed** because the Windows machine does not have the Microsoft
MSVC \`link.exe\` toolchain / SDK libraries needed to build the Rust crate.
**Full Rust compilation: unverified.**

Neither these synthetic inference fixtures nor Rust syntax parsing proves
installed WebView2 behavior, autonomous unfamiliar-site task completion,
security readiness, correct handling of purchases/logins, installer
reproducibility or production readiness.

The pre-existing public GitHub setup and embedded-model release are unchanged.
The compact Tev1 weights are still blocked from redistribution because
their fine-tuned weights' public release license is unresolved.

### Latest Rust validation addendum

- \`cargo check --locked --offline --manifest-path src-tauri/Cargo.toml -p browsphere-core\` — **PASS** (Rust type-check succeeded, nonfatal pre-existing warnings).
- \`cargo check --locked --offline --manifest-path src-tauri/Cargo.toml -p browsphere-core --tests\` — **PASS** (all Rust test targets, including the new semantic-gate tests, type-check).
- The semantic-gate **unit test executable has not been linked or run**; link.exe / Windows C++ SDK tooling must be available for \`cargo test\`.
- Node provider/model contract suite — **4/4 PASS**.
- Real Ollama synthetic matrix — **20/20 PASS** across three local general text models: Gemma 8/8, Qwen3.5 8/8, LFM3 4/4.
- Initial Qwen 0/8 run is retained as a diagnostic of missing capability negotiation in the matrix; the final matrix checks \`/api/show\` and sets \`think=false\` for any model that advertises thinking.
- The model-independent grounding module requires both **original user goal** and current stage to support the unique observed target. Untrusted page content and LLM-generated specialist instructions cannot independently introduce a newly authorized target.

**Still missing:** executable unit tests, rebuilt Windows installer, genuine full-app WebView2 action readback, independent unfamiliar-site task outcomes, multi-model RAM/p50/p95 performance benchmarks and distribution/security acceptance. Do not classify this as production-ready.

## P1: Provider output-format interchangeability (2026-11-28, local working tree)

A new `router/action_response_format.rs` adapter accepts only *explicit, single*
model-selected actions in strict JSON, bare or `action`-wrapped JSON, fenced JSON,
closed reasoning-block prefixes, single-element `actions`/`result` envelopes,
OpenAI-compatible chat content/tool-call envelopes, Ollama response envelopes,
and Bedrock Converse text/tool-use envelopes. Bounded `kind`/`action_type`
discriminators normalize to the same native `action.type`; missing or conflicting
action types are **not inferred**. Multiple actions, conflicting envelopes,
unknown tool names, malformed/truncated JSON and oversized outputs fail closed.

All accepted formats still pass through `parse_model_json`, the native
`validated_observed_action` alias/schema binder, semantic action grounding,
WebView2 permission policy, and independent post-action evidence checks.
No generated tool call is executed directly. No cloud fallback is introduced.

Upstream evaluated: Ollama structured-output API and OpenAI chat tool-call
specifications, plus Rust LLM JSON repair libraries. Deliberately did **not**
add tolerant JSON repair or transplant a foreign orchestrator: auto-repair of
partial browser commands could change action meaning and the Windows offline
build is already dependency-constrained. The minimal envelope decoder uses the
repository's existing `serde_json` dependency.

Verification in this working tree: standalone native Rust parser tests **2/2
PASS** (linked and executed on Windows); the existing Node model-route and
unified-provider contract tests **5/5 PASS**; stand-alone Rust metadata type
check **PASS**. The new model-router integration regression test is present but
has **not run** under the full Tauri crate; Cargo type-check was blocked by
other jobs holding the shared build lock. Real inference across every installed
model, repeated unfamiliar-site WebView2 task completions, clean Windows
installer, security and performance gates **remain open**. No success rate is
claimed for the native task loop from these format-fixture results.

## Mandatory P1 promotion rule (user acceptance requirement; 28 November 2026)

**P1 model interchangeability = NOT DONE. Do not start P2 or mark P1 DONE solely because model-output formats parse, Cargo compiles, or short tasks pass.**

Promotion to the next task requires all supported, actually usable action models to pass the same contract **inside the native Windows/Tauri 2/WebView2 application** using their real inference outputs. Exercise JSON objects, bare actions, reasoning-prefixed JSON, OpenAI-compatible tool calls, and Bedrock content/tool envelopes where the provider actually supplies that format. Incompatible formats must fail closed; no mock or synthetic model response counts as real inference.

On one pinned freshly built executable hash and disposable browser profiles, every included model must complete at least three independent attempts for each required scenario; use at least five distinct public websites (including unseen sites). Required complex families: (1) multi-source discovery, comparison, and exact-source citations; (2) search, result selection and extraction; (3) real public-page filtering or multi-control navigation; (4) a genuinely failed/stale action recovered through a *different* grounded strategy. Every success requires more than one real model-selected action, fresh post-action WebView2 observations, and an independent task oracle. Count **every** attempt including failed, blocked, denied, timed-out, cancelled, and missing-evidence cases. A 100% result on a short link-followup subset cannot substitute for these tasks.

The standalone `run-lucia-installed-model-matrix.ps1` is only a **component benchmark**. It must not claim P1 completion and now fails closed if no eligible models are found. Avoid all-model live runs while the local free-memory/competing build guard would prevent stable inference; do not disable safety guards or kill unrelated work. Rebuild, rehash and rerun the actual installed models only with sufficient headroom. The latest previously admitted two-source research run failed and the current Windows desktop was under 1 GiB free RAM, so **there is no valid full-model complex-task pass** on the current tree.

Passing this bounded P1 benchmark would not certify production readiness: fresh installer, clean-machine Windows E2E, security permissions/credentials review, and startup/RAM/performance gates remain separately required.

## P1 complex real-site recheck, 28 Nov 2026 (no promotion)

Latest admitted native task: `logs/lucia-source-fact-v15-live-acceptance-20261128/run-20261128T133609675886Z/results.json` (`compose-two-sources`, Qwen3.5 0.8B action model, LFM3 planner, isolated real WebView2 against Python documentation and required MDN page). **FAIL**: 170.23 seconds, timeout, no independent Python/MDN citations, zero independently verified acquired sources. The trace contained model-chosen typing, native Enter and page observations, but repeatedly returned to the Python homepage via ranked recovery and did not complete its very first reference-search stage. The latest report recorded 5 model actions and native observed changes; those are not successful research evidence. This candidate did not pass P1.

Diagnostic change: `tests/e2e/lucia-cross-site-live.cjs` now **subscribes to** `agent:search_postcondition` and persists only `{status,submittedOnce}` as `searchPostconditions`. This is metadata-only (no query text, page content, URL, typed values or credentials) and does not alter execution or independent task acceptance. It distinguishes missing observed search results from a later source-fact extraction failure on the **next** genuine candidate run. Syntax check and 11 existing Node contract/oracle tests passed; `git diff --check` passed. No post-change genuine task completion was asserted. Current Windows headroom oscillated under the measured 2560 MiB prelaunch threshold while Cargo jobs were active; no resource floor was bypassed or unrelated processes killed.

Continue **within P1 only**. First close the Python site-search receipt and repeated-homepage recovery loop, then reach and verify the MDN reference, and finally run the same complex task families over at least five public sites, at least three repeats per model, with two or more real action models. Only fully independently verified, post-action readback completions can promote P1. Source check/build success alone cannot.
