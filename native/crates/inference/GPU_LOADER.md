# Explicit GPU loader — CPU-validated implementation snapshot

This inference-only slice implements the coordinator/L01-approved additive API.
Source `53b2216835600475fd478620d7e73edd8ae97714` passed the bounded CPU validation
recorded below. **No GPU backend build, initialization, model execution, benchmark
or desktop integration has occurred.** Earlier observation evidence in
`GPU_OBSERVATION.md` still applies only to its named commits. The excluded-wrapper
warning-free strict-Clippy gate remains open.

## Caller contract and integration

```rust
GpuLoadRequest { device: gpu_policy::DeviceId, requested_layers: u32 }
Model::load_on_gpu(path, kind, request, &ticket) -> core::Result<Model>
Model::gpu_load_report(&self) -> &GpuLoadReport
```

The request takes no caller-supplied memory estimate. `DeviceId.ordinal` means
the **ggml registry index**, not an OS/CUDA ordinal or a persistent identifier.
The request's backend must match the one compiled into the binary. The native
registration must actually report exactly `CUDA` or `Vulkan` as requested and
GPU/IGPU device type. Captured device and backend handles are private, borrow the
backend lifetime and are checked against the registry on subsequent observations.
Name, description, hardware ID when available, type and total capacity are also
checked. Pure public inventory snapshots do not construct this binding or proof.

`gpu_load_report()` describes admission and **loaded weight placement only**:
request, registered backend/device name, padded load-profile budget, unique
allocated weight-buffer bytes, logical weight bytes/regions, numeric identity.
It does not say that any subsequent operation completed on the GPU, that all
layers were offloaded, or what utilization/driver peak memory was achieved.

`load(path, kind, ticket)` retains its signature but returns an explicit
GPU-selection-required error before opening a file or initializing a backend.
This is intentional; the desktop owner must transition loading and runtime build
features atomically in a separately reviewed integration. Default `engine-llama`
only exposes the API; it cannot load a model without an explicit GPU backend.
No-default still excludes llama, and CUDA/Vulkan remain mutually exclusive.
This slice adds no mistral support, dependencies, features or lock upgrades.

`generate`, `generate_checked`, `embed`, `rerank` and `embedding_fingerprint`
retain their signatures. Checked schema/packing, bounded128, combined token
budget, strict EOG, normalization, reranker sigmoid and provisional ordinary
streaming contract remain in place. No private-thought text callback, logging or
persistence is added. The raw context is private and only read-only access is
available to inference code; all computation goes through guarded decode.

## File, device and memory admission

The Windows model path is canonicalized and its file is held open with read-only
sharing through hashing, simulation, loading, requests and final model destruction.
This preserves the original file-write/delete guard and pinned SHA check. It does
not prove protection against an adversarial ancestor-directory/reparse rebinding
when native code reopens the pathname. Treat such rebinding as an outstanding
security gate, not a verified immutable-path property. A same-handle FILE loader
would require a separate CRT/handle ownership review. Non-Windows model loading
explicitly rejects until an equivalent immutable-file guard is reviewed. This
restriction is limited to this desktop adapter; it does not modify the separate
headless HTTP provider. Vocabulary-only historical fixtures remain metadata-only.

The pinned upstream memory-fit mechanism is used without calling its global
logger-changing fit helper:

- `common/fit.cpp:57–76` sets `no_alloc=true`, `load_mode=NONE`, creates a context
  and reads `llama_get_memory_breakdown`.
- `src/llama-context.cpp:3487–3510` distinguishes no-alloc expected graph-buffer
  sizes from actual scheduler-buffer sizes. `src/llama-ext.h` defines the counts.
- The new counts-only C ABI aggregates selected nonhost GPU and host/pinned-host
  model/context/compute bytes separately. Unknown/nonselected nonhost buffers,
  null identities, category or total overflow fail. Output is zeroed on failure.
- Native model state supplies `Estimate` versus `OwnedBuffers`; no caller can
  relabel simulation as owned memory. Neither tag means total driver peak or
  execution proof. Dry model/context creation performs graph planning but no
  encode/decode; host bookkeeping and backend initialization can still allocate.

Original context profiles are shared between simulation and actual construction:
4096-token embedding (mean BGE / last Qwen), 1024-token rank, 32-token generation
microbatch and the exact requested generation window up to 8192. F16 KV, disabled
flash attention and enabled KQV/op offload are explicitly pinned for this new
numeric policy. Generation load admission simulates the maximum supported window;
a different requested window gets its own no-allocation simulation, not an assumed
monotonic scratch estimate. At most 32 estimate records are cached per loaded
model; additional profiles are re-simulated. No document or token content is cached
there. No automatic smaller-window/layer retry occurs.

Each estimated category is padded by max(25%, 64 MiB), plus 512 MiB GPU reserve
and 768 MiB host reserve. These are **policy safety margins**, not empirically
validated hardware requirements. Zero native model or selected-device compute
estimates are rejected; zero KV for a legitimate encoder is allowed. Arithmetic
overflow and unknown host/device free memory fail closed. Fresh admission follows
simulation immediately before real load; actual weight placement and remaining
context headroom must pass afterward. Each request rechecks free memory before
context allocation and compares owned selected/host counts against its exact
profile after construction and before/after every decode and publication.

Allocation failure still can occur, especially when other applications consume
VRAM concurrently. Every such failure returns an error and releases owned state;
there is no zero-layer, implicit-device or CPU-only retry. CUDA is only the first
available-toolchain development candidate, not a measured footprint winner.

## Ownership, execution and cancellation

Each model is behind a mutex held for the complete context lifetime. A separate
adapter-local gate serializes this adapter's loads/requests across models to
limit simultaneous admission races. Neither gate controls other applications or
reserves VRAM. Both use `try_lock` with 5 ms sleeps and Ticket checks before and
after acquisition. The streaming sink must not synchronously reenter any operation
holding these model/runtime gates; it retains provisional-output responsibility.

The observed context exclusively borrows the model; samplers/templates/tokenization
are prepared before that loan, and subsequent vocabulary reads use context.vocab.
Every prefill chunk, private token, forced closer, constrained/ordinary token,
embedding batch and rerank candidate uses observed decode. Each successful decode
must yield exactly the next context-local generation with at least one synchronized
non-copy selected-device matrix completion. Missing/wrong/stale proof fails.
The adapter synchronizes remaining graph work before post-decode accounting.
No proof is fabricated from requested layers, allocations, logs or the load report.

Ticket checks surround waiting/native boundaries and precede sampling, output
callbacks and final publication. Progress callbacks can stop model loading;
revocation wins over a concurrent native error and successful owned return values
are dropped. Running GPU kernels are **not preempted** by these checks: cancellation
latency includes the current bounded native batch/synchronization. RAII frees the
context (including synchronization) before observer, mutex and model/file guard.
No global logger behavior is copied from upstream fit.cpp. Existing backend log
suppression remains as before.

## Runtime/index identity

`RUNTIME_ID` changes from the historical CPU ID to
`llama-cpp-2-0.1.161-explicit-gpu-observed-v2`. Embedding identity also includes the
actual backend/device description/hardware ID, requested offload policy, F16 KV,
flash/offload settings, observation and estimate-profile versions. Transient free
VRAM and load-placement counts do not enter the identity. Model SHA, dimensionality,
normalization and query-instruction identity remain inherited from core.
Historical embeddings must not be silently reused; desktop owns explicit reindex
handling. Nothing rewrites an existing index in this slice. Driver/build versions
must be recorded in future GPU evidence; cross-driver bit identity is not claimed.

## Validation and remaining gates

CPU-tested negative coverage: exact layer conversion, missing/overflowing
estimates, zero encoder KV, stale/skipped execution generation, implicit-load
rejection before filesystem/backend access, exact numeric context profiles,
cancellable model acquisition, revoked native result precedence/cleanup, null or
foreign registered handles, pinned-host classification, dry/owned tags, unknown
buffer types, accounting overflow and clean retry. The C++ memory suite includes
the same production header with explicitly mocked native dependencies; it does
not prove driver/accounting ABI behavior. An added compile-fail example checks
backend lifetime against a captured device binding.

The registered-device token implementation is larger than the initial ~80-line
estimate because it includes explicit lifecycle docs, safe string/memory guards,
fresh identity checks and negative tests. Review generated `VENDOR_PATCH.json` and
`vendor-observation.patch` for exact scope. No upstream engine sources are edited.

Pending: source/caller review; separately scheduled CUDA compile; exact GPU/model evidence for every
operation and failure path; cancellation duration and leaks; callback/device
query/synchronization overhead; concurrent external-pressure behavior; Windows
packaging/license footprint; actual desktop UI integration. There is **no GPU
acceptance or performance claim** in this snapshot.

### CPU validation evidence, 2026-11-19

The approved window began 21:43:47 UTC and was explicitly released 21:45:07 UTC.
All commands exited, with no Cargo/rustc/cl/cmake remaining at release. Exact
source `53b22168` required **no compiler or lint repairs**. Existing cached
application dependencies, process-local LIBCLANG_PATH to the existing 18.1.1
library, and at most two Cargo/CMake jobs and test threads were used throughout.
All Cargo commands used `--locked --offline --manifest-path native/Cargo.toml`.

| Check | Result |
| --- | --- |
| `run-native-mocks.ps1`, MSVC C++17 `/W4 /WX /Od`, assertions | state, observer and memory suites passed |
| `cargo test -p loklm-inference` | 22 passed; Cargo 13.13 s, tests 0.33 s |
| `cargo test -p loklm-inference --no-default-features` | 5 passed |
| `cargo test -p loklm-observation-tests --lib` | 5 passed |
| `cargo rustdoc -p llama-cpp-2 --lib -- --test --test-args RegisteredGpu` | 1 compile-fail lifetime test passed, 87 filtered |
| Same Rustdoc command, filter `new_context_observed` | 1 exclusive-loan compile-fail test passed, 87 filtered |
| `cargo clippy -p loklm-inference --all-targets -- -D warnings` | passed |
| Same Clippy with `--no-default-features` | passed |
| `cargo clippy -p loklm-observation-tests --all-targets -- -D warnings` | passed |
| Offline trees | no-default excludes llama; wrapper `common`, sys `common,default` only |

The two previously recorded dependency warnings (`cc::Tool::env`, disabled MTMD
variant) remain. Strict checks apply to the selected inference/harness targets,
not warning-free upstream dependency validation. No CUDA/Vulkan/Metal/OpenMP/MTMD
features were enabled. No real GGUF or personal data was accessed. Durations
describe cached validation builds, not application startup or GPU performance.

Application lock SHA256 remains
`236f7b8bb93a08abe407de189db77e049088ca054fc06cdfdde82016961adc21`.
Current ignored test artifacts reuse build paths; historical artifact hashes in
earlier reports remain historical and must not be attributed to these new files.

| Artifact basename | SHA256 |
| --- | --- |
| `gpu_observer_state.exe` | `4a90356d8cb2c89fda7dadee28c2c04bed381254fefaa3a092511663d28627ac` |
| `gpu_observer_native.exe` | `d20e755450ed54b4169e57c38abba15ee0a7d9a40db6aa703d88052bf1074be4` |
| `gpu_memory_native.exe` | `a3812254d49e61f03293689cd771c556975252e8a0dd6773cbdf7c51dfa2f164` |
| `loklm_inference-c81c1d2b084497fa.exe` | `5995bdd16410defb8abbbbcd1297a2b19b437b1dd7131d87497b14aef1ceba93` |
| `loklm_inference-13fa13689c4989de.exe` | `6336cd2ebda43665b2f92e981d12cb7f7ac39653210341d25921e049f5dd424b` |
| `loklm_observation_tests-a66e54440f20418a.exe` | `518dcb35fc5ab63d7867febbfd4f0113ac1a9bf5dfe1a393812867768cf282fc` |

## Manual testing

1. In a separately granted CPU2 slot, use the existing LIBCLANG_PATH and cached
   application lock. Run inference/default and no-default tests, the observation
   harness, strict all-target Clippy, compile-fail docs and `run-native-mocks.ps1`.
   Expect the new negatives plus existing fixtures to pass. Run no CUDA/Vulkan
   feature in this step; record wrapper warning limits explicitly.
2. Inspect the dependency graph: no-default excludes llama, and exactly one
   selected GPU build feature is enabled in later GPU builds. With no GPU feature,
   `load_on_gpu` must fail before backend initialization. `Model::load` must always
   return the explicit-selection error, including with a nonexistent model path.
3. After a separate CUDA build/model slot, use a synthetic test session and the
   explicitly pinned existing GGUF path. Run the synthetic example with mode,
   path, **ggml registry index** and exact positive layer count. Check SHA, registered
   identity, actual load placement, operation completion and separately reported
   selected/host accounting. Never treat layer count or load report as execution.
4. Run checked generate with the same explicit path/index/layers and DE/EN fixtures.
   Test every prefill/private/forced-closer/final phase, strict EOG and invalid
   schema/citation behavior. Confirm no private text reaches callbacks or reports.
   Run both embedders and every rerank candidate; compare correct normalization,
   relevance and original source mapping with separately identified CPU evidence.
5. Exercise revoked/queued requests, missing device/backend, bad SHA, zero/overflow
   layers, insufficient VRAM, failed allocations, missing/wrong/stale proof and
   cancellation during native work. Expect no published stale output or fallback;
   verify owned contexts/models close and other jobs remain untouched. Record
   failure/cancellation latency; do not infer kernel preemption.
6. Have the desktop owner integrate explicit GPU selection/build features and the
   new index identity together, preserving data and reindex cancellation. Run actual
   import-to-cited-answer/source opening and lock/reopen workflows before claiming
   release acceptance. Keep existing installed application/data unchanged.
