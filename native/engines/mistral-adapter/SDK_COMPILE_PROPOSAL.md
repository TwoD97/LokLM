# Next SDK compiler-only window: conditional proposal, not executed

The regex compatibility slice is complete with the limited results in
compat/OBSERVATION_RESULTS.md. Both strict fidelity failures remain open.
This proposal does not authorize any compilation, dependency/source fetch,
backend initialization or model operation. It requires a separate coordinator
grant and satisfaction of the preflight gates below.

The subsequently granted read-only toolchain/cache preflight is recorded in
CUTLASS_SOURCE_PLAN.md. Versions are available through the existing VS2022 x64
environment; missing CUTLASS source/cache preparation is still ungranted. Offline
metadata enumerated 641 selected package identities and 65 build entrypoints,
without compiling them. No compiler/backend permission follows from preflight.

## Source-discovered build requirements

Pinned mistral revision is `fb4cdc3730dc64b366724e7637a205a8b7747499`; main lock
remains `afa542061d1c748ef57ce34e592a8d812ee4f977e078f872c13fb4aaaa8ba4dd`.
Rust/Cargo 1.95.0 meet its declared MSRV. The optional SDK is still uncompiled.
`cargo check` executes dependency build scripts, including native CUDA compilation.
It is substantially more expensive than the 13-test policy gate.

Read-only lookup initially found nvcc but not cl in the ordinary shell. The later
process-local VS2022 x64 preflight confirms nvcc 13.3.33 and cl 19.44.35227, with
link/lib 14.44.35227. These help/version results do not prove CUDA/MSVC compile
compatibility. The pinned quant build's supported-toolkit list includes 13.3,
and MSVC paths add `/Zc:preprocessor`.

The pinned [quant build script](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-quant/build.rs)
unconditionally attaches NVIDIA CUTLASS revision
`7127592069c2fe01b041e174ba4345ef9b279671` for CUDA. This is a build-script git
source outside Cargo.lock's two approved git repositories. cudaforge 0.1.6's
`src/dependency.rs` directly runs git clone/fetch if its include directory and
exact HEAD do not match. **Cargo `--offline` alone does not prevent that fetch.**
The documented `~/.cudaforge/git/checkouts/cutlass-7127592069c2fe01` location is
absent. Later preflight found CUDAFORGE_HOME/HOME/CARGO_HOME all unset, making the
actual fallback a future OUT_DIR/git_cache; CUTLASS_SOURCE_PLAN.md proposes an
explicit task-local CUDAFORGE_HOME and bounded source/license verification. Do not begin
the CUDA command until the exact cache is reviewed or a separate bounded
source-only preparation grant covers this newly identified source. No CUTLASS
fetch or checkout has been performed by this worker.

Other conditional native sources exist (NVFP4 CUTLASS, DeepGEMM and Linux SM90
FlashInfer). The proposed explicit MSVC/SM80 compiler gate avoids those target
branches; it does not establish compatibility for another deployment GPU. A
different architecture requires reevaluating the pinned build-script branches
and source requirements first. The [core build script](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/build.rs)
and locked candle-kernels 0.11.1 also compile native kernels.

cudaforge 0.1.6's `src/parallel.rs` defaults to half the available threads and
can pass `--threads=2` to nvcc for matching filenames. It honors
`CUDAFORGE_THREADS` before `RAYON_NUM_THREADS`. Use one Cargo job and one
cudaforge task to prevent two simultaneous nvcc processes each taking two
threads; retain the coordinator's process-tree CPU2 limit. Cargo `-j 2` alone
would not enforce the intended native-compiler resource bound.

## Proposed preflight, maximum 120 seconds, no backend queries

In the coordinator-approved existing x64 MSVC development environment, verify
`cl.exe`, `link.exe`, `lib.exe` and the installed `nvcc.exe` are available; run
only version/help commands (`rustc --version`, `cargo --version`, `nvcc --version`,
`cl /Bv`) if granted. No toolchain installation/upgrade or shell-profile rewrite.
Confirm the exact CUTLASS checkout/include inventory and its HEAD read-only;
stop if absent or different. Recheck all source/lock identities and no llama
packages in the selected dependency graph. Do not read credentials or models.

Use explicit `CUDA_COMPUTE_CAP=80` as a **compiler target only**, preventing
cudaforge's fallback `nvidia-smi` detection. It is not a host-GPU observation or
deployment selection. Do not invoke nvidia-smi, CUDA driver probes, Device
constructors, model/tokenizer loaders, tests, examples, servers or the UI.

For the granted compiler subprocess only, set:

```text
CARGO_BUILD_JOBS=1
CARGO_NET_OFFLINE=true
CUDAFORGE_HOME=C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/cudaforge
CUDAFORGE_THREADS=1
RAYON_NUM_THREADS=1
CUDA_COMPUTE_CAP=80
GIT_TERMINAL_PROMPT=0
GIT_CONFIG_COUNT=1
GIT_CONFIG_KEY_0=protocol.allow
GIT_CONFIG_VALUE_0=never
```

The last three git settings deny git transport if a build script attempts an
unplanned clone/fetch; local rev-parse remains possible. Preserve existing process
configuration: if inherited `GIT_CONFIG_COUNT` is set, stop for review rather
than overwrite it. These process-only settings do not modify global git config.
Audit other selected build scripts before launch for network/device discovery
not covered by Cargo/git controls. A missing source or unexpected behavior is a
blocker, not permission to weaken those controls or edit dependency sources.

## Proposed compile, maximum 15 minutes total

After preflight and a distinct CPU2 compiler grant, from the independent adapter:

```text
cargo check --offline --locked --no-default-features --features cuda --all-targets -j 1
```

This type-checks the real SDK transport and gated test code while running no test
binary. Build scripts/proc macros/native compiler processes do execute; that cost
is explicitly part of the requested slot. Capture stdout/stderr, process exits,
peak aggregate process memory if the existing supervisor supports it, and target
directory size after exit. Terminate only the owned process tree on the first
error, missing-source attempt or 15-minute deadline; do not extend or retry.
Release CPU2 immediately, then document source/lock stability and compiler errors.

Expected cost is hundreds of Rust dependency crates plus Candle/mistral CUDA
kernels and MSVC/nvcc processes, potentially multiple GiB of RAM and target
artifacts and longer than the proposed initial window. These are planning
estimates, not measured complete-process/installer footprint. Existing YAML and
policy artifacts may reuse some Rust compilation, but no CUDA build cache is
assumed. A timeout is an incomplete compiler gate, never acceptance.

Even exit 0 proves only source/type compatibility for this feature/target. It
does not prove linking, no-llama binary contents, cancellation quiescence,
topology runtime behavior, private reasoning, checked generation or GPU execution.
Actual topology/cancellation test binaries require a subsequent separately
reviewed no-device test window. CUDA model acceptance remains a later phase with
explicit loading/admission/telemetry ownership; this proposal excludes it.

## Manual testing

1. Review the cache/toolchain preflight evidence and process-only no-network and
   explicit-architecture settings. Expect exact source pins and no backend query;
   otherwise stop before compilation.
2. In the approved bounded slot, run only the command above. Expect either a
   recorded compiler result or explicit bounded blocker, with no executed tests,
   models, servers or device initialization.
3. Check main/vendor/probe lock hashes afterward and confirm every owned process
   exited before releasing CPU2. Report compiler success separately from all
   remaining runtime and strict YAML fidelity gaps.
