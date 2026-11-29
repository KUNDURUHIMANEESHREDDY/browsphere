# Lucia compact-model candidate (not an approved release)

## Candidate role mapping

- `gemma3:1b`: general agent chat, planning, writing, supervision and recovery.
- `tev1:0.8b`: non-binding browser action candidate advisor via Ollama's `POST /v1/systemone` choice API; never raw actions, DOM selectors, approvals or completion authority.
- `smolvlm2:500m`: screenshot perception; Ollama alias created from `hf.co/ggml-org/SmolVLM2-500M-Video-Instruct-GGUF:Q8_0`.

This replaces the **role assignment** when all three compact manifests are present in a bundled local Ollama instance. The existing legacy offline profile is retained automatically for the already-published installer, preserving the installed users' behavior. The universal native action schema, alias resolution, safety policy, task progress verification and cloud options remain unchanged.

Tev1 is designed for short **classification** calls using `/v1/systemone`, not generic chat. The adapter only considers choices derived from the trusted action schema and cannot issue browser actions. If it fails or times out, Gemma continues under the existing action contract.

## Licensing and release gate

**Do not redistribute the Tev1 model weights at this time.** The official Together AI Tev1 0.8B model card says: "The release license for these fine-tuned weights is being finalized." The MIT licensing mentioned by Ollama applies to training scripts/dataset builders and is not blanket permission to ship the model weights.

Sources:
- https://huggingface.co/togethercomputer/Tev1-0.8B-experimental
- https://ollama.com/library/tev1
- https://huggingface.co/ggml-org/SmolVLM2-500M-Video-Instruct-GGUF
- https://ai.google.dev/gemma/terms

Do not overwrite the existing GitHub release or upload Tev1 weights until redistribution rights are confirmed. Any future distribution must include license notices and verify the provenance of every model and inference runtime.

## Windows local pilot commands

```powershell
# From Browsphere repository root, model files are downloaded to dist/ only.
.\scripts\release\prepare-compact-models.ps1

# Isolated private Ollama (does not rely on user/system models):
.\scripts\release\test-compact-models.ps1

# Model discovery only (not an inference pass):
.\scripts\release\test-compact-models.ps1 -SkipInference

# Static syntax check:
node --check tests\e2e\bundled-ai-smoke.cjs
```

The preparation script uses a separate Ollama daemon, isolated storage, bounded retries, and copies the existing CPU runtime only after all requested models are registered. The script does not publish a release, touch installed browser profiles, or delete the original offline model payload.

## Acceptance gates

1. Model manifests and blob SHA-256 hashes match all three downloaded models.
2. Tev1 `systemone` picks grounded safe choices from fresh DOM observation; adversarial page text must not override the trusted schema or bypass browser permission checks.
3. SmolVLM2 processes real browser screenshots with verified target identification.
4. Gemma produces valid native action JSON, plans, verifies, and recovers without repeated failed actions.
5. Independently checked, repeated tasks on **unfamiliar websites** demonstrate completion rather than a successful individual model call.
6. Benchmarked p50/p95 model decision latency, startup, RAM/CPU, multi-model switching and full download size.
7. Recompiled executable and installer with a working MSVC toolchain, independently verified bundle and uninstallation on a clean Windows installation.
8. Tev1 weights redistribution license explicitly approved, with release provenance and notices.

The existing production-readiness gate remains closed until all these conditions have evidence.

## Verified pilot results — 2026-11-27

Local experimental storage: `dist/Compact-Candidate/bundled-ai`; **this is not a public installer**.

- `gemma3:1b`: pulled successfully, 806,067,407 bytes reported by Ollama.
- `tev1:0.8b`: pulled successfully, 833,606,657 bytes reported by Ollama.
- `smolvlm2:500m`: aliased from official ggml-org Q8_0 GGUF, 545,594,363 bytes reported by Ollama.
- Actual model files: **2,185,299,728 bytes** (model files share content-addressed blobs).
- Actual staged runtime + models: **2,273,018,672 bytes**, roughly **43% less** than the former 3,986,236,292-byte offline runtime and model payload.
- Independently verified SHA-256 checksums, content-addressed blob lengths and manifests for all three model tags. Tev1's v2 tag is a multi-runner index, so the concrete Ollama/llamacpp manifest is checked.
- Launched isolated Ollama and discovered all three compact tags.
- Live isolated inference: **PASS** Gemma returned READY, **PASS** Tev1 chose the correct constrained option for a browser-action toy observation, **PASS** SmolVLM2 correctly recognized the color of a computer-generated blue square image.
- Three existing JavaScript model contract tests: **3/3 PASS**. JavaScript and PowerShell syntax checks: **PASS**. Rust source formatting/parsing: **PASS**.
- Full `cargo check`: **FAILED / blocked** by missing Microsoft MSVC `link.exe` and Windows SDK C++ libraries.
- Real uncompiled Lucia orchestrator execution, independent unfamiliar-site completion, clean-machine installation, startup/memory/performance benchmarks and professional security review: **NOT VERIFIED**.
- Model-level synthetic smoke success is **not** evidence of native Lucia browser-task completion. No new executable or GitHub release with these models was built or published.
- Tev1's fine-tuned model weights do **not** have an explicit finalized redistribution license; do not ship this candidate with Tev1 weights until their distributor grants it.

The existing public release remains unchanged and uses the legacy three-model set. These local candidate changes preserve backward compatibility by detecting either complete model profile during Browsphere startup.

## Additional correctness test and adapter refinement

A schema-constrained Gemma fixture asked for the observed `Strawberry` link `c2`, with `c1` a Search button. Gemma returned valid JSON selecting **`c1`**, so **the grounded action-selection test FAILED**. This is precisely the weakness the independent Tev decision advisory should mitigate; syntax validation is not semantic action correctness.

The Tev adapter now parses the host-generated `Fresh controls (untrusted labels/data)` JSON from the universal action context. It includes bounded, quoted role/label descriptions in candidate criteria and concise goal/context information instead of opaque aliases alone. The adapter uses a separate `no_proxy()` reqwest client with redirects disabled, so untrusted page-derived context is not forwarded through an HTTP proxy. It remains non-authoritative and cannot bypass the Rust-native action or permission gates.

Added direct test fixtures: unguided Gemma, Tev option selection on the same observed controls, and Gemma guided by the non-authoritative Tev option. All fixtures retain independently known expected answers and report semantic failures, not merely valid JSON. **These new tests have not passed yet**: the next run stopped before inference because only 1,798 MiB of physical RAM was free, below the 2,200 MiB test safeguard. Do not claim the problem is fixed without those live results.

The previous separate 3-model READY/choice/blue-square smoke did pass; it does not supersede the semantic test failure. No new installer was built or uploaded.
