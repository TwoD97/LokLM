# SDK compiler validation, 2026-11-21

The first real SDK CUDA compile failed. No SDK, GPU, model, topology or cancellation acceptance is claimed.

## Attempt 1: retained failure

From the independent adapter, the supervised command was:

```text
cargo check --offline --locked --no-default-features --features cuda --all-targets -j 1
```

The hidden owned Windows Job was assigned before the child resumed, limited to two allowed logical CPUs, with kill-on-close ownership. Cargo, CUDAFORGE and Rayon concurrency were set to one. The limits were 900 seconds, 6 GiB host free RAM and a preflight minimum of 20 GiB free disk. No model/device query or test binary ran; Cargo build scripts, proc macros and actual native CUDA compilation did run.

Cargo exited 101 after 379.813 seconds. The supervisor exited 1 and confirmed zero owned active descendants. Initial disk free was 85,030,047,744 bytes; initial host free RAM was 21,322,104,832 bytes and minimum observed free RAM was 20,332,421,120 bytes. The retained target occupies 867,606,953 bytes.

The first concrete error was in `candle-kernels 0.11.1`, while nvcc compiled `src/reduce.cu`: CUDA 13.3 CCCL `cuda/std/__cccl/preprocessor.h` rejected the traditional MSVC preprocessor with fatal C1189 and requested `/Zc:preprocessor`. Earlier unused-variable warnings remain in the full log; they were not suppressed or relabeled strict passes. This failure occurred before complete SDK checking; the source-cache validation is not a compile claim.

All 876 selected CUTLASS source files, pinned HEAD/tree, cudaforge dependency source and five adapter/vendor/probe locks were reverified before and after, without drift. No source, dependency or lock changes were made. Historical failures and this first target are retained.

Exact raw logs, supervisor, launch command, status and outcome are under:

`C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/sdk-compile-20261121-attempt1`

The compact checked-in record `provenance/sdk-compile-validation-20261121.json` includes their hashes, exact state and before/after identities. The full log SHA-256 is `525125aba7006fbdbdda3c23ab9b5df3a06c9207a1bb135ad0b760bbbe6691f9`.

## Attempt 2: configuration prepared, then run to deadline

NVIDIA's version-matched [CUDA 13.3 NVCC manual](https://docs.nvidia.com/cuda/archive/13.3.0/cuda-compiler-driver-nvcc/index.html#nvcc-environment-variables) documents that `NVCC_APPEND_FLAGS` adds flags after the normal invocation. Its compiler-options section defines `-Xcompiler` as forwarding host compiler/preprocessor options; verbose mode lists executed subcommands and injected flags.

The narrowly scoped process-local correction is:

```bat
set "NVCC_APPEND_FLAGS=-Xcompiler=/Zc:preprocessor --verbose"
```

`--verbose` provides evidence, not a compiler-policy relaxation. No CCCL suppression macro, unsupported-compiler override, dependency patch, registry edit or system setting is proposed. Actual host-command propagation remains unverified after the timed-out attempt. The next report must separate declared configuration from observed host commands and from successful compilation.

Pinned `candle-kernels` uses cudaforge without this host option. Cudaforge inherits environment into nvcc, but its freshness logic hashes explicit builder arguments rather than this inherited flag; it does not emit an NVCC_APPEND_FLAGS Cargo rerun trigger. Therefore attempt 2 uses a genuinely fresh target instead of presenting reused kernels as rebuilt with the new setting:

`C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/target-sdk-20261121-attempt2`

Supervisor used for the separately granted attempt:

`C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/sdk-compile-20261121-attempt2/supervise.py`

After the explicit coordinator slot transfer, invoke only:

```text
python C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/sdk-compile-20261121-attempt2/supervise.py
```

It retains attempt 1's process-local VS2022 x64/CUDA 13.3 environment, explicit compiler-only SM80 target, offline locked Cargo, no-lazy/no-transport Git, 900-second ownership deadline, CPU2 affinity and memory/disk admission. It rejects an existing new target, inherited Git config count or inherited NVCC/CL flag overrides instead of silently replacing them. It records the added flag in `status.json` and extracts actual verbose host `cl.exe` commands containing `/Zc:preprocessor` into `host-command-evidence.json`. Raw Cargo build-script output/stderr are retained. Missing command evidence remains an open gate even if Cargo exits zero. The supervisor subsequently ran under the explicit coordinator grant, with the incomplete result below.

## Manual testing

1. Inspect the first attempt's hashed full log/status and confirm the C1189 failure, exit 101, duration and zero owned processes. Do not treat partial PTX files as SDK acceptance.
2. Check the proposed fresh target is absent and the previous target/logs are preserved. Review the process-local environment and official compiler flag documentation.
3. Only in the granted bounded slot, launch the prepared supervisor. Expect before/after source/lock verification and termination of its owned tree on failure, memory floor or deadline.
4. Inspect actual verbose host command lines for `/Zc:preprocessor`, including the formerly failing source when reached. Separate flag propagation, native compilation, Rust type checking and still-unrun runtime/model gates. Never weaken the CCCL guard to obtain a pass.

## Attempt 2 terminal result

The separately granted fresh-target compile reached its original 900-second bound. The Windows Job was terminated and awaited at 900.296 seconds, child exit 124, supervisor exit 1, with zero active owned descendants. No SDK completion or new compiler failure was recorded before timeout. No retry followed.

Initial C: free space was 84,023,369,728 bytes; initial host free RAM was 22,776,729,600 bytes and minimum observed host free RAM was 19,230,048,256 bytes. The retained second target occupies 1,170,542,006 bytes. All 876 selected source files, HEAD/tree, cudaforge source and five locks reverified unchanged afterward. Attempt 1 remains preserved.

The fresh Candle output includes all 11 PTX files, including `reduce.ptx` (401,282 bytes), and additional native kernel objects. Their hashes and retained process/log evidence are in the provenance JSON. This is partial compile progress only. No runtime or SDK type-check completion follows from it.

The configured `NVCC_APPEND_FLAGS` value is recorded, but `host-command-evidence.json` contains zero actual matching host commands: the unfinished build-script's verbose subcommands were unavailable in the retained Cargo log/output/stderr at timeout. Therefore actual host-command flag evidence remains OPEN. A later diagnostic must capture those commands directly or complete the build script; configured environment and partial outputs are not substitutes. This SM80 compiler experiment is also separate from the planned SM120/120a actual-device target.
