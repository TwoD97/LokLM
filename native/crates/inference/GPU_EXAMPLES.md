# Explicit GPU example reporting

Current result: [CUDA attempt 5 compiled](CUDA_BUILD_20261121.md) and [actual device/model checks passed](GPU_RUNTIME_20261121.md) at source `6f7b2493`, covering ordinary/checked Qwen generation, both embedders and reranking. Desktop CUDA acceptance, full runtime DLL provenance and performance remain open. Historical results below retain their original scope.

## Current source follow-up: explicit Qwen3 embedding mode

`synthetic embedding-qwen <explicit-pinned-GGUF> <registry-index> <layers>`
now selects `ModelKind::Qwen3Embedding`. The existing `embedding` mode remains
BGE-M3. Both modes check passage/query dimensions, finite values and unit norm;
the Qwen mode also executes the distinct code-query instruction and verifies
that document/code fingerprints differ. Output identifies the mode and model
hash. These numerical checks do not establish retrieval quality.

Current `examples/synthetic.rs` SHA256 is
`9741433c09dc0bb04c364ef1404163e8a3f376f0310c17206afd8309d2e78753`.
Formatting and whitespace checks pass. Root separately ran the locked/offline
`cargo check` and `cargo clippy -- -D warnings` commands with `--example synthetic`
and two jobs: both exited zero (3.93 s and 0.91 s Cargo times). These used the
existing common-only target and reviewed libclang path. Existing upstream
`cc::Tool::env` and unused `Mtmd` warnings remain; strict owned-example checking
does not claim a warning-free vendor build. No executable or model was run.
No engine, dependency, lock or application source changed. CUDA compilation and
real embedding output remain unverified for this follow-up. Historical compiler
results and hashes below retain their original scope.

### Manual testing for the follow-up

1. Run the existing locked/offline example check and strict example Clippy
   commands below with `--example synthetic` against this source. Record its
   new source hash separately from the historical CUDA attempts.
2. After a successful CUDA build and explicit real device selection, invoke
   `embedding` with the existing pinned BGE-M3 model and `embedding-qwen` with
   the existing pinned Qwen3 embedding model, sequentially. Expect 1024 finite,
   normalized values per operation and an explicit matching model hash.
3. For Qwen, expect a non-null `code_query` report with its own normalized vector
   and a fingerprint different from the document profile. BGE reports null for
   that Qwen-only check. Do not accept one model's result as proof for the other.
4. Wrong model hashes, missing backend, invalid device or inadequate admission
   must fail through the existing loader without CPU fallback. No model is
   downloaded or chosen automatically by this example.

## Historical validated reporting snapshot

Correction on top of `f2028a52`, 2026-11-21. No engine, wrapper,
dependency, Cargo manifest or lock change. Cached default/common CPU-graph
compilation and strict example Clippy passed; CUDA compilation and all device
query/model runtime acceptance remain open.

Bounded validation used process-local `CARGO_BUILD_JOBS=2` and
`LIBCLANG_PATH=C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native`.
From the worktree root, both commands exited zero:

```text
cargo check --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --examples -j2
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --examples -j2 -- -D warnings
```

Cargo reported 9.52 seconds and 1.06 seconds respectively. No source fixes were
needed. Existing dependency warnings for deprecated `cc::Tool::env` and unused
`Mtmd` remain: strict owned-example validation does not establish a warning-free
vendored wrapper. Commands exited and the CPU2 slot was released before this
record was written. No executable/backend/model was started.

Validated source SHA256 values:

| File | SHA256 |
| --- | --- |
| examples/checked.rs | `95a7c095de7700052e7524e9e0f03e9ad3f656c7fa23ad8c5e90bba3936cf27a` |
| examples/synthetic.rs | `7f17defdffc59a27a51c5b322dbb847758f64d2505a1822b446f625a181e8bf8` |
| examples/gpu_inventory.rs | `848179e02ec4845cbe2c2637eead9bfe7961b4ffdb063565391b612e8550e504` |
| native/Cargo.lock (unchanged) | `236f7b8bb93a08abe407de189db77e049088ca054fc06cdfdde82016961adc21` |

## CUDA compile-only attempt, stopped without acceptance

Root subsequently granted a 15-minute, CPU2 compile-only window alongside its
separate HF evaluation. The new target was
`native/target-cuda-sm120-20261121`; previous CPU artifacts were not reused as
CUDA evidence or replaced. The supervisor is
`native/artifacts/cuda_compile_20261121.py`. It checks the exact HEAD and source
hashes above, polls host free memory every five seconds, and terminates only its
owned command tree below 6 GiB or at its deadline. No built executable is run.

Three preserved attempt directories under `native/artifacts` record:

1. `cuda-compile-20261121`: launcher quoting failed before Cargo, exit 1 after
   5.01 seconds; target remained absent. The launcher was corrected to a task-owned
   `.cmd` file without source changes.
2. `cuda-compile-20261121-attempt2`: Cargo exited 101 after 55.03 seconds at CMake
   configuration. Pinned `cmake` 0.1.58 emits `-Thost=x64`, conflicting with the
   forwarded `CMAKE_GENERATOR_TOOLSET=v143,cuda=13.3`. The actual command carried
   CUDA=ON, NCCL/OpenMP=OFF, `120a-real`, explicit CUDA 13.3 nvcc, and the FILE CRT
   forced header, but configuration failed. No CMake cache remained.
3. `cuda-compile-20261121-attempt3`: the environment-only correction set the
   generator toolset to `host=x64`, retaining explicit CUDA 13.3 compiler/path,
   `120a-real`, NVCC threads 1 and build jobs 2. VS has only CUDA 13.3 integration
   props. The retry limit was reduced to 600 seconds. After 10.14 seconds the
   memory guard observed 6,317,486,080 free bytes (5.88 GiB), below its 6 GiB floor,
   and stopped owned PID 33512 and descendants. `taskkill /T /F` exited 0, the
   parent was awaited and absent on the subsequent read-only check. No completed
   native cache/build/link result exists.

Each directory preserves `build.log` and `status.json`; attempts 2 and 3 also
retain the exact launcher. Final checked/synthetic/inventory and lock hashes
match the table. No engine, wrapper, dependency or lock fix occurred. Partial
target outputs remain untracked and preserved; no cleanup was attempted. CPU2
was released immediately after the memory stop. **CUDA compilation, linking,
actual v143/CUDA/architecture/CRT command verification and all GPU execution
remain unaccepted.** Resume requires a separately scheduled memory-safe window;
do not treat the environment correction as successful CUDA configuration.

### Exclusive attempt 4: configuration passes, time bound reached

After the root-owned HF jobs exited, root granted a new exclusive 900-second
compile window. `cuda-compile-20261121-attempt4` resumed the same target with
the reviewed `host=x64` correction and otherwise identical sources/flags.
The owned command PID was 34780 (tool session 50762). At 900.329 seconds the
supervisor stopped its tree for `deadline_900_seconds`; tree termination returned
0 and the awaited parent was absent on the subsequent read-only process check.
Minimum free RAM was 18,989,170,688 bytes (17.69 GiB); the memory floor did not
trigger. CPU2 was released immediately. There was no retry or runtime launch.

This attempt produced a native CMake cache and 131 partial native object files.
`generated-evidence.json` records hashes of the actual generated CUDA project and
compiler logs: v143, CUDA 13.3 integration, `compute_120a`/`sm_120a`, NVCC threads
1 and MultiThreadedDLL are present in the generated project. The actual four
non-compiler-ID CL command logs all include the FILE CRT forced header; the cache
has CUDA=ON, NCCL/OpenMP=OFF and `120a-real`. These are configuration/partial
compilation observations, not successful linking. CUDA tracking logs are retained,
but no completed CUDA build, final wrapper object-directive/replay gate, linked
example hashes, dependency inspection or GPU execution is accepted. All final
source and lock hashes still match the table. A separately granted continuation
can reuse this partial target; it must not run the earlier new-target/no-cache
assertions blindly or discard preserved evidence.

`checked` previously printed a false hard-coded zero GPU-layer count while using
the explicit GPU loader. Both `checked` and every runtime `synthetic` branch now
report `gpu_layers.requested`, `gpu_layers.achieved=null` and
`full_offload_proven=false`. The request is not relabeled an observed layer count.
They emit the actual model's `capability_report` load snapshot and observed device
name. Its weight-buffer/region counts and memory-admission policy are distinct
from per-request execution proof. The checked example captures this immutable
snapshot while its Ticket is valid, before intentional cancellation/lock tests.
It does not pretend that the captured snapshot is fresh after revocation.

`gpu_inventory` is a new automatically discovered Cargo example using only the
public `enumerate_gpu_devices(&Ticket)` API after the separately authorized
discovery follow-up below. With `--allow-device-query`, that adapter API initializes
its shared backend, reads registered devices, and binds each matching GPU through
`RegisteredGpu::bind` plus a fresh `current()` memory/identity check. Its index is
the ggml registry index, not an OS or CUDA ordinal. It neither chooses a device
for the caller nor opens a model. No matching backend/GPU is an error; CPU is
never offered as fallback. No-default/common-only builds fail before backend
initialization. Invoking without the explicit flag also fails before querying.
Backend initialization itself can allocate resources; this is not a no-GPU test.

In the separately approved CUDA build, add `--example gpu_inventory` alongside
the existing examples. There are no new dependency/features required. At the
later exclusive GPU gate, run:

```text
gpu_inventory.exe --allow-device-query
synthetic.exe generation EXPLICIT_PINNED_GGUF GGML_REGISTRY_INDEX POSITIVE_LAYERS
checked.exe generate EXPLICIT_PINNED_GGUF GGML_REGISTRY_INDEX POSITIVE_LAYERS
```

The inventory executable must come from the same reviewed backend build. Verify
the named physical device and select its recorded registry index explicitly.
Free memory is an observation, not a reservation. The loader revalidates it.
Neither inventory nor load snapshots establish successful inference; generation,
checked output, embedding and reranking must each return through their existing
fresh observed-decode gate. Qwen3 embedding still lacks an explicit synthetic
example mode and remains a separate reporting/acceptance gap.

## Public discovery follow-up: cached CPU validation passed

After attempt 4 stopped, root separately authorized the narrow public API:

```text
loklm_inference::enumerate_gpu_devices(&Ticket) -> loklm_core::Result<Vec<GpuDeviceInfo>>
```

`GpuDeviceInfo` is available with no-default features. Private fields expose typed
`id()` (existing `DeviceId`: backend plus ggml registry ordinal), `name()`,
`description()`, `hardware_id()`, `integrated()`, `free_bytes()` and
`total_bytes()` getters. Callers do not need the llama wrapper dependency. These
observations are neither a persisted selection nor a memory reservation or
execution proof. `Model::load_on_gpu` still independently validates its explicit
request; no loading or operation semantics changed.

The implementation uses the existing shared `backend()` and cancellable
`GPU_GATE`. Engine/backend/platform preflight and an initial Ticket check occur
before initialization; further checks follow gate acquisition, native
initialization/enumeration/bind/current, every item and final publication. Native
errors become fixed messages. It rejects registries over 64 entries, indices
outside that bound, empty names, control characters, inconsistent memory and
UTF8 byte lengths above 128/512/256 for name/description/hardware ID. It does not
truncate or silently substitute fields. An empty hardware ID is legitimate.

The existing wrapper eagerly allocates the registry list and native strings
before adapter validation. Therefore these are published-snapshot bounds, not a
claim of bounded native allocation or cancellation inside native enumeration.
The returned list includes only GPUs matching the compiled backend, and an empty
matching list is an error. No CPU or cloud fallback is added. The side-effect-free
`build_capabilities()` remains unchanged.

Owned source: new `src/gpu_devices.rs`; module/export edges in `src/lib.rs` and
`src/llama.rs`; discovery function only in `src/llama_gpu.rs`; inventory example
now calls this API. Five pure tests cover registry-index/memory mapping, bounded
metadata, unavailable engine/backend/platform, revoked Ticket and no-backend
refusal (the latter is compiled only for no-GPU builds). Direct rustfmt and Git
whitespace checks passed. A separately granted cached CPU2 window then passed
31 default tests (8.45 seconds compilation, 0.32 seconds test execution), 11
no-default tests (2.55 seconds compilation), and strict all-target Clippy default
(2.33 seconds) and no-default (0.93 seconds). No source repairs were needed.
Existing upstream `cc::Tool::env`/`Mtmd` warnings remain outside the owned strict
crate checks. Exact commands, with the earlier process-local libclang/jobs setup:

```text
cargo test --offline --locked --manifest-path native/Cargo.toml -p loklm-inference -j2
cargo test --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --no-default-features -j2
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --all-targets -j2 -- -D warnings
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --all-targets -j2 -- -D warnings
cargo build --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --example gpu_inventory -j2
native/target/debug/examples/gpu_inventory.exe
```

The last default/common-only build took 1.44 seconds. Executing it without a flag
returned the required exit 1 and explicit-query refusal before backend
initialization; executable SHA256 is
`4007ee9fcc01e22ba5d1bc84e92ff84ab700185c08f1a9f83a788cf497a21550`.
No flagged inventory, CUDA build, model or device query ran in this window.
All commands exited and CPU2 was released before this evidence update.

Validated source SHA256:

| File | SHA256 |
| --- | --- |
| src/gpu_devices.rs | `1f5cbbe3662c0c1c6e228b88064f033f63e1578cf1cae3a794fb5f6af3f8025b` |
| src/lib.rs | `69729d3acd7ce75262cb98d1b39a84ee906c2a7c028b3c204a66939e99621552` |
| src/llama.rs | `4e1fff3a5a5d43d2a06605f77d1990825d381d9472199a77deff9a41751fa9ae` |
| src/llama_gpu.rs | `f6c08a8ab2c79e6153df68d8da53a2c414319b26c6dee0a71d748b23945f817b` |
| examples/gpu_inventory.rs | `25c88baa2e57c63a72f9457d1e514e7c0e51355171ca3ead2ded8da5a06932a1` |

Earlier example checks and CUDA attempt 4 belong to their old exact source
hashes. New CUDA compilation/linking and real discovery remain open gates;
the prior partial CUDA artifacts do not validate the new API. No engine/wrapper,
dependencies, manifests or lock changed; lock hash remains the earlier table's
`236f7b8b...` value.

Manual testing for discovery

1. In the scheduled CPU window, run the pure default/no-default tests and Clippy;
   no device enumeration is expected from the no-backend/revoked test cases.
2. After CUDA compile and a separate device-query grant, invoke inventory without
   its switch and expect refusal. With the switch, require only matching real
   GPU snapshots, bounded metadata and explicit registry IDs, with no model load.
3. Desktop integration must use its current workspace Ticket, discard late
   results on lock/navigation and select an observed ID explicitly. Re-enumerate
   after restart rather than treating a registry ordinal as persistent hardware.
4. Verify that loading still independently rebinds/checks the selected device;
   discovery free-memory values must never be treated as a reservation.

Manual testing

1. Compile the examples only in the scheduled CUDA build window; inspect the
   source/lock/artifact hashes. Static formatting is not compilation evidence.
2. Run inventory without its flag and expect refusal without backend querying.
   Common-only/no-engine variants also refuse before device initialization.
3. Under the later GPU grant, run flagged inventory. Require a real registered
   GPU/backend/identity and explicit index; model_loaded must remain false and
   execution_proof not_observed. Do not infer successful allocation from free RAM.
4. Run the existing pinned synthetic/checked model cases sequentially. Require
   requested layer count to match the CLI, achieved=null, and actual loaded
   placement/capability fields. Do not claim full offload from these fields.
5. Preserve cancellation/lock outcomes and their latency; the retained load
   snapshot must not be presented as a post-revocation current capability query.
