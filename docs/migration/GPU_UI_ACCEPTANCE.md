# Binding engine direction and pending acceptance

The user-confirmed direction, relayed by the coordinator on 2026-11-19, is one
codebase with separate llama.cpp and mistral.rs builds. The mistral.rs build
must not contain an additional llama.cpp runtime. Inference must use the GPU;
an unavailable GPU is an explicit failure, not permission for a CPU-only
fallback. Footprint takes priority, then speed; existing models are the baseline.
Training remains unauthorized. The Rust application core remains in scope.

The existing Rust/WASM UI stays implemented while an equivalent Tauri Rust/WASM
versus Tauri React comparison is prepared. Rust UI is retained as the preferred
implementation only with measured benefit. Reusing the original Electron
design and interaction behavior remains required for either renderer. No React
replacement or new engine implementation is authorized by this document alone.

## Read-only audit of the current llama.cpp adapter

The current release source depends unconditionally on `llama-cpp-2 = 0.1.161`
with default features disabled and only `common` enabled. The desktop also
depends unconditionally on this inference crate. No CUDA/Vulkan backend feature
is enabled, and `Model::load` explicitly sets `with_n_gpu_layers(0)`. The loaded
model status and Settings copy truthfully describe CPU operation. The current
normal `12eb3251` executable is therefore **not a GPU acceptance candidate**.
The separately built checked example and prepared `checked-ui.mjs` also target
this CPU implementation and must not be launched as the newly requested proof.
CPU compilation, pure tests and no-model UI acceptance remain useful.

These findings come from the actual pinned source, not assumed latest APIs:

- `native/crates/inference/Cargo.toml`, `src/lib.rs` and desktop model loading.
- Installed registry `llama-cpp-2-0.1.161/Cargo.toml` exposes `cuda` and `vulkan`
  features forwarding to the same pinned sys crate.
- Its `LlamaBackend::supports_gpu_offload()` reports available offload support.
  `list_llama_ggml_backend_devices()` exposes backend/type/free and total memory,
  and model parameters support explicit device selection and GPU layer counts.
- The pinned sys crate includes CUDA CMake code requiring a CUDA toolchain and
  Vulkan build support. Local toolkit availability, GPU architecture flags,
  resulting binary dependencies and actual offload have **not** been measured.

A feature flag, device enumeration, or requested layer count alone does not
prove that tensor computation actually ran on the GPU. CPU threads may still
perform orchestration/tokenization; the forbidden case is CPU-only inference.
No mistral.rs dependency or implementation is present. Its exact compatibility
with the existing GGUF, tokenizer, checked schema/grammar, embeddings and
reranker has not been established; no support is inferred from its name.

## Proposed bounded GPU implementation and proof

This is a scope proposal for coordinator review, not an already implemented
backend change. Keep it separate from the Settings rebuild and parser commits.

1. Inspect the existing toolkit/compiler and selected GPU in an approved slot,
   without installing or downloading anything. Select exactly one llama.cpp GPU
   backend for the first proof (CUDA is a candidate for the coordinated NVIDIA
   host; this document does not assert toolchain availability). Report any large
   dependency/toolkit requirement before installation. Use a separate project
   target directory and retain the CPU artifacts unchanged.
2. Add explicit build selection and a fail-closed GPU admission contract. Reject
   CPU-only/no-supported-device configurations before model loading. Select the
   admitted GPU explicitly, request the intended offload, budget device memory
   including context/workspace, and never retry with zero GPU layers on failure.
   Do not silently use an auto-fit result that leaves inference entirely on CPU.
   Preserve the model hash, prompts, tokenizer, bounded128 reasoning, source
   validation, ordinary-history behavior, Ticket checks and cancellation.
3. Define a counts-only load report proving actual model offload, not merely the
   requested parameters: selected device/backend, achieved layer placement or
   equivalent authoritative runtime evidence, VRAM before/after and model pin.
   Verify how that evidence can be obtained from the pinned runtime before
   claiming an enforced guarantee. Keep private reasoning/source text out of
   backend logs. Fail admission if the necessary GPU execution evidence is absent.
4. Negative acceptance: unavailable/hidden GPU, insufficient device memory and
   unsupported backend must fail clearly without a CPU retry or silently loaded
   model. Confirm a subsequent valid request still works. Unit/mock admission
   tests do not replace these separately coordinated runtime checks.
5. Use only `E:/Projects/4Ie/LokLM/models/Qwen3.5-4B-Q4_K_M.gguf`, expected size
   2,740,937,888 bytes and local compatibility SHA-256
   `00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4`.
   This pin is not upstream authenticity attestation. Reverify before loading;
   do not discover alternate paths or download a substitute.
6. After a separately granted GPU/native slot, run synthetic DE/EN checked
   answers with citations, final-only public emission, ordinary history turns,
   rejection/no-fallback, cancellation/lock and a clean subsequent request.
   Adapt the prepared CPU harness to assert the actual GPU load report before
   generation. Record whether timed revocation occurs during prefill, private
   decoding or final decoding; an unclassified timer does not cover every phase.
7. Record exact source/build configuration/executable and model hashes, complete
   process-tree RAM and VRAM, raw outcomes and cleanup. Unload only the owned
   model and close owned native/WebView processes before releasing the slot.
   This bounded test is not full retrieval/model-family/engine parity.

For two engine builds, optional dependencies plus mutually exclusive build
features are a candidate structure. Verify each actual dependency graph and
packaged artifact; a runtime toggle that packages both backends fails the stated
mistral.rs constraint. The separate engine API and owner must be agreed before
editing dependency wiring. Unsupported model/checked features must stay explicit.

## Equivalent UI measurement gate

The prior locked Electron versus Tauri shell measurements are not a matched
Tauri Rust/WASM versus Tauri React comparison and cannot choose the renderer.
Both candidates must use the same Rust backend, Tauri/WebView version, engine
configuration, build optimization, viewport, theme, copied synthetic vault and
complete user flows. At minimum match unlock, populated Library/search/reader,
saved chat/history/citations, settings and lock; missing flows disqualify a
candidate from a broad performance claim.

Use no model for renderer isolation first. Measure the complete process tree,
private/working-set memory and executable/assets, cold/warm launch-to-usable
time, and interaction latency for the same scripted actions. Separate build
time and model/backend time from renderer results. Predeclare a repeated,
alternating run order and retain every raw sample, failure and environment
record. Report distributions and uncertainty; tiny differences inside noise
are not measurable superiority. Compare GPU/model workloads separately with
the same model and backend after renderer equivalence is established. No
numerical result or renderer recommendation is asserted here.

## Manual review

1. Check the pinned Cargo features and `Model::load` in the source tree. Expect
   the current frozen CPU candidate to fail the GPU criteria above.
2. Confirm historical artifact manifests remain unchanged and the CPU model
   harness is labeled superseded preparation, not newly executed GPU evidence.
3. Before implementing the proposed GPU scope, agree its owner, backend and
   build/resource slot with the coordinator. Native execution and installation
   are not part of this read-only audit.
