# Actual CUDA model acceptance — 2026-11-21

The accepted CUDA examples built from `6f7b24931cd6dafa98d7c4a7d4e0cd25c7485017`
now pass actual registered-device discovery, ordinary Qwen generation, English
and German checked generation, BGE-M3 embeddings, Qwen embeddings including the
code-query path, and bilingual BGE reranking on the NVIDIA GeForce RTX 5090.
These are synthetic engine checks, not desktop, release, full semantic quality,
full offload, sustained performance or portable packaging acceptance.

The four executables are exactly those recorded in
[CUDA_BUILD_20261121.md](CUDA_BUILD_20261121.md). No rebuild, source repair,
dependency change, download, training or personal document access occurred in
this validation. All three supervised windows exited 0 and reported zero owned
processes. The companion JSON pins the actual evidence and outputs.

## Device and DLL boundary

Static PE inspection verified the accepted executable hashes, x64 format and
absence of delay-import directories in the eleven inspected files. CUDA-linked
examples normally import `cublas64_13.dll`, which imports `cublasLt64_13.dll`;
their combined installed size is 512,171,744 bytes. This is not a measured
redistribution footprint. The exact installed location is CUDA 13.3 **bin/x64**,
not its parent bin. The prepared launcher was corrected to that observed
directory, preserving its original source. Only process-local PATH changed;
no DLL was installed or copied and no global setting changed.

The DLL review pins both cuBLAS DLLs and the inspected System32 CRT/driver
entrypoint files. API-set, KnownDLL, SxS and dynamic driver-module resolution
remain OS-loader behavior. Actual loaded module paths were not captured, so
successful execution does not establish a complete runtime dependency closure.

`capabilities.exe` and `gpu_inventory.exe --allow-device-query` completed in a
2.312-second supervised execution window. The inventory reported CUDA registry
index 0, name CUDA0, RTX 5090, hardware ID `0000:01:00.0`, 34,162,343,936 total
bytes and 32,499,564,544 free bytes. Free memory was an observation, not a
reservation. Subsequent requests explicitly selected that registry index and
validated the model load's CUDA0/backend report; this is not automatic selection.

## Actual model results

All model files were already present under `E:/Projects/4Ie/LokLM/models` and
matched the existing source's full SHA-256 pins before and after execution.
Read-only GGUF metadata supplied the exact layer-request bounds. The same-open-
object Windows/CRT transport is reported by each actual load.

| Operation | Explicit layers requested | Actual acceptance |
| --- | ---: | --- |
| Qwen3.5-4B ordinary generation | 33 | Correct ALPHA-47 answer and source citation; streamed result checked |
| Qwen checked generation | 33 | Correct EN and DE typed answers/citations; bounded private thinking and combined output accounting |
| BGE-M3 passage/query embeddings | 25 | Finite 1024-dimensional normalized vectors |
| Qwen3 embedding passage/document query/code query | 29 | Finite normalized 1024-dimensional vectors; distinct document/code fingerprints |
| BGE reranker | 25 | Both relevant EN/DE passages score above the unrelated passage |

Qwen load accounting observed 2,729,969,664 allocated selected-GPU weight bytes
across 426 regions. BGE embedding reported 187,375,616 bytes; Qwen embedding
633,205,120; reranking 187,973,760. These counts distinguish selected-GPU weight
placement from total file size and do not imply that every tensor resides there.
Requested layers are not achieved-layer or utilization measurements.

Checked English used 729 prompt/212 output tokens and 15,534 ms; German used
752/222 tokens and 6,453 ms. Both reached 128 private tokens and used two forced
closing tokens. Only private-token counts were reported, not private text.
The ordinary stream matched its final answer. A language mismatch was rejected.
Cancellation returned `Revoked` in 176 ms and lock revocation in 160 ms, measured
from request entry with a 150-ms trigger. These particular cancellation results
do not identify the interrupted graph phase or promise CUDA kernel preemption.

BGE query cosine was approximately 0.8360 and Qwen approximately 0.6605; these
single pairs are diagnostics, not retrieval-quality benchmarks. Rerank scores
were EN 0.9996843, unrelated 0.00001657, DE 0.9966595. Normalization, finite
values, exact dimensions, actual code-query execution and fingerprint separation
were asserted in both the native example and the supervising result checks.

## What constitutes execution evidence here

The load report explicitly does not assert subsequent computation. Actual
successful operations also traversed the compiled `ObservedContext::decode`
and `publication` guards in `src/llama_gpu.rs`. They require a fresh sequential
decode observation, nonzero completed selected-device matrix operations,
synchronization, current memory accounting and an unrevoked Ticket. A missing,
stale or poisoned observation would fail the operation before publication.
This is actual guarded execution evidence in addition to observed placement;
raw per-decode counts are not independently exported by these examples.

The Qwen window completed in 100.844 seconds and the three-vector/rerank window
in 81.000 seconds, including verification overhead. Each used a shared
300-second execution deadline, two-CPU Job affinity, a 6-GiB free host-memory
floor, bounded output and kill-on-close ownership. Minimum observed free host
memory exceeded 16 GB for Qwen and 17 GB for the vector window. No deadline,
resource stop, output overflow or cleanup error occurred; stderr was empty for
all model commands. These timings include different initialization/loading
costs and are not a comparative throughput or footprint benchmark.

## Remaining gates

The current release tree already has the same production inference/vendor code
and explicit desktop GPU selection/loading, but its accepted desktop binary is
common-only. A fresh CUDA desktop build and actual native indexing/retrieval,
history, cancellation, lock and persistence acceptance remain required.
Existing CPU-only UI fixtures must not be relabeled as GPU results. The Qwen
embedding example follow-up is a diagnostic-only source difference between the
trees, not missing production embedding implementation.

Actual unavailable-device/insufficient-memory runtime negatives, complete DLL
distribution/provenance, normal picker acceptance, sustained performance,
full-process footprint, matched UI/engine comparisons, Mistral parity and the
remaining original-app feature gaps are still open. Historical warning-free
wrapper and CUDA-translation-unit CRT audit qualifications remain unchanged.
No CPU or cloud fallback was used, and no LoRA training was started.

## Manual testing

1. Review the companion JSON's source, executable, supervisor, model and output
   hashes. Keep the three run directories and historical attempts unchanged.
2. With the same already installed CUDA/CRT files and exact pinned model files,
   reserve one exclusive GPU window. Run the exact device supervisor with its
   recorded admission hash; it must report the explicit registry device and
   zero remaining processes. Do not infer another machine's device index.
3. Only after checking that identity, run the fixed Qwen supervisor. Expect the
   correct cited EN/DE synthetic answers, bounded private-token counts, matching
   ordinary stream, cancellation/lock rejection and clean owned-process exit.
4. Run the fixed vector supervisor with `--authorized-vector-acceptance` in a
   separate window. Expect all three modes, finite normalized 1024-dimensional
   vectors, distinct Qwen code/doc fingerprints and both relevant rerank scores
   above the unrelated score. Preserve any failure without retrying on CPU.
5. Perform desktop CUDA UI acceptance separately after its own build. Do not
   use these command-line passes as proof that indexing, native dialogs,
   persisted conversations or GPU selection UI already passed.
