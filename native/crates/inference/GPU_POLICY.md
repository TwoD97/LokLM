# GPU policy preparation — not GPU acceptance

This records the validated pure-policy snapshot. The subsequently authorized
native observation implementation is now separately documented in
`GPU_OBSERVATION.md`, with **partial CPU validation and no GPU execution proof**.
The test results below apply to source `7a2593f`, before that native patch.

The user requires GPU-backed inference without CPU-only fallback, separate
llama.cpp and mistral.rs builds, and a measured footprint-first choice. This
slice implements only pure preflight policy and optional llama dependency
isolation. It does not implement the GPU loader, enumerate devices, reserve
memory, initialize a backend, or prove execution. No runtime observation can
be constructed from its public snapshots.

## Current code boundary

- `gpu_policy::plan(GpuRequest, &[DeviceSnapshot])` uses the compiled backend
  selection and returns an `AdmissionPlan` or typed `GpuAdmissionError`.
- Explicit backend and enumeration-local device identity are required. Missing,
  duplicate, CPU/other devices, unsupported offload, zero layers, unknown or
  inconsistent memory, incomplete budgets, arithmetic overflow and insufficient
  memory fail. The plan preserves the exact requested layers and device.
- Memory totals include model, context, workspace and reserve. These are caller
  profile estimates, not a claim that file size equals required VRAM. A future
  adapter must establish the conservative profile, recheck current availability,
  account concurrent owned loads, allocate successfully and collect observations.
  A plan is neither a reservation nor a race-free guarantee. Integrated GPU
  accounting needs explicit runtime validation before supporting that target.
- `default = ["engine-llama"]` preserves transitional public runtime exports.
  The existing implementation moved unchanged to `src/llama.rs`, apart from
  module paths; it still loads CPU-only and is **forbidden as new GPU acceptance**.
  Root/L01 agreed to change loading atomically with the real observed adapter.
  Neither `load_on_gpu` nor a fake execution report is exposed by this slice.
- `gpu-cuda` and `gpu-vulkan` imply the optional llama dependency and are mutually
  exclusive. Selecting one compiles a backend but DOES NOT make the historical
  zero-layer loader a GPU loader. Do not run its model examples for GPU proof.
- `--no-default-features` exposes policy only and disables the direct llama
  dependency. The historical examples require `engine-llama`. Existing auxiliary
  core dependencies remain; this is not a standalone minimum-footprint crate.
- No mistral.rs implementation/dependency/working feature exists. A future
  separate engine feature must be mutually exclusive with `engine-llama`, use
  `default-features = false` at the desktop edge, and exclude llama through every
  transitive dependency. Verify the package graph and actual artifact; Cargo
  feature unification elsewhere can re-enable an optional dependency.
- Historical CPU embedding identity stays unchanged for unchanged historical
  behavior. Future engine/backend/precision/admission behavior must version the
  numeric runtime fingerprint before accepting or reusing derived vectors.

The runtime operation signatures, checked parsing, bounded private reasoning,
Ticket revocation and original fixtures are preserved. The pure policy has no
Ticket because it performs no I/O or inference; the adapter must check the
Ticket before admission, allocation, each decode, and publication.

## Static toolchain/footprint inventory, 2026-11-19

Read-only filesystem inspection, no compiler invocation or GPU initialization:

| Candidate | Found | Missing/unverified | Distribution boundary |
| --- | --- | --- | --- |
| CUDA | CUDA SDK 13.3.0 manifest, nvcc, CUDA import libraries, VS2022 BuildTools | compiler/driver/device compatibility, architecture flags and build success | Installed `cublas64_13.dll` 51,870,320 B + `cublasLt64_13.dll` 460,301,424 B + `cudart64_13.dll` 551,024 B = 512,722,768 B; candidates, not a measured application package delta |
| Vulkan | System32 `vulkan-1.dll` 1.4.357.0, 1,695,280 B | no `VULKAN_SDK`, default `C:/VulkanSDK`, or PATH `glslc`/`glslangValidator` found; SDK elsewhere not exhaustively searched | System loader size is not total Vulkan application footprint; compiled backend, embedded shader size and driver requirements remain unmeasured |

The pinned sys Vulkan CMake requires `find_package(Vulkan COMPONENTS glslc
REQUIRED)` and `SPIRV-Headers CONFIG REQUIRED`; a loader alone cannot build it.
The pinned sys Windows CUDA build links cudart/cuBLAS/cuBLASLt dynamically (and
the system CUDA driver for VMM). Driver libraries must not be blindly bundled.
Redistribution/license/dependency closure requires review before packaging.
There is no backend winner, installed SDK authorization, or package-size claim.
The [upstream build documentation](https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md)
is background; local pinned sources govern this audit.

## Proposed telemetry patch — not authorized or implemented here

Exact package bases: `llama-cpp-2 = 0.1.161`, archive checksum
`7e5249e590eab4a5015ba35cf078a4548b941e841ef8024310c3a10b2edb7179`,
and `llama-cpp-sys-2 = 0.1.161`, checksum
`e9bea77fde41bbc15a278891cd5edd2ba07c5260d162614b41080ba1f100b39b`.
Both published `.cargo_vcs_info.json` files identify wrapper repository revision
`e7af607ebd5ec2932709ef918c17cca2f9b0fce4`. That is NOT asserted to be a separate
llama.cpp submodule revision. The archive bytes pin the included C++ source.
Local source SHA256 checks:

- `llama.cpp/src/llama-model.cpp`:
  `c29d7f29c3e760f90855755748edc56fcdf62f0628b0c572f06ffb4c377db5f5`.
- `llama.cpp/ggml/src/ggml-backend.cpp`:
  `cdb79f2937aa147084a76f949adc0eb760ad1883e0ccc015bb4e0f599c89bd5f`.

The current `offloaded ... layers` log derives from requested `n_gpu_layers`,
not observed tensor placement. `supports_gpu_offload`, a memory delta or a
device list cannot prove successful model computation. Do not parse these logs
as achieved-offload evidence, or enable general runtime text logging.

Proposed reviewed source copies (NOT edits to the shared Cargo registry):
`native/crates/inference/vendor/llama-cpp-2-0.1.161` and
`native/crates/inference/vendor/llama-cpp-sys-2-0.1.161`. Whole-source licensing
and hashes would accompany a minimal patch. A workspace `[patch.crates-io]`
edge and lock change require a separate coordinator grant; this commit contains
neither. Expected patch boundary, roughly 250–450 lines before tests, not yet a
measured diff:

1. Sys `wrapper_common.h/.cpp`: a versioned counts-only C ABI for allocated
   nonhost model tensor/buffer observations and a context-owned observation
   handle. Use typed C++ internals, no private Rust struct casts. Count actual
   buffer placement on the selected device; distinguish logical tensor bytes
   from unique allocated buffer bytes and avoid double-counting views/tied data.
   Reject unaccountable placement rather than infer a layer count from requests.
2. Existing pinned scheduler mechanisms, without editing ggml: the eval callback
   with `ask=false` runs after graph compute reports success AND after
   `ggml_backend_synchronize(split_backend)`. Obtain the node backend using
   `ggml_backend_sched_get_tensor_backend(ctx->get_sched(), node)` and compare
   its device handle with the explicitly admitted GPU. Initially accept only
   `MUL_MAT`/`MUL_MAT_ID` as non-copy computation, not allocation/transfers/views.
   Select the first eligible operation per decode with `ask=true`, then count
   its post-compute callback. Unknown/fused/unobserved cases fail closed rather
   than claiming support. No tensor contents, node names, prompt text or private
   reasoning are read or logged. Callback synchronization can change scheduling
   and latency; measure the resulting cost in later authorized validation.
3. Wrapper `src/model.rs`, `src/context.rs`, `src/context/params.rs`: safe methods
   for placement and an observed context with RAII-owned callback storage.
   Attach the live context after construction; ignore reservation/constructor
   graphs. Reset each decode attempt; a successful decode must also observe
   selected-GPU non-copy completion before any generated token, embedding or
   ranking result is published. Failed/aborted decode invalidates its evidence.
   No cached proof from another context/request/device is reusable. Drop the
   llama context before its observation handle, including constructor failures.
4. Preserve the existing runtime version, schemas and outputs until the adapter
   is integrated atomically. The eventual additive loader/report must separate
   placement from execution evidence. Loading alone does not imply execution;
   any load-time synthetic preflight must be separately specified and authorized.
   Existing generation, embedding and rerank entry points retain their API.

Proposed public C observation mechanism for review (names are not implemented):

```c
// Counts only. Return false on unknown placement/accounting/overflow.
bool llama_rs_gpu_model_placement(const llama_model *, ggml_backend_dev_t,
                                  llama_rs_gpu_placement_v1 * out);
// Opaque, context-owned state. Allocation failures return null.
llama_rs_gpu_observer * llama_rs_gpu_observer_new(ggml_backend_dev_t);
bool llama_rs_gpu_observer_set_params(llama_rs_gpu_observer *,
                                      llama_context_params *);
bool llama_rs_gpu_observer_attach(llama_rs_gpu_observer *, llama_context *);
bool llama_rs_gpu_observer_begin(llama_rs_gpu_observer *);
bool llama_rs_gpu_observer_finish(llama_rs_gpu_observer *, int decode_status,
                                  llama_rs_gpu_execution_v1 * out);
void llama_rs_gpu_observer_free(llama_rs_gpu_observer *);
```

Placement fields: ABI version, selected-device allocated model buffer bytes,
logical weight tensor bytes, weight tensor count; no asserted achieved layer
count. Execution fields: ABI version, per-context decode generation, completed
selected-device matrix-operation count and valid flag. The bridge stores the
device/context handle internally rather than accepting a device ID in `finish`.
`begin` invalidates old evidence; `finish` accepts only a successful active
decode with a completed qualifying callback. Reject duplicate begin/finish,
unattached handles, wrong-device callbacks and overflow. Exceptions must not
cross the C ABI. No context address is serialized or logged.

Proposed safe Rust entry points, gated by the reviewed observation feature:
`LlamaModel::gpu_placement(device) -> Result<GpuPlacement, ...>` and
`LlamaModel::new_context_observed(backend, params, device)
-> Result<LlamaContext, ...>`. An observed context owns its observer and enforces
begin/decode/finish internally; a read-only accessor returns only its latest
successful `GpuExecution`. Existing `decode` retains its signature and reports
missing evidence as an error. The wrapper must not expose a public function
that marks an arbitrary decode status as verified. Nonobserved contexts stay
unchanged for compatibility but cannot enter the new LokLM GPU adapter.

These signatures and lifecycle require review before applying the patch. No
vendor copy, new native ABI, or runtime adapter was added in this pure slice.

## Validation and manual testing

Validated source `7a2593fb15b43ebf65e33de8a5adb9b0a4a1b041` on Windows in the
coordinator-granted CPU2 window, 2026-11-19. All Cargo commands used `--locked
--offline`, `-p loklm-inference` and `--manifest-path native/Cargo.toml`:

- Default `cargo test`: **15 passed**, including the 10 existing runtime/reference
  tests; incremental compile 7.18 s, test execution 0.30 s.
- `cargo test --no-default-features`: **5 passed**, incremental compile 1.31 s.
- `cargo clippy --all-targets -- -D warnings`: passed, 1.97 s.
- The same strict Clippy with `--no-default-features`: passed, 0.72 s.
- Offline `cargo tree` confirmed no `llama-cpp-2`/`llama-cpp-sys-2` in the
  no-default graph; the default graph contains exactly version 0.1.161 of both.
- Lockfile unchanged; no source correction needed. The moved runtime was also
  compared textually to its prior committed source: only two explicit module-path
  attributes changed. Parent paths in its two child modules were adjusted.

Times describe this incremental check, not a performance benchmark. No GPU
backend compilation, device initialization, model load, native UI, download or
`--all-features` build ran. CPU slot was explicitly released after all commands
exited. GPU execution, telemetry and real negative acceptance remain UNRUN.
Five pure test groups cover both backend plans, exact
fit, wrong/missing/duplicate devices, CPU rejection, unsupported/zero offload,
memory unknown/inconsistency/shortage, arithmetic overflow, inventory limits,
complete budget components and clean retry after rejection.

1. In a coordinated CPU-only build window, run locked inference tests and strict all-target
   Clippy both with default features and `--no-default-features`. Expect existing
   reference tests plus policy tests with defaults, and policy-only tests without
   them. No test may initialize a GPU or load a model.
2. Inspect `cargo tree --locked --offline -p loklm-inference --no-default-features`:
   no llama wrapper/sys dependency should appear. Inspect the default graph to
   confirm exactly the pinned runtime. Keep the lock unchanged unless explicitly
   coordinated. Graph checks for CUDA/Vulkan must not be confused with builds.
3. Review simultaneous GPU feature rejection. Do not launch a combined-feature
   Cargo check before a native build grant: Cargo can compile dependencies before
   reaching the library compile error. An `--all-features` check is intentionally
   unsuitable for mutually exclusive backend builds.
4. Before telemetry integration, add native/mock tests for CPU/copy-only/wrong
   device, missing callback, duplicate/stale observation, failure after observed
   work, constructor/drop paths and per-decode reset. None may manufacture a
   successful runtime report from public policy snapshots.
5. Only in a separately granted real GPU slot, test unavailable/hidden GPU,
   insufficient VRAM, wrong backend and successful retry; then synthetic DE/EN
   generation, checked output, embedding and reranking. Assert observed non-copy
   GPU completion for each decode context/request before publication, cancellation
   and lock in each classified phase, no zero-layer retry, exact model/build pins,
   owned-resource cleanup and unchanged citation/source behavior. This remains
   pending; pure tests cannot replace it.
