# Pinned GPU observation extension — code-only review

This is the coordinator-authorized implementation of the observation proposal
in `GPU_POLICY.md`, reviewed at the caller boundary by L01. It is not a GPU
loader or a validated GPU runtime. CPU-native partial validation of source
`c228f05a94418ed90b09d7e9fcc8e45079f4324a` is recorded below. No GPU backend
initialization, model, CUDA/Vulkan compilation or benchmark ran. Historical
application executable artifacts remain unchanged. The separate cached-graph
harness validation of `205f2fa5` is recorded below; it is not GPU validation.
The later loader/device/memory extension and its separate CPU-only validation
are described in `GPU_LOADER.md`. Its updated manifest must not inherit these
earlier test claims or imply GPU runtime acceptance.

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

Current patch changes nine existing files and adds seven code/test files plus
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

Workspace changes include the two local `[patch.crates-io]` mappings, vendor
workspace exclusions (avoid inadvertently running upstream tests in a workspace
test), and removal of registry source/checksum fields for those same two locked
packages. An additional unpublished `observation-tests` workspace member now
includes the actual observation source for unit tests, using only already-pinned
wrapper/sys 0.1.161 and thiserror 2.0.21 dependencies. Its manually added lock
entry does not change existing package versions or feature selections, but needs
the next locked Cargo check. The pre-harness patch lock resolved successfully in
the CPU window. The archive checksums remain in the source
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

The following results apply exactly to source `c228f05a` in the granted CPU2
window on 2026-11-19, before the new harness:

| Check | Result |
| --- | --- |
| Standalone state and shared-implementation native mocks | Both passed; MSVC C++17 `/W4 /WX /Od`, assertions enabled; combined invocation 5.08 s |
| Patched native CPU bridge and default inference | Compiled in 1m50s; 15 tests passed in 0.33 s |
| No-default inference | Five tests passed; Cargo invocation 0.64 s |
| Exclusive observed constructor compile-fail doctest | Passed, one selected / 86 filtered, via `cargo rustdoc`; documentation dependency compilation 1m50s, test 0.08 s |
| Wrapper null/lifecycle/trait unit execution | Not run: excluded dependency cannot be tested with dev-dependencies through workspace Cargo; upstream static_assertions crate not cached |
| Strict Clippy for this native patch | Not run before the coordinator ended the CPU slot |
| Final no-default graph check | Not repeated in this slot; prior pure-policy graph evidence remains separate |

The generated CPU CMake cache explicitly has CUDA, Vulkan, Metal and OpenMP OFF.
Existing upstream warnings observed: deprecated `cc::Tool::env` in sys build.rs
and unconstructed `Module::Mtmd` with MTMD disabled. No warning suppression,
dependency upgrade, download or upstream dev-lock adoption was used. All command
sessions exited and CPU2 was explicitly released before the next Macro window.

Artifact SHA256 values (ignored local artifacts, not shipped application builds):

- `native/artifacts/gpu-observer-mocks/gpu_observer_state.exe`:
  `cd9907be1ea45339c3dab98722a950a8a34a1eba5b8200caf6cc3609166970c8`.
- `native/artifacts/gpu-observer-mocks/gpu_observer_native.exe`:
  `7632bf12f3551a9d825bb4a40a25284874dadee21a19917dfa0a89c54aba49c7`.
- Default inference test executable `loklm_inference-c81c1d2b084497fa.exe`:
  `71548b12a41b7112cf9ce8c1bf7b8b24260933617b50640777fd365e3be0912c`.
- Policy-only test executable `loklm_inference-13fa13689c4989de.exe`:
  `e4f215910b98f76671f837a6bbb611af2cb71eae96bcb1106b12e657fb34a82c`.

The new harness avoids adding the upstream dev-dependencies or admitting their
different lock graph. Compile-time negative trait assertions use ordinary Rust
type-inference ambiguity, not an unavailable macro dependency. It also checks
the actual wrapper context's Send/!Sync contract. The separate follow-up results
below cover this harness; the c228f05a results do not.

## Cached-graph harness validation, 2026-11-19

Tested source is `205f2fa501a1ba22b046db7e13573903a80eeef8`: the prepared
`5a012701` harness plus two explicit `&mut MockContext` closure argument types.
The initial harness compilation reported E0282 in test-only code; those two
annotations fixed it without changing runtime behavior. The regenerated vendor
review diff still contains nine modified originals and nine additions, with no
removed originals. All commands used the application lock, `--locked --offline`,
two Cargo/CMake jobs and two test threads. No upstream dev-lock was adopted.

- `loklm-observation-tests --lib`: **4 passed**, including positive Send and
  negative Sync/Clone/Copy compile assertions, native null-handle FFI, constructor
  error, attach error, success and unwind cleanup ordering. The confirmed cached
  rerun took 0.44 seconds in Cargo and 0.00 seconds in its test runner. These are
  build/test observations, not application performance measurements.
- Strict `--all-targets -- -D warnings` Clippy passed for default inference,
  no-default inference and the harness. The first command rebuilt the CPU native
  bridge and completed in 1m35s; the latter two took 1.78s and 1.61s.
- Wrapper `--lib -- -D warnings` Clippy exited zero, but still emitted the
  upstream disabled-MTMD dead-code warning. An additional invocation with
  `--cap-lints deny` also retained that warning. These excluded-package commands
  are **not evidence of warning-free strict wrapper validation**. The existing
  sys build-script `cc::Tool::env` deprecation also remains. No warning suppression
  or unrelated upstream lint cleanup was introduced.
- Offline dependency inspection confirmed no llama package in no-default
  inference; the wrapper enables only `common`, and sys enables `common,default`
  (its default is common). No GPU, OpenMP or MTMD features were enabled.
- No new runtime/inference tests or native mock rerun was needed for the two
  test-only annotations. Their earlier c228f05a evidence remains separately
  identified above; this follow-up does not relabel those artifacts.

Harness lock SHA256:
`236f7b8bb93a08abe407de189db77e049088ca054fc06cdfdde82016961adc21`.
Compared with c228f05a, the harness preparation added only its own package record
and three edges to already locked dependencies; all existing package records
were unchanged. The current validation did not modify the lock.
Actual included `gpu_observation.rs` SHA256:
`21a8c6c692267f5b913c1168827994302acc998a41519b5ebfd4cb8d611d4d28`.
Harness executable `loklm_observation_tests-a66e54440f20418a.exe` SHA256:
`6993f489896081439d7359b61e5ca7d1f7719838b7657867deb4539955fb82b4`.

All commands exited and CPU2 was explicitly released within the separately
granted ten-minute window. No downloads, GPU/backend initialization, model loads,
native UI, release builds or existing application artifact changes occurred.
Real selected-device placement/execution, complete loader integration, bypass
runtime negatives and callback overhead remain acceptance gates.

## Manual testing

1. Review `VENDOR_PATCH.json`, `vendor-observation.patch` and the source manifest.
   Run the Python audit: expect only the nine changes/eleven additions recorded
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
   The native mocks passed on c228f05a; the Rust lifecycle units passed on 205f2fa5.
   Neither can prove actual engine allocator,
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
cargo test --locked --offline --manifest-path native/Cargo.toml -p loklm-observation-tests --lib
cargo rustdoc --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --lib -- --test --test-args new_context_observed
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-observation-tests --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --lib -- -D warnings
cargo tree --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features
```

The harness dependencies disable defaults and enable only existing `common`.
The selected wrapper inherits `common` from the app graph (confirmed by offline
tree inspection before the successful Rustdoc invocation); Cargo rejects direct
feature flags for that excluded package. No incidental OpenMP/GPU feature expansion
or full upstream model/backend test suite is intended. No `--all-features`, release
build, GPU backend or model is included. Check graph features before future runs.

Planning estimate: standalone mocks should take under one minute; changed path
packages can force a complete CPU llama/common rebuild, provisionally 5–15 minutes
at two jobs plus checks. This estimate is not a measured build result. Report
progress each minute; stop and report if the native rebuild exceeds 20 minutes
instead of expanding resource use. Native compilation errors may need a separately
communicated repair/retry within the granted window; no dependency upgrades/downloads.
