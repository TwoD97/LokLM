# CUTLASS sparse source verification, 2026-11-21

The selected pinned CUTLASS source is complete for the reviewed Windows SM80 include path. No additional fetch is needed for that path. This does not establish a complete clone, successful SDK compilation, or GPU functionality.

The complete machine-readable inventory, modes, Git blob OIDs, SHA-256 values, exact commands, required header records and five unchanged lock hashes are in `provenance/source-cache-verification-20261121.json`.

## Verified source

- Cache: `C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/cudaforge/git/checkouts/cutlass-7127592069c2fe01`.
- HEAD: `7127592069c2fe01b041e174ba4345ef9b279671`.
- Tree: `d88924300503de08ec598fa97f977ba036e5b2ae`.
- 876 files, 27,093,911 bytes: all selected files match pinned tree blobs; no missing, mismatched, unexpected or reparse paths.
- Modes: 857 files are `100644`; 19 are legitimately upstream `100755`.
- Canonical mode-aware inventory SHA-256: `90f5b4e7bf4d3eed8e5e8e2d91eca9336ecbc5f5fc6b7db02fbd9cee11c9535e`.
- Full pinned tree contains no gitlinks. Tracked-only status exits zero and is clean.

The selected tree comprises `include/`, `tools/util/include/`, root LICENSE/NOTICE/COPYING files and `.gitmodules`. Every file was hashed as a Git blob from its actual bytes and compared against `git ls-tree -rz HEAD`. The three required headers (`cutlass/cutlass.h`, `cute/tensor.hpp`, `cutlass/util/host_tensor.h`), `LICENSE.txt` and empty `.gitmodules` were additionally checked using `git hash-object --no-filters`.

The actual root license identifies BSD-3-Clause, copyright 2017-2025 NVIDIA CORPORATION & AFFILIATES, with a separate NVIDIA EULA exception for `python/CuTeDSL`. That directory is outside this sparse source. License retention and these observations are not a complete per-file legal or binary redistribution audit.

## Preserved failure and compiler relevance

The previous generic status failure remains preserved under `C:/Users/denys/AppData/Local/Temp/loklm-cutlass-source-h3e8gkgd`. Its missing promisor object `e7a026874b0a644232123bd268edbb4ce7a4093f` is the root `.gitignore`, not a compile header. No fetch repaired that object. Generic untracked-aware status remains an incomplete gate; `status --porcelain=v1 --untracked-files=no` passes.

The pinned cached cudaforge 0.1.6 `src/dependency.rs` has SHA-256 `5f1af4e1e7136b204d331bad6524ae6ae3371747ab0b225caf750aa2fcb7fd59`. Its cache fast path checks `include` exists and compares `git rev-parse HEAD` to the requested commit, then returns the cached path. It does not invoke `git status`. Include arguments use the cache root and both verified include directories. Therefore the absent `.gitignore` is not a source blocker for this reviewed path. Cudaforge creates a sibling lock file; directory writability remains untested. Transport denial must remain because fallback code can fetch and configured submodule recursion must not run unexpectedly.

## Boundaries and next gate

Every audit Git command used `GIT_NO_LAZY_FETCH=1`, `GIT_TERMINAL_PROMPT=0`, `--no-optional-locks`, `-c protocol.allow=never`, `-c core.fsmonitor=false` and `-c submodule.recurse=false`. No fetch, submodule operation, source/lock change, compiler, device query, model or GPU operation occurred. Historical failure reports were not changed. Only this document and its new provenance JSON were written.

The next separately scheduled gate remains the bounded offline locked SDK compiler check in `SDK_COMPILE_PROPOSAL.md`, using explicit task-local `CUDAFORGE_HOME`, SM80 and the reviewed MSVC/CUDA environment. Preserve no-lazy/no-transport controls and single compiler worker limits. Do not infer actual device compatibility from the compiler target. Existing policy/YAML evidence remains separate, including both recorded strict YAML fidelity failures.

## Exact proposed compiler invocation (not executed)

Run this batch only under the coordinator's owned process-tree supervisor, with a 15-minute total deadline and CPU2 allocation, after the current CUDA window has closed. `setlocal` keeps all settings process-local. The target directory is independent of existing policy/YAML/native outputs; it must not already exist for this fresh attempt. The supervisor must capture output and terminate/await only its own process tree at timeout or unexpected error. No automatic retry is included.

```bat
@echo off
setlocal
if defined GIT_CONFIG_COUNT exit /b 90
if exist "C:\Users\denys\AppData\Local\LokLM-build-cache\mistral-fb4cdc3-sm80\target-sdk-20261121" exit /b 91
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\Tools\VsDevCmd.bat" -no_logo -arch=amd64 -host_arch=amd64
if errorlevel 1 exit /b %errorlevel%
cd /d "C:\Users\denys\orca\workspaces\LokLM\loklm-mistral-engine\native\engines\mistral-adapter"
if errorlevel 1 exit /b %errorlevel%
set "CARGO_TARGET_DIR=C:\Users\denys\AppData\Local\LokLM-build-cache\mistral-fb4cdc3-sm80\target-sdk-20261121"
set "CARGO_BUILD_JOBS=1"
set "CARGO_NET_OFFLINE=true"
set "CUDA_HOME=C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.3"
set "CUDA_PATH=C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.3"
set "PATH=C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.3\bin;%PATH%"
set "CUDAFORGE_HOME=C:\Users\denys\AppData\Local\LokLM-build-cache\mistral-fb4cdc3-sm80\cudaforge"
set "CUDAFORGE_THREADS=1"
set "RAYON_NUM_THREADS=1"
set "CUDA_COMPUTE_CAP=80"
set "GIT_TERMINAL_PROMPT=0"
set "GIT_NO_LAZY_FETCH=1"
set "GIT_CONFIG_COUNT=1"
set "GIT_CONFIG_KEY_0=protocol.allow"
set "GIT_CONFIG_VALUE_0=never"
cargo check --offline --locked --no-default-features --features cuda --all-targets -j 1
exit /b %errorlevel%
```

The explicit CUDA path uses the previously reviewed installed 13.3 toolchain, not the separate Macro WSL compiler. Exit 90 requests review of inherited Git process configuration; exit 91 preserves a previous attempt's artifacts. Neither is permission to clear settings or delete outputs. No command in this block has been executed by this audit. SDK build scripts and native compilers would execute during `cargo check`; no SDK test binary, model, server or device probe is authorized by this proposal.

## Manual testing

1. Set the documented no-network environment and run the recorded `rev-parse`, `ls-tree` and tracked-only status commands against the exact cache. Expect the recorded HEAD/tree and empty tracked status.
2. Recompute each inventory entry from local bytes and compare its Git blob OID, SHA-256 and byte count to the JSON. Expect 876 exact matches, and verify the required headers/license with `hash-object --no-filters`.
3. Recheck the five adapter lock hashes and pinned cudaforge source hash. Expect no drift. Do not use generic status or any fetch as a substitute for the scoped verification.
4. Run no compiler or device test as part of this source audit. SDK compilation and GPU behavior require their separately scheduled acceptance.
