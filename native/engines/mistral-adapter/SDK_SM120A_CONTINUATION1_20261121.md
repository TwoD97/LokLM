# SM120a continuation: Candle native batch completed

The retained-target continuation completed Candle's 15-kernel native batch and produced its archive. The overall SDK check remains incomplete after the unchanged 900-second work deadline. No model, device, backend or test binary ran.

## Terminal and supervision evidence

The owned child exited 124, supervisor exited 1 and Job active-process count was zero. The deadline condition was detected at 900.375 seconds, UTC `2026-11-21T17:39:07.641850+00:00`. `TerminateJobObject` returned within the same recorded monotonic tick. Child wait and Job quiescence finished at `17:39:07.644857+00:00`, approximately 3 ms later in the UTC records. This separates detection from cleanup; it does not retroactively explain the earlier 974.516-second attempt.

The best-effort writer delivered all 114 events, with zero drops/errors/pending events, and closed. The heartbeat data contains a 397.406-second observation gap from 17:26:57.429816 to 17:33:34.836066. A requested 45-second tool observation returned 411.6530765 seconds. The cause remains unestablished; no deadline extension or restart was made.

All seven audited sources, CUTLASS/cudaforge, five locks and clean adapter commit/tree identities match before/after. Initial free disk was 72,004,939,776 bytes; minimum observed free host RAM was 18,881,421,312 bytes. The retained target is 1,091,063,356 bytes. These are partial-build figures, not product footprint.

## Concrete incremental progress

The raw log states that all 11 PTX kernels were up-to-date, while the native batch initially compiled 15 of 15. Source inspection explains why: pinned cudaforge `builder.rs` updates/saves native cache only after the complete parallel compilation loop succeeds. The previous interrupted batch's two object files were therefore recompiled, not accepted as cached success.

This continuation subsequently reached that checkpoint:

- All 15 native objects exist; 13 were newly added relative to the pre-continuation target, and the two previous objects were recompiled.
- All 11 PTX files retain their prior hashes.
- The genuine `.cudaforge_cache.json` now contains 26 entries: 11 PTX and 15 native. Each entry was independently checked against its actual source SHA-256, object path/existence, `sm_120a`, expected explicit-argument hash and empty watch-path hash. No cache records were fabricated or edited.
- `libmoe.a` exists at 47,453,378 bytes, SHA-256 `5d4b9eb182f11c8c90d5f6e1be8138ddab1d983c07989554c188c39af16fa44a`. The build script emitted `cargo:rustc-link-lib=moe` and Cargo advanced to later Rust dependencies.
- Forty-five actual MSVC response-file/command pairs contain `/Zc:preprocessor`; 15 actual device compiler command lines target `compute_120a`.

The cache and archive establish a completed Candle native stage, not successful full SDK compilation or executable linking. With identical source/configuration, this completed batch is now eligible for reuse. Later SDK native batches may have the same all-or-nothing checkpoint behavior.

No precise per-kernel start timestamps were recorded. Successive object completion-time intervals range 2.089â€“430.528 seconds, median 32.247 seconds; they include inter-source overhead and the observation gap and must not be labeled kernel CPU times. Exact per-object hashes, timestamps and prior-output comparisons are preserved.

## Evidence and proposed next window

`provenance/sdk-sm120a-continuation1-20261121.json` records the terminal state, source identities, raw artifact hashes, timing and complete incremental audit. Task-local raw artifacts remain under `mistral-fb4cdc3-sm120a/sdk-compile-20261121-continuation1`.

A **2,700-second compiler-only continuation proposal** is prepared under:

`C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm120a/sdk-compile-20261121-continuation2-plan`

`proposal.json` and `continuation2-proposal.patch` describe the change. `supervise-2700s-proposal.py` retains the same target, source/configuration, explicit SM120a, corrected host flag, Cargo verbosity, offline controls, CPU2 affinity, one worker, 6 GiB RAM floor and 20 GiB initial disk floor. Its telemetry helper is byte-identical to the validated nonblocking helper. No new run has started.

The selected cache manifest covers 39 files / 109,129,095 bytes: completed Candle outputs/cache, `ptx.rs` and Candle Cargo fingerprints. It also verifies all 26 kernel source hashes. It references the previous full-target identity without redundantly rehashing/duplicating every older Rust artifact; its narrower coverage is explicit. The full seven-source/CUTLASS/five-lock and before/after adapter identity checks remain.

Forty-five minutes is a planning allowance for sustained subsequent SDK compilation, not a measured full-build duration or permission to extend automatically. It avoids another artificial short-window cycle. The next run remains held for coordinator review and resource transfer; stop on first error or its reviewed bound and preserve all outputs.

## Manual testing

1. Verify the 26 cache entries against the actual pinned source hashes and expected `sm_120a`/argument/watch hashes. Confirm the 15 objects, 11 unchanged PTX files and recorded archive hash.
2. Inspect the raw log's PTX reuse, 15 of 15 native compilation and emitted `rustc-link-lib=moe`. Do not confuse this completed stage with full SDK success.
3. Check the timing records: 900.375-second detection, separate native termination/wait/quiescence events, zero owned processes and the explicit 397.406-second heartbeat gap.
4. Review the 2,700-second proposal and selected cache coverage before granting any run. Expect the same configuration/target, preserved historical evidence and no model/device/test execution.
