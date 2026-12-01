# CUDA SDK compiler checkpoint, 2026-12-01

The pinned adapter at `61ac05ce6ca859c03b5b12a186ff0a296d536674` completed
`cargo check --offline --locked --no-default-features --features cuda --all-targets
-j 1 -vv` successfully with Rust 1.95.0. This supersedes earlier statements that
the SDK transport and gated test sources were uncompiled. Cargo reported 38m44s.
It did not link or execute test binaries, initialize a device, load a model or
establish full second-engine behavior.

Exact logs, status, source/lock identities, cache identity, cleanup and telemetry
are copied byte-for-byte into `provenance/sdk-check-20261201`, with a hash/size
manifest and Git text conversion disabled. The supervisor took 2608.578 seconds,
recorded 9,979,166,720 minimum free system bytes and verified unchanged before/after
source and lock identities. Its final job process count is zero. Target cache size
was 1,874,789,881 bytes; this is neither installed package size nor runtime RAM.

The Cargo child exited zero while its Windows job retained a single MSVC
`vctip.exe` telemetry helper. Read-only inspection identified that exact job and
helper executable before closing only the owned helper. The supervisor then
completed its normal quiescence/source verification. The cleanup record is
retained; no unrelated process was terminated. Future supervisor handling should
bound this post-compiler helper wait without presenting it as active compilation.

This resumed build used the recorded SM120a development cache for RTX 5090.
It establishes no GTX 1080 Ti compatibility. The current run recorded zero new
host-preprocessor command observations; prior native cache evidence remains
separate. No new `/Zc:preprocessor` command proof is claimed from this log.

Remaining gates: linking and executing no-device SDK tests; actual GPU model
loading, operation/cancellation/memory proofs; checked private-reasoning-to-schema
composition; baseline GGUF embedding/reranking; application integration and
complete-process/packaged comparison. The retained YAML strict-fidelity failures
also remain failures. No model or training job was started by this checkpoint.

## Manual testing

1. Read the copied status and queue: expect exit zero, equal source/lock snapshots,
   zero owned processes and the source commit above. Verify every manifest hash.
2. Read the Cargo log's final result and the owned-helper cleanup record together;
   do not interpret supervisor elapsed time as model latency or kernel performance.
3. Before any rerun, use the existing bounded pinned-source supervisor and inspect
   source/cache identity and active jobs. A repeated check must use a fresh output
   directory; retain these logs. A check pass must not be reported as linked tests
   or real-model acceptance.

## Next link gate, prepared but not run

`scripts/link_sdk.py --output <fresh-output>` prepares the next actual Cargo
test-binary link using `test --no-run`, the same pinned CUDA/source configuration,
one build worker and two allowed CPUs. It refuses another compiler/native UI,
requires 10 GiB available memory and 20 GiB disk, and stops at 90 minutes or
6 GiB free memory. It never executes a test binary or initializes a model/device.
It closes only its owned Windows Job and reports any remaining helper cleanup.
The source is syntax-reviewed only; this gate has not been launched or passed.
Run it only after desktop/Writing validation releases resources, inspect its
exact command/source/lock result, then review the selected test binaries before
a separate no-device execution. Do not equate `--no-run` with tests passing.
