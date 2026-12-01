# Bounded policy validation (2026-11-19)

Root granted a ten-minute CPU2 window on source base bda6ebb2/aligned lock. Every
Cargo invocation used `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2`, `--offline` and
`--locked`; SDK cuda/metal features were never enabled. All owned processes
exited and the CPU2 slot was explicitly released before documentation work.

| Command from this adapter directory | Exit | Result | Wall time |
| --- | --- | --- | --- |
| `cargo test --offline --locked --no-default-features -j 2` (initial) | 0 | 13 passed, unused private stream code warnings | 40.69s |
| `cargo clippy --offline --locked --no-default-features --all-targets -j 2 -- -D warnings` (after fix) | 0 | Strict Clippy passed | 13.34s |
| `cargo test --offline --locked --no-default-features -j 2` (final source) | 0 | 13 passed | 2.70s |
| `cargo test --offline --locked --no-default-features --features serde_json/preserve_order -j 2` | 0 | Same 13 passed | 12.00s |

Each test configuration ran 4 stream-protocol unit tests, 7 contract/checked-plan
tests and 2 JSON-feature/fingerprint tests, with zero failures or ignored tests.
The SDK topology integration target and doc-tests each ran zero tests. The SDK
transport's cancellation test was excluded with that module; it did not pass by
virtue of the policy tests passing. These are 13 distinct tests, not 26 distinct
tests from running the two configurations.

The tested source diff is four added lines in owned code:

1. `src/lib.rs`: compile the private stream module only under `sdk` or unit tests,
   rather than including unreachable transport helpers in the policy-only library.
2. `src/stream.rs`: assert completion is false before terminal/usage, false after
   terminal alone, and true after final usage in the existing stream test.

No lint suppression, public API change, feature/dependency/manifest alteration,
shared-core edit, model substitution or vendor change was used to obtain green
checks. The aligned Cargo.lock hash remains
`afa542061d1c748ef57ce34e592a8d812ee4f977e078f872c13fb4aaaa8ba4dd`.
All 434 vendored files still pass their recorded original/patched hash audit.

## Tests deliberately not attempted

The missing-lock details below describe the completed CPU2 window. A subsequent
source-only grant prepared the three isolated locks; see compat/SOURCE_SETUP.md.
The subsequent YAML window stopped on its first baseline fidelity test: `_10`
became JSON number 10 instead of a string. Patched/differential/selected upstream
tests did not run; see compat/VALIDATION.md for the separate failed result.
The next explicitly granted window did complete: compat/OBSERVATION_RESULTS.md
records 144 equal observations, 57 upstream passes, three comparator negatives,
and both strict fidelity tests failing. The 13 policy tests above are separate.

- `compat/baseline/Cargo.lock` is absent.
- `compat/patched/Cargo.lock` is absent.
- The patched serde-saphyr selected upstream tests have no reviewed isolated
  test-copy lock. The immutable archived vendor Cargo.lock selects regex 1.12.2,
  which cannot satisfy its patched runtime bound =1.13.2. It was not rewritten.
- No manifests or isolated locks were generated to bypass these prerequisites.
  A separate source-resolution grant must create and review controlled probe/test
  locks, including equality of non-regex dependencies for differential comparison.

The passing preserve_order configuration exercises the existing ordered-schema,
duplicate-key/citation validation and fingerprint contracts in this adapter. It
does not compile the patched YAML package, prove serializer quoting parity, run
all application persistence fixtures or establish upstream SDK compatibility.

## Remaining engine acceptance

At this historical policy checkpoint the actual SDK transport, CUDA/Metal
dependencies and SDK topology/cancellation tests remained uncompiled. The later
CUDA all-target check passed on 2026-12-01; see SDK_CHECK_RESULT.md for exact
source, logs and limits. It did not link or execute those tests. No backend/device initialization, model access/inference,
GPU execution observation, UI operation or complete-process footprint measurement
occurred. Checked bounded128-to-schema composition, baseline GGUF embedding and
reranker support, verified model ownership/loading and application routing remain
unfinished as documented in CAPABILITIES.md and PATCH_PLAN.md. This policy gate
does not complete or validate the full second engine.

## Manual testing

1. In an approved CPU2 slot, rerun the final no-default command and strict Clippy
   above; expect 13 tests passed and no warnings promoted to errors.
2. Run the preserve_order variant; expect the same 13 passes, including unchanged
   vector fingerprint snapshots and duplicate-key/ordered-schema rejection.
3. Before quoting tests, obtain/review the missing isolated locks; then follow
   compat/README.md and require exact synthetic corpus agreement. Do not count
   an absent lock, gated SDK target or empty output as a passing compatibility test.
