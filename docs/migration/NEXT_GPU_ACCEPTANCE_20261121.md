# Next Windows CUDA acceptance gate — 2026-11-21

## Updated checkpoint: common-only desktop accepted, CUDA gates remain open

The original planning snapshot below is retained as history. Its named source
HEAD, uncommitted-example status and Macro resource reservation are superseded;
do not run its commands verbatim against those old assumptions.

The inference source is now committed at
`e5833ad6e82a0d9b6dcb1c9c043bfadc5cb3dbc2`. Its explicit GPU discovery API passed
31 default and 11 no-default unit tests plus strict application Clippy in both
configurations. The common-only inventory executable refused a missing query
flag before backend initialization. These are CPU checks, not actual discovery.
`native/crates/inference/GPU_EXAMPLES.md` records exact commands and source hashes.

The release integration imports those exact tracked inference files, narrowly
adds the vendor workspace/lock edges, and connects explicit GPU discovery and
selection to `load_on_gpu`. Its compiler, strict owned-code Clippy and five actual
no-model Settings phases now pass for normal executable `49757ea7…b564cc`.
See [the exact integrated source/build/UI evidence](GPU_DESKTOP_INTEGRATION_20261121.md)
and [full executable manifest](evidence/windows-gpu-common-executable-20261121.json).
This common-only executable refuses model loading; it does not establish actual
GPU discovery or inference. Old accepted executables remain separate. The
Mistral adapter is not wired into this desktop; a usable second build remains open.

The inference worktree subsequently added explicit Qwen3 embedding diagnostic
mode `embedding-qwen` in commit `6f7b2493`, separately from BGE `embedding`.
Its common-only example check and strict example Clippy passed, with no model
execution. That example-only follow-up is not yet imported into the release
tree; the historical example hashes below remain historical. The next CUDA
build must record the actual current source and include this mode before
claiming both supported embedding paths have been exercised.

The llama CUDA attempt 4 used the isolated target
`loklm-tauri-rust/native/target-cuda-sm120-20261121` and stopped at its 900-second
deadline. Its retained report is under
`loklm-tauri-rust/native/artifacts/cuda-compile-20261121-attempt4/`.
Generated projects show CUDA 13.3, `host=x64`, explicit `120a-real`, one nvcc
thread and the forced CRT header. There were 131 partial native object files;
no compiler error, completed link, final object-directive audit or executable
acceptance was established. Preserve these partial outputs. Any continuation
must record the current source hashes; it cannot promote the old source attempt
to validation of the new discovery or desktop code.

Next gates are sequential, with bounded supervised resource ownership:

1. Preserve the accepted common-only integration baseline. Repeat its applicable
   compiler/UI gates when changing the integrated application or engine source;
   the current evidence does not need an identical rebuild merely to continue.
2. Complete the CUDA build and linked-artifact/CRT audit for the admitted source.
3. Explicitly enumerate the real device, select its ephemeral registry identity,
   and load the pinned model through the same-handle path. Verify actual
   placement and per-decode execution for generation, checked generation,
   embedding and reranking, including cancellation and no-fallback negatives.
4. Run the real GPU desktop acceptance and measure complete-process footprint
   and responsiveness. No current source or CPU result closes these gates.

## Historical initial plan

This is a source-only executable plan, not a build or GPU result. Root owns the
active Macro paired-evaluation resource window. Do not run these commands until
root explicitly transfers a bounded CPU2 build window; model/device runs need a
subsequent exclusive GPU window. No compiler, device query, model read, runtime,
installation or existing source edit was performed to prepare this document.

## Current ownership and source identities

| Tree | Observed HEAD | Meaning |
| --- | --- | --- |
| `C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust` | `f2028a52ba4fbb6cbaa40fadac5b6016ff8f124b` | GPU loader, retained FILE transport and capability-report source; CPU-validated only |
| `C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release` | `39fb50426502d3602a0271a79a31c6d3b681ff72` | Accepted document/UI source; still uses the earlier CPU-only inference adapter |

At initial inspection, the inference tree had only its existing untracked inference `__pycache__`.
The release tree has root-owned dirty packaging files and existing script cache;
they were left untouched. This document did not exist when ownership was checked.
Root subsequently granted an examples-only source correction: `checked.rs` and
`synthetic.rs` are modified, `gpu_inventory.rs` and `GPU_EXAMPLES.md` are new.
They are uncommitted and uncompiled on the named inference HEAD; no engine,
wrapper, Cargo manifest, dependency or lock was changed. Direct rustfmt and Git
whitespace checks passed. Record these reviewed source hashes with the build:

| Example | SHA256 after formatting |
| --- | --- |
| `checked.rs` | `95a7c095de7700052e7524e9e0f03e9ad3f656c7fa23ad8c5e90bba3936cf27a` |
| `synthetic.rs` | `7f17defdffc59a27a51c5b322dbb847758f64d2505a1822b446f625a181e8bf8` |
| `gpu_inventory.rs` | `848179e02ec4845cbe2c2637eead9bfe7961b4ffdb063565391b612e8550e504` |

`077eeb1b` records completion of FILE validation against `2610ad6b`: real C/C++
and wrapper object CRT directives, four rejected `/MT`/`/MDd` replays, and the
separate CPU unit/mock checks. `f2028a52` subsequently reports 26 default and six
no-default inference tests plus strict application Clippy. These establish no
CUDA build, loaded-model mmap lifetime, GPU allocation or executed GPU graph.

The latest accepted release-tree document artifact remains the normal executable
with SHA256 `2088aed624c6d366913d24a0f5737472552c657338202d66b925e9dce5a2054a`.
Its manifest explicitly says no model execution, no GPU acceptance and no
installer build. Do not replace or relabel that artifact during this gate.

## Exact installed prerequisites, inspected without execution

* CUDA root: `C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3`.
  `version.json` reports SDK 13.3.0 and compiler/CRT 13.3.33; `bin/nvcc.exe`
  exists. Windows toolkit is separate from Macro's private WSL CUDA installation.
* VS environment: `C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Auxiliary/Build/vcvars64.bat`.
  Installed MSVC directory is `14.44.35207`; its `bin/Hostx64/x64/cl.exe`
  file version is 19.44.35227.0. CUDA's installed `host_config.h` allows MSVC
  versions 1920 through 1959; this is source compatibility evidence, not a
  successful compiler invocation. Do not add `allow-unsupported-compiler`.
* CUDA 13.3 `.props`, `.targets`, version/XML and task DLL exist both in the
  toolkit integration directory and VS `MSBuild/Microsoft/VC/v170/BuildCustomizations`.
* CMake: `C:/Program Files/CMake/bin/cmake.exe`, file version 3.30.4.
* Existing libclang directory:
  `C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native`.
  `libclang.dll` exists; do not install another copy.
* Cargo: `C:/Users/denys/.cargo/bin/cargo.exe`.

NVIDIA lists RTX 5090 as compute capability 12.0. The pinned CUDA CMake source
explicitly supports Blackwell and rewrites plain `120`/`120-real` to the
architecture-specific `120a` form for FP4 instructions. Use **`120a-real`** here:
it targets this SM120 device family explicitly, avoids `native` detection, and
does not claim portability to future devices. Installed CMake's architecture
validator accepts the `a` suffix; it does not require the newer `f` suffix.
[NVIDIA GPU capability table](https://developer.nvidia.com/cuda/gpus)

Primary local build evidence is in:

* vendored sys `build.rs:811`: forwards `CMAKE_*`; `:1189` enables CUDA and disables NCCL;
* vendored `llama.cpp/ggml/src/ggml-cuda/CMakeLists.txt:20` onward: architecture selection and `120 -> 120a` rewrite;
* installed `C:/Program Files/CMake/share/cmake-3.30/Modules/Internal/CMakeCUDAArchitecturesValidate.cmake`;
* vendored `llama.cpp/ggml/CMakeLists.txt:200`: empty CCCL version uses the installed toolkit, nonempty requests a fetch.

Installed VS integration matches the mechanism described by NVIDIA; versions and
actual generated commands still need recording during the build.
[NVIDIA Windows installation guide](https://docs.nvidia.com/cuda/archive/13.3.1/cuda-installation-guide-microsoft-windows/index.html)

## Next gate: isolated compile and link only

Run in a fresh supervised PowerShell process after CPU2 transfer, from the
inference tree. Use a 15-minute initial bound; stop/report at the first unexpected
failure or deadline. Cold CUDA compilation may exceed that bound: retain partial
outputs and request another explicit window, do not silently extend it. The
supervisor must terminate only its owned command/build descendants if interrupted.
No model process or capability executable is launched by this command.

```powershell
Set-Location -LiteralPath 'C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust'
$expectedHead = 'f2028a52ba4fbb6cbaa40fadac5b6016ff8f124b'
if ((git rev-parse HEAD).Trim() -ne $expectedHead) { throw 'Review changed source first' }
$cudaRoot = 'C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3'
$gpuTarget = 'C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/target-cuda-sm120-20261121'
if (Test-Path -LiteralPath $gpuTarget) { throw 'Use a reviewed new target or explicitly resume the same build' }
if ($env:GGML_CUDA_CCCL_VERSION) { throw 'Unexpected external CCCL fetch setting' }
$env:LIBCLANG_PATH = 'C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native'
$env:CUDA_PATH = $cudaRoot
$env:CUDACXX = "$cudaRoot/bin/nvcc.exe"
$env:CMAKE_CUDA_COMPILER = "$cudaRoot/bin/nvcc.exe"
$env:CMAKE_GENERATOR = 'Visual Studio 17 2022'
$env:CMAKE_GENERATOR_PLATFORM = 'x64'
$env:CMAKE_GENERATOR_TOOLSET = 'v143,cuda=13.3'
$env:CMAKE_CUDA_ARCHITECTURES = '120a-real'
$env:CMAKE_CUDA_FLAGS = '--threads=1'
$env:CMAKE_MSVC_RUNTIME_LIBRARY = 'MultiThreadedDLL'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '2'
$env:CARGO_BUILD_JOBS = '2'
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_TARGET_DIR = $gpuTarget
$env:MSBUILDDISABLENODEREUSE = '1'
$env:PATH = "$cudaRoot/bin;C:/Program Files/CMake/bin;$env:PATH"
$buildCommand = 'call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul && "C:\Users\denys\.cargo\bin\cargo.exe" build --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --features gpu-cuda --example capabilities --example synthetic --example checked --example gpu_inventory --release -j 2'
& cmd.exe /d /s /c $buildCommand
if ($LASTEXITCODE -ne 0) { throw "CUDA build failed: $LASTEXITCODE" }
```

The `cmd` child provides the reviewed MSVC environment to Cargo without dumping
the inherited environment. All variables are process-local; close this shell
after the window. Capture stdout/stderr and exact exit/deadline in a NEW evidence
location via the supervisor. Preserve the previous target, binaries and lock.
No `--all-features`, CUDA/Vulkan combination, dependency upgrade or network fetch
is authorized. `gpu-cuda` already enables the optional `engine-llama` feature.

On successful build, inspect the new target's actual CMake cache and compiler
commands: `GGML_CUDA=ON`, `GGML_CUDA_NCCL=OFF`, architecture `120a-real` and
NVCC `compute_120a`/`sm_120a`, intended toolkit/MSVC, no unexpected CCCL fetch.
Record whether OpenMP/dynamic runtime dependencies appeared; do not assume
feature names determine the final graph. The FILE bridge forced header and
dynamic nondebug CRT must still be present in the new C/C++/wrapper objects.
The existing `verify_native_crt.py` performs real compiler replays, so run it
only as an explicitly scheduled continuation against the NEW build directory,
never point it at old accepted evidence and call that CUDA validation.

## Reporting corrections prepared; compiler/runtime gates still open

1. New `gpu_inventory` source uses `LlamaBackend::init()` followed by
   `llama_cpp_2::list_llama_ggml_backend_devices()`, then validates matching GPUs
   through `RegisteredGpu::bind` and `current()`. Its explicit
   `--allow-device-query` switch is required. It has not been compiled or run.
   `capabilities` remains the separate no-device diagnostic. Inventory requires
   the later GPU grant; `DeviceId.ordinal` is the **ggml registry index**, never
   an assumed CUDA/OS ordinal. Do not guess index zero.
2. `checked`'s false hard-coded `gpu_layers: 0` has been removed in source. Both
   runtime examples now distinguish requested layers from achieved=null and
   full_offload_proven=false; requested counts are not observed placement.
3. Both runtime examples now capture `model.capability_report(&ticket)` and the
   observed device name after actual loading. Checked retains this immutable
   load snapshot before intentional Ticket cancellation. It cannot be relabeled
   current after revocation. Compile/runtime verification is still required;
   the report itself explicitly does not establish per-request execution.
4. `synthetic embedding` selects BGE-M3 only. Qwen3 embedding is supported by the
   adapter but has no matching example mode. Add an explicit mode before claiming
   both embedding paths work; do not silently substitute BGE results.

Items 1–3 are the root-authorized source-only example follow-up, documented in
inference `GPU_EXAMPLES.md`. Item 4 remains a separate slice. The next build must
record the reviewed example hashes as well as HEAD, rather than claiming an
unchanged-source build or already validated telemetry.

## Later exclusive GPU execution sequence

Existing runtime CLI shapes, **not commands to run during compilation**:

```text
gpu_inventory.exe --allow-device-query
synthetic.exe generation QWEN4B_GGUF GGML_REGISTRY_INDEX POSITIVE_LAYERS
checked.exe generate QWEN4B_GGUF GGML_REGISTRY_INDEX POSITIVE_LAYERS
synthetic.exe embedding BGE_M3_GGUF GGML_REGISTRY_INDEX POSITIVE_LAYERS
synthetic.exe rerank BGE_RERANKER_GGUF GGML_REGISTRY_INDEX POSITIVE_LAYERS
```

The known approved Qwen baseline path is
`E:/Projects/4Ie/LokLM/models/Qwen3.5-4B-Q4_K_M.gguf`, locally pinned to
`00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4`.
This is local compatibility provenance, not an upstream authenticity claim.
Other model paths must be explicitly supplied from the existing installation;
their required hashes are in `ModelKind::sha()`. No discovery/download occurred.

Verify real device identity and headroom, then load one pinned model at a time.
Require nonhost weight placement, successful memory admission and fresh selected
device matrix-completion proof before every output; load reports alone do not
prove execution. Ordinary generation checks synthetic citation/content; checked
generation covers DE/EN, bounded128, typed source identity, cancellation and lock.
Run embedding/reranking gates separately. Retain fresh vector fingerprints and
numeric policy; old CPU vectors are not silently current GPU vectors.

Missing/wrong backend, non-GPU/invalid index, zero layers, insufficient admission
budget, cancellation and absent fresh execution evidence must fail without
retrying on CPU. Pure tests already exercise portions of those rules, but actual
runtime negatives remain open; do not deliberately exhaust system VRAM. A
controlled admission fixture is preferable to launching unrelated load.
Host scheduling/tokenization are allowed; CPU-only model inference is not.

Valid-model same-handle mmap lifetime, real native cancellation latency, backend
driver/DLL compatibility, measured memory/latency and packaging footprint remain
unproven. Existing observer callbacks synchronize execution; their performance
cost must be measured, not inferred from tests. Preserve upstream dependency
warnings as open evidence, not a warning-free-wrapper claim.

## Desktop integration and stale narrative

The release tree still unconditionally depends on common-only llama and calls
`Model::load` from desktop `main.rs`; that source explicitly sets GPU layers zero
and reports CPU readiness. New inference's legacy `Model::load` fails before
initialization. Integrate feature wiring, explicit registered-device selection,
load/capability reporting and UI status atomically after engine acceptance.
Keep latest snapshot-bound vector publication, scoped retrieval, cancellation and
workspace guards from the release tree. Do not overwrite its core/UI wholesale
with the older inference worktree or include this vendor engine in mistral-only
packaging. Neither complete two-engine parity nor a UI performance winner exists.

`GPU_LOADER.md` still describes pathname reopening and a future FILE bridge as
current, although FILE transport is implemented and CPU-validated. `GPU_POLICY.md`
describes its earlier CPU-only implementation snapshot. `GPU_FILE_HANDLE.md`
still labels prepared CPU checks pending. Preserve those historical records and
add current cross-references during the next owned documentation reconciliation;
`GPU_FILE_VALIDATION.md` and `CAPABILITY_REPORT.txt` contain the later evidence.
`GPU_UI_ACCEPTANCE.md` in release should distinguish its local CPU adapter from
the other tree's implemented-but-not-GPU-validated loader and update its latest
accepted desktop artifact reference.

## Manual testing

1. Confirm both HEADs and ownership status; leave unrelated dirty files untouched.
   In the separately granted CPU2 window, run the isolated compile command with
   a supervisor deadline. Expect no executable launch or model access.
2. Check actual architecture/toolchain/CRT outputs and hashes. A compile failure
   is a failed gate, not permission to install or relax compiler checks.
3. Compile and validate the three prepared reporting/inventory corrections; the
   additional Qwen3 embedding mode remains a separate explicit gap.
   In the later GPU window, record the actual registry index and loaded report;
   do not reuse an OS ordinal or requested-layer log as observation evidence.
4. Execute the pinned synthetic generation/checked/embed/rerank gates sequentially
   with no CPU fallback. Preserve failed/partial evidence and verify cleanup.
5. Only then integrate desktop loading and validate the real UI, cancellation,
   index fingerprints and packaging dependencies against the rebuilt artifact.
