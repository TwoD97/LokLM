# SM120a SDK continuation 2 — 2026-11-21

## Result

The authorized same-target compiler run reached its 2,700-second work deadline. The SDK check did not finish. The supervisor detected the deadline at exactly 2,700.000 seconds (18:34:37.266097 UTC), terminated its Windows Job, received child exit 124, observed zero owned processes, and closed the Job handle by 18:34:37.268234 UTC. The supervisor command subsequently returned exit 1, its intentional non-success wrapper result. No compiler restart occurred.

This run completed the 61-kernel quantization native batch. Its genuine cache contains 61 entries whose source SHA-256 values match the pinned checkout and whose objects exist. `mistralrsquant.lib` is 124,852,584 bytes, SHA-256 `90c93b3e6b4467d4c045a786e494cb4010bfe5a18d468d2e91209df31164a836`. Cargo emitted `rustc-link-lib=mistralrsquant` and continued to the separate core batch. Core stopped with five objects of 19, no native cache, and no archive. These five partial objects are not claimed reusable.

## Identity and controls

The exact supervised command was `cargo check --offline --locked --no-default-features --features cuda --all-targets -j 1 -vv`, using the retained `target-sdk-20261121-attempt1` and reviewed supervisor SHA-256 `c521bb27d36c2d66ce1ab3e80b6b1df48e18ded3b37165e83b56a399430d9115`. This was a new explicit 2,700-second grant; earlier 900-second failures remain unchanged.

The process-local configuration retained CUDA 13.3, `CUDA_COMPUTE_CAP=120a`, `NVCC_APPEND_FLAGS=-Xcompiler=/Zc:preprocessor --verbose`, two-CPU affinity, one Cargo/CUDAFORGE/Rayon worker, no Git transport/lazy fetch, and offline locked dependencies. Initial free disk was 71,908,605,952 bytes. The minimum observed free RAM was 18,588,291,072 bytes, above the 6-GiB floor. Final target size was 1,687,309,482 bytes.

Before/after checks are identical for all five locks, seven audited build sources, 876 selected CUTLASS files, and adapter commit/tree identity (`910878c3ed5ca4a533c74db51d6bf1e86c23a6b8`). The adapter was clean throughout compilation. No source, dependency, lock, compiler flags, cache records, or build scripts were altered.

## Genuine incremental progress

The log reports `Fresh candle-kernels v0.11.1`. Cargo also replays historical Candle warnings; those warnings are not evidence of a repeated Candle build. Its completed 15-native/11-PTX cache and archive from continuation 1 were verified before launch.

The current quant stage compiled all 61 kernels, saved its own cache, and produced the archive identified above. The retained progress artifact records every object/source/cache hash and timestamp. This is a completed native stage, not full SDK compilation or successful model operation.

Pinned cudaforge `src/builder.rs:477–490` updates and saves its native cache only after the entire compile loop succeeds. Therefore the core five-object prefix, with no completed cache, will be rebuilt on a later invocation; file existence alone does not make an incremental checkpoint. A next compiler window should preserve the valid Candle/quant cache and allow the remaining complete 19-kernel core batch plus Rust checking to finish. No next launch or time extension is authorized by this report.

## Timing and command evidence

The raw supervisor host-command counter remains zero because `/Zc:preprocessor` is carried in response files. A separate read-only extraction pairs 200 response-file expansions with their matching actual `cl.exe` commands; all contain `/Zc:preprocessor`. It also records 67 actual `cicc` commands targeting `compute_120a`. This extraction does not rewrite the original raw counter. No actual compiler-error line was found; deadline termination still makes the run unsuccessful.

Telemetry delivered 330 events with zero dropped/errors/pending and a closed writer. A heartbeat gap of approximately 1,115 seconds occurred before the deadline. Separately, requested 45-second observation calls returned after 1,134.660 and 2,899.741 seconds. The latter delivered the already-recorded native stop late. The exact deadline/cleanup timestamps distinguish native termination from delayed observation delivery; their cause is not established. The grant was not extended to compensate. All wait values, timing events, final status, source/cache identities, and log hashes are retained in the accompanying provenance JSON.

## Remaining gates

Full SDK compilation remains incomplete. No SDK executable or test binary, device query, backend initialization, GPU inference, model load, or download ran. Windows paged-attention support and baseline checked generation/embedding/reranking compatibility remain separate unresolved gates. Neither this native batch nor the earlier SM80 attempts prove actual-device acceptance.

## Manual testing

1. Inspect the companion provenance JSON and retained `status.json`; confirm deadline 2,700.000 seconds, child exit 124, zero owned processes, and equal before/after identities.
2. Rehash the retained quant archive and all 61 cache source/object records; compare with `native-stage-progress.json`. Confirm the core directory has no completed cache/archive.
3. Inspect `build.log` at the recorded stage lines for Candle freshness, quant link emission, and the core 19-kernel batch. Compare paired response-file expansions with their actual host commands rather than treating the raw zero counter as missing flag evidence.
4. Only after a separately granted compiler window, use the retained target with unchanged source/configuration and verified completed caches. Do not fabricate cache entries, silently skip the incomplete core batch, load a model, or treat a successful compiler check as runtime acceptance.
