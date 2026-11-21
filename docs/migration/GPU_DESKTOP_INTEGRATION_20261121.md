# Explicit GPU desktop integration — source checkpoint

This integration was authored on release HEAD
`39fb50426502d3602a0271a79a31c6d3b681ff72` and committed unvalidated as `554e91d4`.
Its first granted CPU validation stopped at a CMake CRT probe failure before tests
ran; a separately approved environment-only retry passed all queued CPU/WASM
checks without source repairs, as recorded below. No model/backend/device
initialization, UI harness or CUDA build was run for this integration. Existing
accepted executables, manifests and screenshots remain historical evidence.

## Imported source and dependency boundary

The 2,015 git-tracked files under `native/crates/inference` were copied exactly
from inference commit `e5833ad6e82a0d9b6dcb1c9c043bfadc5cb3dbc2`, including its
vendored wrapper/sys, licenses/provenance and observation test harness. No cache,
partial target, untracked file or artifact was copied. No additional inference
source changes are part of this integration. All 2,015 copied files were checked
against the raw Git blob identities; `git -c core.autocrlf=false archive` prevented
checkout newline conversion, including ordinary source text. Authenticated vendor
bytes remain exact. The whole staged whitespace check reports preexisting
authenticated vendor whitespace and CRLF (including vendor-licenses/SOURCES.json,
JSON grammar and miniaudio sources); those bytes were preserved rather than
normalized. The owned/non-vendor whitespace check passes. Its prior 31/11 tests and Clippy
results belong to that separate tree; its CUDA attempt 4 stopped at 900 seconds
with partial objects, not a linked GPU runtime. See its imported GPU_EXAMPLES.md.

Workspace changes add the observation-tests member, two vendor exclusions and
two crates.io path patches. A parsed whole-record lock comparison establishes:

- 602 prior packages become 603; 600 unrelated package records are identical,
  including every dependency edge/source/checksum and release core/documents
  regex requirements. No package version changes or removals occurred.
- The two existing llama 0.1.161 package records lose only registry source and
  checksum because their exact pinned sources now come from reviewed local paths.
- The sole new record is `loklm-observation-tests` with edges to existing wrapper,
  sys and thiserror 2.0.21 packages. Non-package lock data is unchanged.
- Prior lock SHA256: `f5f27a337a3e61418ff07f78db22de05050e62126a58739460f2e5389941db32`.
  Integrated lock SHA256: `236f7b8bb93a08abe407de189db77e049088ca054fc06cdfdde82016961adc21`.

Desktop forwards `engine-llama`, `gpu-cuda` and `gpu-vulkan`. Its default enables
the engine API with a common-only backend: model loading fails closed until a
GPU feature is explicitly built. CUDA/Vulkan together remain forbidden by the
inference crate. **Desktop `--no-default-features` has no engine facade and is not
a buildable second-engine target yet.** No mistral adapter integration or complete
two-build parity is claimed. Inference's own no-default pure-policy build remains
separately supported.

Root-owned packaging changes, core/store/documents, CSS, existing test evidence
and the superseded checked-ui CPU harness are untouched. Packaging notices must
eventually cover the changed lock and imported vendor licenses before bundling.

## Device state and publication

Settings → System now offers explicit **Find GPUs**, a GPU selector with no
automatic default, and the existing model profile buttons. The original Settings
classes are reused. A common-only build shows unavailable controls; no CPU fallback
is attempted. The selected device is ephemeral and never written into vault
settings. Observed free memory is labeled as observed and not reserved.

`GpuSession` stores server-issued revision, session epoch, workspace, bounded typed
device snapshots and selected `DeviceId`. The registry ordinal is not a persistent
hardware identity. Discovery clears the old inventory/selection/models and advances
the revision **before** fallible native work, so failure cannot revive old choices.
Selection requires the current revision/epoch/workspace and exactly one retained
snapshot matching backend and ordinal; client fields cannot create a valid device.
Every explicit selection, including same-device reselection, advances the revision
and unloads old models. Requests made before reselection consequently fail.

Lock, window close and actual workspace changes clear inventory/selection/models.
This only retires live objects; persisted documents, conversations, citations and
vectors are not deleted or rewritten. Unload models preserves the current explicit
device choice. Revision exhaustion clears discovery state and fails closed.

Load requests include server revision and workspace. They require the retained
selection before showing a picker and invoke `Model::load_on_gpu`, never legacy
`Model::load`. Native same-handle digest checks, registered-device binding,
allocation admission and execution observation remain authoritative. Ticket checks
surround loading and precede publishing the model. Existing operation Tickets,
scoped retrieval, whole-batch vector-input preflight and private store snapshots
are unchanged. UI generation guards retire stale replies; failure/cancel refreshes
server status so a retired model is not displayed as still loaded.

Status preserves existing model booleans and adds side-effect-free build
capabilities, inventory and immutable load placement reports. It never labels
requested layers as achieved layers. Load status says `execution_proof:
not_reported_by_status` and `full_offload_proven:false`; the UI says “Model loaded”
and separately states that GPU testing is pending. No discovery occurs in status.

## Internal pinned profile requests

No technical layer input is exposed in the UI. A bounded header-only read of the
four explicit original model paths established these requests; no tensor data,
backend, device or whole-file digest was read during that audit:

| Profile | Architecture | Block count | Requested layers | File bytes |
| --- | --- | ---: | ---: | ---: |
| Qwen3.5-4B-Q4_K_M | qwen35 | 32 | 33 | 2,740,937,888 |
| BGE-M3-Q4_K_M | bert | 24 | 25 | 437,778,592 |
| Qwen3-Embedding-0.6B-Q8_0 | qwen3 | 28 | 29 | 639,150,592 |
| BGE-reranker-v2-m3-Q4_K_M | bert | 24 | 25 | 438,376,864 |

None declares next-token layers. Pinned native code reads block_count into
n_layer_all, subtracts optional nextn for n_layer(), and assigns all repeating
blocks plus output at n_layer_all+1. The existing loader independently verifies
the exact pinned file and refuses requests above dry.n_layer()+1. These profile
requests are not proof of full GPU execution; native input-layer handling and
host work still exist. No silent reduction or retry on CPU was added.

## CPU checks and prepared UI acceptance

Six desktop test groups cover parser input types/missing revisions, stale
inventory/epoch/workspace, wrong or duplicate backend/index membership, lock and
reselection retirement, missing selection/revision overflow and fixed profiles.
All six groups passed within the nine desktop tests on the approved retry below.
A newly prepared
`native/scripts/normal-gpu-settings.mjs` tests a real default/common-only normal
binary and isolated copied synthetic vault. It refuses to proceed unless the
binary's own build report has no GPU backend. It tests unavailable UI controls,
malicious IPC denial before picker/model access, unsupported discovery revision
retirement, navigation, lock/reunlock and original fixture preservation. It does
not inject successful GPU inventory or claim hardware acceptance. A result file
is written only after graceful owned-process closure.

Next scheduled work still needs the WASM bundle, a normal candidate build and a
new manifest before running the no-model harness; CPU tests and WASM Clippy alone
do not produce accepted UI artifacts.
Real CUDA build/link, flagged discovery, pinned-model generation/checked/embed/
rerank, cancellation and GPU proof remain separate gates. Do not reuse the older
CPU executable or partial CUDA artifacts as acceptance of this integration.
The root-maintained [next GPU checkpoint](NEXT_GPU_ACCEPTANCE_20261121.md) records
the cross-tree scheduling and historical build boundaries separately.

### First CPU validation: stopped at configuration failure

The explicit CPU2 transfer ran the first default test command under a 600-second
supervisor. Source was `554e91d4`; checkout `1cffd6d9` adds only the root's checkpoint
document, verified before admission. Cargo PID 1872/tool session 17062 exited 101
after 90.03 seconds (supervisor 90.157 seconds), with zero tests executed. All
later no-default/Clippy/WASM commands were skipped. CPU2 was released immediately;
no repair or retry occurred under that grant.

The fresh native CMake compiler probe chose `Configuration=Debug` and actual
`CL /MDd` despite generic CFLAGS containing `-MD`. The unchanged forced
`model_file_crt.h` correctly rejected it with C1189: dynamic non-debug application
CRT is required. The proposed environment-only retry adds
`CMAKE_MSVC_RUNTIME_LIBRARY=MultiThreadedDLL`, already accepted/forwarded by the
existing build policy. Actual probe commands must confirm `/MD` before accepting
that correction; no guard, source or cache was weakened or deleted.

Evidence is preserved under
`native/artifacts/gpu-integration-cpu-554e91d4/{status.json,default-tests.log}`.
All captured production/Cargo/UI/lock hashes and three historical executable
hashes match before/after. The owned Cargo process was terminal and absent on
the subsequent read-only check. This is a configuration failure, not a failed
Rust unit test or accepted integration build.

### Environment-only retry: CPU/WASM checks passed

Root approved one new 600-second window with only
`CMAKE_MSVC_RUNTIME_LIBRARY=MultiThreadedDLL` added. Source/guard/dependencies were
unchanged and no cache was deleted. Actual new C and C++ ABI probe command lines
contain `/MD` and the forced FILE CRT header; both succeeded. The cache records
MultiThreadedDLL. Configuration evidence and hashes are retained separately from
the original failed `/MDd` attempt.

Tool session 57573 completed successfully in 446.484 seconds. All commands exited,
all recorded Cargo PIDs were absent on the read-only final check, and CPU2 was
released before documentation. Results:

| Check | Result | Supervised duration |
| --- | --- | ---: |
| Default inference/desktop/observation tests | 31 + 9 + 8 passed; 1 compile-fail doctest passed | 168.157 s |
| No-default inference tests | 11 passed | 10.015 s |
| Strict all-target Clippy, default three packages | exit 0 | 172.125 s |
| Strict all-target Clippy, no-default inference | exit 0 | 10.000 s |
| Strict all-target WASM UI Clippy | exit 0 | 86.031 s |

No Rust fixes were needed. Existing dependency `cc::Tool::env` and disabled-Mtmd
warnings remain; owned `-D warnings` checks do not certify a warning-free vendor
crate. No normal executable, Trunk bundle, CUDA feature, device query, model or
native UI was run. `native/target/release/loklm-native.exe` and both recorded
historical document-chunk executables are byte-identical before/after, as are
all captured production/Cargo/UI/lock inputs.

Evidence:
`native/artifacts/gpu-integration-cpu-554e91d4-attempt2/status.json`, per-command
logs and `validation-summary.json` (actual ABI command lines and CMake hashes).
The source commit remains `554e91d4`; admitted checkout `1cffd6d9` added only the
root checkpoint document. Terminal checkout `d86126f4` additionally contains the
root's packaging-only commit. The exact path delta is recorded, and neither
checkout change altered any compiled input. The earlier failure is preserved.

Root approved and executed the following 10-minute CPU2 scope after explicit
resource transfer, with the CRT environment correction above. It used release
`native/target` in debug mode only, with
`CARGO_BUILD_JOBS=2`, no CUDA features, and process-local
`LIBCLANG_PATH=C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native`:

```text
cargo test --offline --locked --manifest-path native/Cargo.toml -p loklm-inference -p loklm-observation-tests -p loklm-native -j2
cargo test --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --no-default-features -j2
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-inference -p loklm-observation-tests -p loklm-native --all-targets -j2 -- -D warnings
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --all-targets -j2 -- -D warnings
```

Then use process-local `CARGO_TARGET_DIR=<release>/native/target-wasm` for:

```text
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-ui --target wasm32-unknown-unknown --all-targets -j2 -- -D warnings
```

Stop the owned command tree at the first unexpected failure or deadline. A new
vendored CPU bridge may rebuild; historical 1m50 bridge timing is not a total-build
guarantee. These commands do not rebuild normal `target/release` binaries or
Trunk/dist output. A later normal candidate should use a new isolated target and
manifest in a separately bounded window. No wall-clock deadline grants execution.

## Isolated release build checkpoint

On 2026-11-21 the sequential 15-minute build grant stopped on its first failure
after 216.109 seconds. Source checkout was `a6a18718`; all captured compiled
inputs and historical executable hashes stayed unchanged. The supervisor and
both owned build processes exited, and CPU2 was released before this writeup.

`trunk build --release --offline --locked` passed in 36.062 seconds using the
existing `native/target-wasm`. Its new bundle is retained in `native/dist`, with
the previous bundle backed up under
`native/artifacts/gpu-integration-build-a6a18718/previous-dist`. The WASM SHA256
is `1a2e85c7ac2a3dde88fb0471e2060cbc07bdd1dd304b72454d1548031f6e0fbc`;
the JavaScript SHA256 is
`0b8fcf28ecf9be6ac3eaad645a34751316db95c3fda5e6b63b93ebd00a996aaf`.
Original CSS hashes, generated HTML and all bundle files are recorded in the
supervisor's `status.json`.

The following default/common-only command used the new isolated target
`native/target-gpu-integration-release-20261121` and exited 101 after 178.422
seconds:

```text
cargo build --offline --locked --manifest-path native/Cargo.toml -p loklm-native --release -j2
```

The process-local environment retained two Cargo/CMake jobs, the reviewed
libclang path, `CMAKE_MSVC_RUNTIME_LIBRARY=MultiThreadedDLL` and offline mode.
Actual CMake C ABI probe output shows `/MD` and the forced CRT header. The probe
compiled, but MSBuild FileTracker then reported `FTK1011` creating
`link-cvtres.read.1.tlog` and `link-cvtres.write.1.tlog` beneath the deeply nested
new target. This is a tracker-path failure, not a CRT assertion failure. A
shorter isolated target is the proposed next diagnostic; it requires a new
scheduled build grant. No source, guard or dependency repair was attempted.

Evidence is retained in
`native/artifacts/gpu-integration-build-a6a18718/{status.json,wasm.log,normal.log}`.
There is no accepted normal executable or normal build manifest from this
attempt. Native Settings acceptance, CUDA compilation and actual GPU execution
remain unrun. No device query, model load or native UI was launched.

The separately granted normal-only retry used the new external task-local target
`C:/Users/denys/AppData/Local/LokLM-build-cache/loklm-g1`, leaving the failed target
intact. It passed in 367.984 supervised seconds (Cargo reported 6m05s), with no
source/environment change beyond the shorter target. No Trunk rerun occurred.
The reused bundle and historical executables remained byte-identical. Both
actual C/C++ ABI probes passed with `/MD` and the forced CRT header; eight actual
native compile command logs also include both. CMake records CUDA, Vulkan,
Metal and OpenMP OFF. The earlier 262-character tracker failure is preserved.

New executable: `C:/Users/denys/AppData/Local/LokLM-build-cache/loklm-g1/release/loklm-native.exe`,
16,503,296 bytes, SHA256
`49757ea7cf303729d92d847aa45b997e4d20ca1871ba6cc20f9d66a7b8d564cc`.
Its manifest is
`native/artifacts/gpu-integration-build-a6a18718-attempt2/normal-build-manifest.json`
(SHA256 `476b9ad0c420206f3fccf67cd74fa878e405fb0e06cb1c9d1cd0791e80157759`).
`build-provenance.json` beside it records actual native commands/cache hashes.
The application source remains `554e91d4`, WASM build checkout `a6a18718`, and
normal admitted checkout `988fd104`. Terminal checkout `b552b384` differs only
by the root's packaging documentation and ignore entry for preserved build
output. All recorded compiled inputs and lock hashes remained unchanged.

CPU2 was released immediately after completion; no Cargo/rustc/CL/CMake/MSBuild
process remained in the subsequent read-only inventory. The manifest describes
a normal common-only build, with no compiled GPU backend, and explicitly marks
native UI acceptance and GPU execution pending. It is not an installer or a
hardware acceptance result.

The separately granted no-model Settings harness then passed all five phases in
15.031 supervised seconds against this exact manifest/executable. It verified
the actual common-only unavailable-backend message and disabled controls,
missing/stale/wrong selection IPC denial before picker access, unsupported
discovery retiring its server revision, workspace navigation preserving
documents/history, and lock/reunlock without stale selection. Browser errors
were empty. The harness closed the native app and CDP gracefully; subsequent
process inspection found no owned app, profile WebView or node process. The
native/browser slot was released before screenshot review.

Both saved screenshots were inspected: the original Settings layout and text
are readable without clipping at the captured size, with the expected disabled
controls. They are byte-identical before/after reunlock (SHA256
`03b76f3009b96ae79cd2d39a0faa3c56291213c8fe8d0f58c7e65d671965bc30`).
No successful device data was fabricated, no native GPU enumeration succeeded,
and no picker, model or GPU operation was run. Runtime acceptance covers only
the explicit unavailable-backend and state boundaries of this normal build.

Frozen evidence:

- `docs/migration/evidence/windows-gpu-common-executable-20261121.json` records
  the exact executable, all 2,171 tracked input hashes and nine bundle hashes.
- `docs/migration/evidence/gpu-common-build-provenance-20261121.json` records
  actual C/C++ commands, CRT/backend configuration and retained failed attempt.
- `docs/migration/evidence/native-gpu-settings-normal-20261121.json` records
  the five runtime phases, supervisor exit, closure and inspected PNG hashes.
- `docs/migration/evidence/normal-gpu-settings-unavailable.png` and
  `docs/migration/evidence/normal-gpu-settings-reunlock.png` preserve the views.

## Manual testing

1. After a compiler slot is granted, build/test the default desktop and WASM UI
   with the existing reviewed libclang/MSVC environment, offline locked packages
   and two jobs. Preserve historical binaries and record a new normal manifest.
2. Set `LOKLM_NATIVE_BUILD_MANIFEST` to that new normal/common-only manifest and,
   in a no-model native slot, run `node native/scripts/normal-gpu-settings.mjs`.
   Inspect both screenshots. Expect unavailable controls, bounded IPC failures,
   unchanged fixture/history data and no device or model initialization.
3. In a separately approved GPU-feature build/window, Find GPUs and explicitly
   choose one. Require a fresh matching backend/registry snapshot; free memory
   must be shown as an observation. Select again and verify old models unload.
4. Load each pinned profile separately. Expect “Model loaded” only after native
   admission/placement and a current Ticket. Verify wrong/stale revisions and
   workspace requests fail before picker access; inspect actual execution proof
   during generation, checked generation, embedding and reranking separately.
5. Cancel discovery/loading, lock during work, switch workspaces and reopen the
   app. No stale choice or loaded-state reply may reappear; choose again after
   lock/workspace change. Existing persisted documents/history/vectors must
   remain intact. Do not claim successful GPU execution from a loaded-status dot.
