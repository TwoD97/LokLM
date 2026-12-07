# mistral.rs adapter boundary (2026-11-19)

The 2026-12-07 Windows smoke ran ordinary, non-thinking generation on the
RTX 5090 with the exact Qwen GGUF. The harness verified the GGUF tokenizer
and template, rejected extra chat-control IDs before submission, and observed
generation kernels with Nsight Systems. See [the smoke results](CUDA_SMOKE_RESULTS_20261207.txt).
The table below records the original audit. Production model ownership,
GGUF embedding and reranking, checked generation, and strict YAML fidelity
remain open.

This is an experimental, independently rooted engine crate, not an enabled LokLM
engine or a parity claim. Root and L01 approved this boundary. No desktop, UI,
core, existing inference/vendor, shared Cargo manifest or lockfile is changed.
No model was opened, hashed, downloaded or run during this audit.

## Exact upstream pin and primary sources

Pin **fb4cdc3730dc64b366724e7637a205a8b7747499**, upstream commit dated
2026-11-09, workspace version 0.10.0, minimum Rust 1.95. A revision is used
instead of inferring capabilities from a release name or moving documentation.
All links below refer to that exact official revision:

- [workspace dependencies and MSRV](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/Cargo.toml)
- [GGUF format matrix](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/docs/src/content/docs/reference/gguf-support.md)
- [GGUF architecture dispatch](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/gguf/arch_registry.rs)
- [dense qwen35 metadata/tensor-inventory resolution and tests](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/gguf/normal_registry.rs)
- [CUDA quantized tensor dispatch](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-quant/src/gguf/cuda.rs)
- [embedding loaders](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/pipeline/loaders/embedding_loaders.rs)
- [request admission, especially validate_reasoning_budget](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/request.rs)
- [SDK generation, streaming, tokenization and CPU fallback](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs/src/model.rs)
- [request builder](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs/src/messages.rs)
- [builder defaults](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs/src/gguf.rs)
- [builder implementation](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs/src/model_builder_trait.rs)
- [device mapping](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/device_map/mod.rs)
- [SDK features](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs/Cargo.toml)
- [core features and nonoptional dependencies](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/Cargo.toml)

## Capability and artifact matrix

| Existing contract / artifact | Source-level capability | Adapter admission / remaining evidence |
| --- | --- | --- |
| Qwen3.5-4B-Q4_K_M.gguf | `normal_registry.rs` resolves `qwen35` metadata/tensor inventory to dense Qwen3_5 and tests it; K-quants and mixed Q4_K/Q6_K/F32 tensors documented; CUDA dispatch contains Q4K/Q6K branches | Candidate only. Exact tensor layout, tokenizer, special-token escaping, chat template and baseline GPU kernels untested; file name alone never proves support. |
| Baseline generator identity | Existing local compatibility SHA256 `00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4`, 2,740,937,888 bytes | Runtime verification must use explicit caller path and retained file guard; this is not upstream authenticity. Baseline path is `E:/Projects/4Ie/LokLM/models/Qwen3.5-4B-Q4_K_M.gguf`. |
| bge-m3-Q4_K_M.gguf | GGUF embedding models explicitly unsupported; no BGE embedding loader in pinned enum | Explicit unsupported format/capability. No conversion, substitute model or llama routing. Preserve mean pooling + 1024 dimensions if implemented later. |
| Qwen3-Embedding-0.6B-Q8_0.gguf | Qwen3 embedding loader exists for the original checkpoint path, not GGUF embeddings | Explicit unsupported GGUF. A family-name match does not authorize safetensors substitution. Preserve last pooling, query prefix, normalization and 1024 dimensions. |
| bge-reranker-v2-m3-Q4_K_M.gguf | No compatible BGE GGUF ranking path identified in pinned architecture/embedding dispatch | Unsupported. Existing BOS/query/EOS/SEP/document/EOS, 1024 context, 2800 UTF-16 passage cap and sigmoid rank contract must survive any future port. |
| Ordinary generation | RequestBuilder, finite max_len, streaming responses, tokenize API | Experimental SDK transport uses actual requests/results; no model-owning production loader yet. GPU-only selected-device checks required, and actual kernel execution evidence remains distinct. |
| Checked generation | JSON Schema constraints exist, but `NormalRequest::validate_reasoning_budget` rejects reasoning budget plus any constraint | **Blocked**, not equivalent. Existing private 128-token phase, verified closure, combined output budget and post-closure grammar require an upstream state transition. No unconstrained JSON fallback or reasoning disablement. |
| ContextPlan / citations | Existing core owns immutable prompt, ordered schema, evidence catalog and ComparisonPlan parser | Preparation retains the same bundle, language validation, actual-token budget check and parser. A prepared checked request is not a runnable request. |
| Streaming / cancellation | SDK Stream owns a response receiver and borrows Model; core detects closed receivers | Poll Ticket while awaiting submission and chunks; drop receiver on cancellation; reject late publication. Cancellation is scheduler-cooperative, not a hard GPU interrupt or proof memory is scrubbed. |
| Windows/Linux GPU | `cuda` feature; explicit CUDA device creation must fail on absence | Never call upstream `best_device` / `cuda_if_available`; they can choose CPU. No automatic mapping/spill. CUDA toolkit/driver/compiler and kernels untested. |
| Apple GPU | `metal` feature | Separate feature build; no CUDA+Metal combination. Runtime acceptance untested. |
| Footprint | Rust SDK brings Candle, tokenizer, llguidance, HTTP/image/audio/tool infrastructure even with defaults disabled | No complete-process, installer, peak RAM or VRAM numbers measured. Optional dependency exclusion is a source property, not a measured binary-size result. |

Other artifact pins stay identical to existing inference: BGE
`e251234fcb7d050991a6be491952f485bf5c641dd10c3272dc1301fd281ad50f`,
Qwen embedding `06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439`,
reranker `e186a244ed455b4ab66ec64339ce7427a6ae13f5c0b5e544de96e50f0f8b3673`.

## Dependency isolation matrix and exact ownership

| Build | Dependencies / intended wiring | Status |
| --- | --- | --- |
| Adapter policy tests, no default features | loklm-core with defaults disabled, sha2, hex, zeroize, serde_json; no compiled llama or mistral runtime | Independent `[workspace]` in this crate; no native lockfile touched. Cargo may still resolve optional dependencies when creating a lockfile. |
| Adapter CUDA SDK transport | optional exact-revision mistralrs, defaults false, `cuda`; Candle core =0.11.1 physical-device enum, Tokio and Either for SDK/cancellation | Source only; no fetch/build run. |
| Adapter Metal SDK transport | same revision, `metal` | Source only; no fetch/build run. |
| Final llama application | L01 facade selects only optional llama dependency | Owned elsewhere; not implemented by this crate. |
| Final mistral application | L01 facade selects only optional adapter dependency and selected GPU backend | Still requires shared feature wiring and runtime acceptance; this crate does not make the existing application dual-engine. |

Proposed future shared boundary: inference Cargo.toml optional path dependency
`loklm-mistral-adapter = { path = "../../engines/mistral-adapter", optional = true,
default-features = false }`; mutually exclusive `engine-llama` / `engine-mistral`
features; lib facade delegates without changing public Model/CheckedGeneration
operations. This is a proposal, not an edit. Root/L01 own final routing, original
owner owns llama/vendor and existing build edges. No new UI or training path.

An optional git revision does not pin all registry transitive versions: a reviewed
lockfile and dependency/license audit are still required in an approved build
slot. Upstream also pins hf-hub via git and requires Rust 1.95; don't silently
upgrade the application toolchain or global serde_json features.

## Admission and runtime acceptance requirements

Use fresh device-specific free-memory observation plus explicit conservative
weights/context/workspace/headroom estimates, checked arithmetic and refusal on
unknown/insufficient VRAM. An estimate is not a measured allocation. Requested
backend, configured device, loaded tensors and observed kernels are different
facts. The SDK transport checks the configured device but deliberately reports
GPU execution as **unobserved**: this cannot satisfy production GPU acceptance.
L01 must not use a caller-supplied Boolean as proof of GPU execution.

Future loader: require local canonical path and exact hash/size under retained
read guard; explicitly construct `Device::new_cuda(ordinal)` or Metal equivalent,
use `DeviceMapMetadata::dummy()` (keep all layers on the explicit base device),
disable prefix cache, use one sequence, bound context and cache allocation, and
set `TokenSource::None` rather than SDK's cached-token default. Do not discover
credentials, use Hub IDs, accept downloaded tokenizer overrides, auto-spill, or
initialize GPU during policy tests. Validate actual template and tokenization
against special-token injection fixtures before enabling baseline generation.

Ticket must be checked before hashing/loading, submission, receiving, parsing
and publication. Model/file guard lifetime must extend through engine termination;
SDK loading and synchronous kernels are not promptly interruptible. Dropping an
async handle alone does not establish worker termination or zeroization. Verify
quiescence and buffer teardown before claiming cancellation/lifetime parity.

Vector profiles retain core artifact/dimensions/query/sanitization/normalization
identity and add mistral revision, selected backend and precision/pooling profile.
Unsupported embedders return failure; no vector index is produced. Existing
llama and original-node vectors must never be relabeled or mixed.

## Manual testing

1. In an approved CPU slot, run the no-model adapter tests listed in README;
   verify canceled/stale tickets, unavailable GGUF embedding/ranking and checked
   composition reject without any runtime or model initialization.
2. In a separately approved GPU build slot, compile each selected backend and
   inspect its dependency tree for absence of llama; inspect the llama build for
   absence of mistral/Candle. Both/absent GPU runtime feature combinations must
   reject, while policy-only tests remain available.
3. Only after loader/telemetry integration, use the exact baseline file with
   network blocked, two CPU threads, one sequence and bounded context; require
   hash/size, tokenizer framing, CUDA/Metal placement and observed kernel evidence.
   Try no GPU, unknown VRAM, insufficient VRAM, cancellation during wait/decode,
   session revocation, malformed output and literal role/think delimiters.
4. Do not enable checked generation until PATCH_PLAN tests prove counts-only
   private reasoning, exact natural/forced closure accounting, schema enforcement
   and original ComparisonPlan validation on actual baseline output.
