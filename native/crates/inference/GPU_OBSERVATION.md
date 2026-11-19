# Pinned GPU observation extension — code-only review

This is the coordinator-authorized implementation of the observation proposal
in `GPU_POLICY.md`, reviewed at the caller boundary by L01. It is not a GPU
loader or a validated GPU runtime. No native build, backend initialization,
model, CUDA/Vulkan compilation or benchmark has run for this patch. Historical
executable artifacts remain unchanged. The earlier policy tests do not validate
this new native code.

## Source and dependency scope

The cached original `llama-cpp-2` and `llama-cpp-sys-2` **0.1.161** archives were
SHA256-verified before extraction. `VENDOR_SOURCES.json` records every original
path, byte count and hash plus the published wrapper repository revision. The
initial audit found 1,961 files, 37,694,437 bytes and zero differences. These are
repository source bytes, not packaged application/runtime size. Registry files
were not modified. `.gitattributes` preserves original vendor bytes on checkout.

`VENDOR_PATCH.json` records every modified/added vendor file and its current
hash. `vendor-observation.patch` is the exact review diff against the original
archives. Regenerate it with `vendor_sources.py --patch-cache <explicit-cache>`;
the script verifies archive hashes again. A plain invocation reports any original
file differences/additions/removals without mutating source. No source was
downloaded; original cached archives were used. Only the two missing license
texts were fetched from the exact pinned upstream revision, separately recorded.

Current patch changes nine existing files and adds five code/test files plus
four root license copies. It includes Rust API documentation, compile-fail examples, state
tests and modification notices, with no removed upstream lines. This exceeds
the early 250–450-line implementation estimate; use the generated exact diff,
not that estimate. No llama/ggml engine implementation files were changed.

Changed existing package files:

- Wrapper `src/lib.rs`, `src/model.rs`, `src/context.rs`, `src/speculative.rs`,
  `src/mtmd.rs` (the last two reject alternate compute bypasses).
- Sys `wrapper_common.h`, `wrapper_common.cpp`, `build.rs` (header rebuild
  tracking only), `Cargo.toml` (include added header/test in source packaging).

Added code/test files: wrapper `src/gpu_observation.rs`; sys
`gpu_observer_state.h`, `gpu_observer_impl.h`, `tests/gpu_observer_state.cpp`
and `tests/gpu_observer_native.cpp`. Both packages also carry verified upstream
`LICENSE-MIT`/`LICENSE-APACHE` files at their own roots.

Workspace changes are exactly the two local `[patch.crates-io]` mappings, vendor
workspace exclusions (avoid inadvertently running upstream tests in a workspace
test), and removal of registry source/checksum fields for those same two locked
packages. No package version, feature or dependency upgrade. Lock resolution
has not yet been checked by Cargo. The archive checksums remain in the source
manifest; paths in the lock mean locally patched source, not pristine archives.

## Safe API and ownership

With the already-existing `common` feature:

```rust,ignore
model.gpu_placement(device_index) -> Result<GpuPlacement, GpuObservationError>
model.new_context_observed(backend, params, device_index)
    -> Result<LlamaContext<'_>, GpuObservationError> // requires &mut model
context.gpu_execution() -> Option<&GpuExecution>
context.vocab() -> LlamaVocab<'_>
```

The exclusive model borrow lasts through the context lifetime. This deliberately
avoids the pinned upstream constructor's acknowledged concurrent `&self` model
mutation. Existing nonobserved constructors/signatures remain unchanged. Prepare
chat metadata and schema samplers first; tokenize/check EOG/detokenize using the
context's read-only vocab, which cannot construct another context. The future
LokLM adapter needs a single internal model lock covering the entire context
lifetime and nonlocking guarded helper calls; its public `&self` operations can
remain unchanged. No unsafe shared model alias is introduced.

The observer is a stable native heap allocation owned by an optional context
field. Context remains `Send` and **not Sync**; observer state has a native mutex
and fatal flag, no global counter. Public clonable params never receive callback
pointers: only a private local native params copy is modified. Existing callback
or userdata is rejected, not overwritten. The observer field is installed before
attachment so attach failure follows the normal context drop ordering.

`LlamaContext::drop` calls `llama_free`; the pinned native context destructor
synchronizes before freeing its scheduler/buffers. Only after that returns do
Rust fields drop the observer. On native constructor failure the observer stays
alive through the constructor call and is then freed. No native context handle
escapes, and no observer callback can legitimately outlive its context. No raw
pointer/address is emitted in observation reports or errors.

## Placement and execution are separate

Placement enumerates typed model tensor metadata and actual buffer handles. It
follows bounded view chains, deduplicates roots, equal data regions and backing
buffers, excludes host and pinned-host buffers, requires weight usage, rejects
missing allocation/overflow, and matches the selected device handle. Reported
logical weight bytes are distinct from unique backing allocation bytes. It does
not count requested layers or infer full-layer placement. Unknown partially
overlapping regions and address arithmetic overflow are rejected rather than
double-counted. Actual runtime/model validation remains necessary.

Execution uses the existing scheduler callback. In this exact pin, `ask=false`
occurs after graph compute succeeds and the **actual split backend** is
synchronized. The callback looks up the node backend through the context's
scheduler and accepts only selected-device `MUL_MAT`/`MUL_MAT_ID`, never a copy,
view, allocation or CPU operation. It arms one node/backend/context/generation,
then matches all of them in the completion callback. No tensor contents, names,
prompt text, token values or private reasoning are read or logged. Reported count
one means one specifically observed operation, not total utilization or workload.

The post callback **always returns true**, including poison/error paths. The
pinned scheduler treats false as a loop break that can still return success;
that behavior is not used as cancellation. The enclosing finish gate rejects
poison or absent evidence. Every decode begins by invalidating previous proof.
Duplicate/out-of-order lifecycle, wrong armed identity, stale generation,
counter overflow, missing completion, abort or any later graph error invalidates
the entire attempt. A clean subsequent begin can retry a failed decode. Native
constructor/attachment failures and mutex failures are permanently fatal for
that observer. No evidence is reused across contexts.

Observed `decode` preserves its Result signature; absent proof after native
success returns `DecodeError::Unknown(GPU_OBSERVATION_ERROR)`, where the reserved
value is -32001. Native decode errors remain native errors and clear the report.
Observed `encode` invalidates prior evidence and rejects before running any
compute. MTP speculative construction rejects either owned observed context;
optional MTMD evaluation rejects and invalidates an observed context before
native evaluation. `new_context_with_ctx_other` also refuses an observed peer
before passing any pointer to native construction. These preserve nonobserved
behavior. Optional MTMD was not enabled or built. Raw context pointers and
`synchronizable_ptr` remain crate-private; public vocab cannot construct a model.
Cache/session transfers and samplers do not call model decode/encode in the
audited wrapper; they are not execution evidence. `gpu_execution()` borrows a non-Clone/non-Copy report from the context,
so the next mutable attempt cannot occur while that borrow is used. Public
policy snapshots cannot construct a report.

The callback synchronizes each graph segment in this pinned implementation;
splitting at the observed matrix can additionally change graph fusion and
scheduling. **Overhead is unknown**. Measure it on the shipped backend and model,
including prefill/decode, before claiming speed. Fused/unobservable GPU paths
may be rejected; do not silently remove the execution requirement to accept them.

## Caller integration still pending

The application still uses historical nonobserved CPU contexts. This patch
does not satisfy the user's GPU-only-inference gate. Atomic adapter work must
implement explicit backend/device fit admission, verify actual placement, use
observed contexts for generation prefill/private/forced-close/final decoding,
embeddings and each rerank candidate, check Ticket revocation before publication,
and fail without zero-layer/CPU fallback. Engine/backend/precision/observation
policy must version runtime/vector identity before new vectors can be reused.
No GPU report can be inferred from the previous CPU validation artifacts.

## License and attribution

Original wrapper/sys package metadata licenses are MIT OR Apache-2.0. The
published archives omit their root license files; unchanged texts from the
exact wrapper revision are in `vendor-licenses/LICENSE-MIT` (Dial AI copyright)
and `LICENSE-APACHE`, with URLs/hashes in `vendor-licenses/SOURCES.json`. Retain
identical copies at both vendor package roots (included in sys package metadata)
so a path-package license collector cannot inherit the application license. Retain
these in source and binary distribution notices. Modified files carry an explicit
LokLM modification notice. The copied llama.cpp MIT license and embedded third
party notices remain in their original locations; the source manifest covers
them. This is not a claim that future GPU DLL redistribution has been audited.

## Manual testing and outstanding validation

All compiled/native checks below are **UNRUN** for this code-only snapshot.

1. Review `VENDOR_PATCH.json`, `vendor-observation.patch` and the source manifest.
   Run the Python audit: expect only the nine changes/nine additions listed
   above and no removed originals. Verify both license hashes independently.
2. After a separately granted CPU2 native build slot, run locked/offline wrapper
   tests, including the null-handle FFI test, Send/!Sync assertions and exclusive
   constructor compile-fail doctest. Run the existing inference 15 tests, the
   policy-only five, and strict Clippy. Check unchanged dependency versions and
   no llama path in the no-default inference graph. This can rebuild native
   llama/common even without any GPU feature; do not start it without the slot.
3. In that slot, compile and run sys `tests/gpu_observer_state.cpp` with C++17
   and assertions enabled. It is a standalone synthetic state test without
   llama/ggml linking, GPU or model. Expect rejection of unattached/missing proof,
   duplicate lifecycle, CPU/copy-only, wrong node/backend/context/device,
   stale generation, late error/abort, overflow and cross-context proof reuse;
   then successful clean retries. These tests cannot prove the native scheduler
   hook, real buffer accounting or resource lifetimes.
4. Run `run-native-mocks.ps1`: it compiles both standalone C++17 suites with
   assertions and strict warnings, then executes them without linking llama/ggml.
   The native suite includes the same `gpu_observer_impl.h` used by production;
   only device/buffer/context/scheduler dependencies are explicit test doubles.
   It covers existing callback/userdata preservation, constructor-null/attach
   rejection, post-poison callback returning true, selected-device rejection,
   copies, retries, concurrent independent observers, tied/view/root deduplication,
   host/pinned-host exclusion, partial overlap, missing buffers, view cycles and
   address/byte-count overflow. Rust tests exercise the same `finish_construction`
   ownership helper used in production with drop sentinels for constructor error,
   attach error, success and unwind. No fake pointer is passed to real llama_free.
   These prepared tests are still UNRUN and do not prove actual engine allocator,
   scheduler callback timing, driver behavior or native destructor execution.
   Full MTP/observed-peer/optional MTMD executable negatives remain separate gates;
   their current guards are source-reviewed only. MTMD requires its own build review.
5. Only after review plus a separate GPU build/runtime grant, verify selected
   device placement and completed non-copy computation using the exact pinned
   synthetic workload. Exercise wrong/missing device, insufficient VRAM, every
   decoding/cancellation phase, each embedding/rerank context, clean retry and
   owned-resource cleanup. Record driver/backend/build/model hashes, dependency
   footprint and callback overhead. No native proof is claimed by this snapshot.

## Queued CPU2 commands (do not run before the scheduled slot)

From the repository root in PowerShell, preserving all existing release artifacts:

```powershell
$env:LIBCLANG_PATH = (Resolve-Path native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native).Path
$env:CARGO_BUILD_JOBS = '2'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '2'
$env:RUST_TEST_THREADS = '2'
& ./native/crates/inference/run-native-mocks.ps1
cargo test --locked --offline --manifest-path native/Cargo.toml -p loklm-inference
cargo test --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features
cargo test --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --no-default-features --features common --lib gpu_observation::tests
cargo test --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --no-default-features --features common --doc new_context_observed
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --no-default-features --features common --all-targets -- -D warnings
cargo tree --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features
```

Wrapper tests deliberately disable its defaults and enable only existing `common`:
no incidental OpenMP/GPU feature expansion. They do not run the full upstream
model/backend test suite. Trait assertions are checked while compiling the wrapper
library tests. No `--all-features`, release build, GPU backend or model is included.

Planning estimate: standalone mocks should take under one minute; changed path
packages can force a complete CPU llama/common rebuild, provisionally 5–15 minutes
at two jobs plus checks. This estimate is not a measured build result. Report
progress each minute; stop and report if the native rebuild exceeds 20 minutes
instead of expanding resource use. Native compilation errors may need a separately
communicated repair/retry within the granted window; no dependency upgrades/downloads.
