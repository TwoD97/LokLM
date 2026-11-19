# Read-only preflight and proposed pinned CUTLASS preparation

No CUDA/SDK build, device query, model load, server, download or toolchain change
occurred. Both YAML strict fidelity failures remain open; 57 selected upstream
passes and 144 equal observations retain their limited scope. Compiler permission
has not been granted.

## Observed toolchain and cache

The existing VS2022 BuildTools `VsDevCmd.bat -no_logo -arch=amd64 -host_arch=amd64`
was called only in child `cmd.exe` processes. No parent shell, profile or system
environment changed. Version/help evidence is under
`provenance/sdk-toolchain-preflight.json`:

| Tool | Observed version |
|---|---|
| rustc / cargo | 1.95.0 / 1.95.0 |
| nvcc | CUDA 13.3, V13.3.33 |
| MSVC x64 cl | 19.44.35227 |
| link / lib | 14.44.35227.0 |

The toolchain directory is `VC/Tools/MSVC/14.44.35207/bin/Hostx64/x64` under
VS2022 BuildTools; nvcc is in the installed CUDA v13.3 directory. Availability and
version agreement do not prove a successful CUDA/MSVC compile or link. CMake is
on the ordinary PATH; nasm and clang were not found there, without searching
unrelated installations. Selected AWS-LC uses prebuilt NASM; rav1e's asm feature
is absent. No additional toolchain installation is proposed.

The version/help batches took 2.06s and 1.97s. The first batch short-circuited
because `link /?` returned 1 after valid version/help output; the second completed
the remaining help/path checks. `lib /?` returned 1100 with valid banner/help.
Those raw informational exit codes are recorded, not labeled successful compile
tests. All spawned processes exited; no compiler/runtime lease is held.

Pinned cudaforge 0.1.6 `src/dependency.rs::cudaforge_git_cache_dir` uses this exact
priority, with **process environment variables**, not PowerShell's `$HOME`
automatic variable or Windows USERPROFILE:

1. `CUDAFORGE_HOME/git/checkouts` when CUDAFORGE_HOME is set.
2. `HOME/.cudaforge/git/checkouts` when HOME is set.
3. `CARGO_HOME/git/checkouts` when CARGO_HOME is set.
4. The caller's `OUT_DIR/git_cache` otherwise.

All three environment variables were unset during preflight. Therefore the
effective future default is **OUT_DIR/git_cache**; no such build directory was
created. The separately checked documented Windows-home path
`C:/Users/denys/.cudaforge/git/checkouts/cutlass-7127592069c2fe01` is absent.
There was no explicitly configured cache path to search. This corrects the
home-directory assumption in the earlier compiler proposal.

For CUTLASS, the cache leaf is `cutlass-` plus the first 16 characters of the
requested revision. The fast path requires `include/` to exist and
`git rev-parse HEAD` to equal the full revision. The cache parent must be writable
for the sibling `.lock` file. Otherwise cudaforge may clone, configure sparse
checkout, fetch and checkout; Cargo offline settings do not govern these git
commands. Although a separate helper scans Cargo checkouts, `fetch_with_lock`
does not use it as this cache fast path. A partial header copy without matching
Git HEAD is insufficient. No existing cache was changed.

## SM80/MSVC transitive build-source audit

The following read-only command exited 0 in 7.09s, with no Cargo fetch, build script
or compiler execution:

```text
cargo metadata --offline --locked --no-default-features --features cuda --filter-platform x86_64-pc-windows-msvc --format-version 1
```

Following the root's selected dependency edges yields **641 package identities**
and **65 custom-build entrypoints** (not 641 native libraries or a footprint
measurement). `provenance/sdk-sm80-build-source-audit.json` records every selected
build entrypoint/hash/features, relevant source-scan hits, reviewed CUDA helper
hashes and metadata digest. The selected graph excludes llama and enables only
`cuda` on mistral core/quant/paged-attention. This is static source review, not a
formal proof of arbitrary build-helper/generated code behavior.

| Path under explicit Windows MSVC / SM80 / cuda-only selection | Native source/side effect |
|---|---|
| mistralrs-quant | Builds shipped kernels and unconditionally attaches CUTLASS `7127592069c2fe01b041e174ba4345ef9b279671`; this is the one identified external git source required by this target |
| mistralrs-core | Builds shipped CUDA kernels; reads local git revision. Linux SM90 FlashInfer/CUTLASS branch is not selected |
| mistralrs-paged-attn | Its CUDA build function is gated on Unix; Windows selects the cfg-declaration-only main. This is a separate Windows runtime/linking concern, not GPU-kernel proof |
| candle-kernels 0.11.1 | Compiles shipped PTX/static sources via cudaforge; explicit compute cap prevents fallback GPU discovery |
| cudarc 0.19.10 | Selected dynamic-linking CUDA/version-from-build-system path invokes nvcc version discovery and emits link configuration; no device creation found in its build script |
| cudaforge 0.1.6 | nvcc/compiler orchestration, explicit compute-cap selection, exact cache HEAD check/direct git fetch; no other download mechanism found in reviewed helpers |
| AWS-LC/ring/blake3/esaxx and remaining native helpers | Build packaged C/C++/assembly sources or compiler probes; AWS-LC selected prebuilt-nasm. No additional automatic source fetch identified in the inspected build entrypoints/helper paths |
| Other selected build entrypoints | Version/cfg detection, generated tables/bindings, local file copies or packaged source checks; local-core storage build is disabled |

NVFP4's different CUTLASS revision requires SM120/121 and is not selected.
DeepGEMM requires Linux SM90; core FlashInfer also requires Linux SM90.
Paged-attention's FA3 CUTLASS branch is Unix/SM90. Neither cutile, flash-attn,
flash-attn-v3, nccl, cudnn nor metal is enabled in this proposal. Changing target,
features or architecture invalidates this limited external-source conclusion.
The actual downloaded CUTLASS tree must still be checked for gitlinks and required
header/license dependencies before a compiler launch.

## Source-only preparation proposal, not granted or run

Proposed task-local `CUDAFORGE_HOME`:
`C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm80/cudaforge`.
This avoids altering shared Cargo caches and prevents separate OUT_DIR fetches.
Do not set or repurpose HOME/CARGO_HOME. The same process-only CUDAFORGE_HOME must
be supplied to a future compiler invocation after source review.

Only upstream repository `https://github.com/NVIDIA/cutlass.git`, exact revision
`7127592069c2fe01b041e174ba4345ef9b279671`, is proposed. No HEAD/branch/tag tracking,
submodule recursion, LFS downloads, models, Cargo updates or build scripts.
Do not overwrite an existing checkout. If the target exists, inspect its exact
HEAD/include inventory and stop for review on mismatch.

**Network stage: hard 180-second total process-tree cap**, retries disabled by the
wrapper; git low-speed timeout 30s. Configure only the new repository, never
global git state. With `<cache>` as the new exact cache leaf:

```text
git init <cache>
git -C <cache> config core.autocrlf false
git -C <cache> remote add origin https://github.com/NVIDIA/cutlass.git
git -C <cache> config remote.origin.promisor true
git -C <cache> config remote.origin.partialclonefilter blob:none
git -C <cache> config core.sparseCheckout true
git -C <cache> sparse-checkout set --no-cone --stdin
git -c protocol.allow=never -c protocol.https.allow=always -c submodule.recurse=false -c http.lowSpeedLimit=1 -c http.lowSpeedTime=30 -C <cache> fetch --depth=1 --filter=blob:none --no-recurse-submodules origin 7127592069c2fe01b041e174ba4345ef9b279671
git -c protocol.allow=never -c protocol.https.allow=always -c submodule.recurse=false -C <cache> checkout --detach FETCH_HEAD
```

Supply these exact sparse patterns by stdin before checkout:
`/include/`, `/tools/util/include/`, `/LICENSE*`, `/NOTICE*`, `/COPYING*`,
`/.gitmodules`. Both fetch and checkout can contact the single origin for partial
clone objects, and both belong inside the same 180-second network cap. Do not run
submodule update or cudaforge itself. Cudaforge's own CUTLASS configuration allows
submodule recursion, so explicit prepopulation/verification and later git
transport denial are necessary to keep source expansion controlled.

**Read-only verification: hard 60 seconds**, no network or compilation. Require
exact `rev-parse HEAD`, record `HEAD^{tree}`, check a clean sparse worktree,
record every checked-out source file's SHA256 and total bytes, and inspect the
selected paths plus full-tree gitlinks and `.gitmodules`. Require actual
`include/cutlass/cutlass.h`, `include/cute/tensor.hpp` and `tools/util/include`
content. Reject unexpected symlinks, selected gitlinks or missing required
headers/notices; report them without fetching another source. Retain the cache
on bounded failure for review rather than deleting/moving shared paths.
Use process-only `GIT_NO_LAZY_FETCH=1` and `protocol.allow=never` for verification,
so a missing partial-clone object cannot silently open a network connection.

### Upstream license gate

The expected upstream CUTLASS license is NVIDIA's BSD 3-Clause license, but the
exact pinned `LICENSE.txt` has **not been retrieved or verified in this grant**.
The source-only stage must retain and inspect that exact root license plus any
root notices and embedded header notices, record their hashes, and confirm the
copyright, redistribution conditions and disclaimer. Do not substitute a license
from another revision or claim license verification before this succeeds. If the
pinned terms differ or required third-party notices lie outside the sparse paths,
stop and report the exact additional source/license requirement. No binary
redistribution or installer-license compliance is established by source caching.

Total proposed source slot: at most **240 seconds**, then immediate process
closure/report. A separate compiler grant is still required afterward, including
the process-local explicit SM80/thread controls and git transport denial in
SDK_COMPILE_PROPOSAL.md. Missing headers, toolchain compatibility errors or a
15-minute compiler timeout remain blockers, not permission to fetch/install or
silently extend the scope.

## Manual testing

1. Review the recorded version/help exit codes and exact cache priority above;
   confirm no source compilation or GPU query occurred.
2. Only after the separate source grant, execute the bounded commands and verify
   exact HEAD/tree, sparse header inventory and pinned license hashes. Expect one
   approved upstream source and no submodule source expansion.
3. Compare all five adapter/vendor/probe lock hashes afterward. They must be
   unchanged; release source processes and wait for the distinct compiler grant.
