# Document revision validation

This isolated checkout preserves the accepted release artifacts. Storage tests
and desktop/UI validation are separate gates; none establishes GPU release or
complete original-app parity.

## Accepted storage gate

`native/artifacts/revision-core-20261121-attempt6/status.json` records 14 document
revision tests, 12 affected import/library/retrieval tests and strict all-target
core Clippy passing. Source hashes remained unchanged and owned processes were
closed. Earlier compiler/lint failures are preserved beside that attempt.

## Desktop caller build diagnosis

The first three bounded desktop attempts compiled the same application source
and stopped at the first build error. Each supervisor records zero owned
processes after cleanup; none executed the desktop tests or launched a UI/model.

1. `revision-caller-20261121-attempt1`: the sanitized environment omitted
   `PROGRAMDATA` and `ALLUSERSPROFILE`. The exact installed `vswhere` reported no
   instance under that environment and the existing VS2022 BuildTools instance
   after adding those inherited system variables. The read-only diagnostic is
   retained with the failure.
2. `revision-caller-20261121-attempt2`: MSBuild's file tracker could not resolve
   CommonApplicationData. A separate Windows/.NET read-only probe returned an
   empty path under the build environment and `C:\ProgramData` when inherited
   `SYSTEMDRIVE` was included. No toolchain installation or source change was
   required. The tracker initializes these paths in the upstream implementation:
   <https://github.com/dotnet/msbuild/blob/main/src/Utilities/TrackedDependencies/FileTracker.cs>.
3. `revision-caller-20261121-attempt3`: CMake's compiler probe selected Debug
   `/MDd`, correctly rejected by the retained FILE-bridge CRT header. Attempt 4
   explicitly uses `CMAKE_TRY_COMPILE_CONFIGURATION=RelWithDebInfo` and
   `CMAKE_MSVC_RUNTIME_LIBRARY=MultiThreadedDLL`, matching the existing approved
   native contract. The guard is retained; no compiler check is bypassed.

Attempt 4 compiled the common native library, wrapper and inference crate, then
stopped at Tauri's `generate_context!`: this isolated tree did not yet have
`native/dist`. Exit 101 and zero owned processes are recorded after 417.75 seconds of work.
No desktop tests or Clippy ran. That missing frontend was subsequently built from the actual UI sources, as
recorded below.
Existing vendor `cc::Tool::env` and disabled `Mtmd` warnings remain distinct from
application lint results. This CPU compilation did not start inference and
cannot establish GPU release behavior. The same existing cache is retained
through the attempts, with no recursive deletion or dependency update.

Attempt 4 also retained `source_after_error: source input set changed`.
A read-only comparison before attempt 5 verified all 2,178 prior input files
byte-for-byte, with no deletions. Exactly four Tauri-generated JSON files under
`native/desktop/gen/schemas` were added, plus the nine actual frontend outputs
from the separate successful build. Attempt 5 admits and pins those files;
`prior-state.json` preserves the earlier failed set audit and the exact input
difference. No historical failure was rewritten as a pass.

## Accepted frontend compilation

`native/artifacts/revision-wasm-20261121-attempt1/status.json` records strict
release/all-target WASM UI Clippy and the actual offline, locked Trunk release
build passing. Owned processes were zero after each command and after cleanup;
source hashes were verified before and after. Total elapsed time was 59.609 s.
The new `native/dist/loklm-ui-cfbad59f40c4e59f_bg.wasm` is 1,444,885 bytes,
SHA-256 `515c8d30176e6ca9af46c8deca18056f76b1b6c59662cab2b9842c56473c4fab`.
This establishes compilation, not layout, picker or native interaction behavior.

The native document-action harness remains unrun and needs newly built
normal/ui-test artifacts plus its source manifest. Follow the numbered manual
checks in `DOCUMENT_REVISION_CALLER.md` after those artifacts are accepted.

## Desktop unit tests after the actual frontend build

Attempt 5 compiled and ran all 13 desktop tests: 12 passed and the pre-epoch
500,001 ns case failed. The test constructed a Windows SystemTime, which has
100 ns ticks, before asserting nanosecond-exact rounding. The production
integer rounding implementation was unchanged. The correction tests the exact
Duration arithmetic directly and separately checks representable OS timestamps,
including 500,100 ns on either side of the epoch.

`revision-caller-20261122-attempt6` passed all 13 tests (0 failed, 0 ignored),
then its Clippy command was interrupted. A large gap in supervisor observations
preceded the shared deadline failure; 10,958.641 seconds elapsed on its clock.
This is not accepted evidence of continuous CPU execution or a completed lint
run. Owned processes were zero after cleanup and source hashes remained stable.
Attempt 7 continues only Clippy against that unchanged source/cache. It does not
repeat the accepted tests or erase the earlier deadline failure.

Attempt 7 completed the desktop all-target Clippy command with exit 0 in
7m 59s. Its supervisor still records **failed**: the successful compiler left
both `vctip.exe` and `mspdbsrv.exe` in its owned Job, and the existing cleanup
helper admitted only vctip. The final Job cleanup closed both and verified zero
owned processes; source pins remained unchanged. This records a successful lint
command, not a successful attempt-7 cleanup gate. Existing excluded-vendor
warnings remain visible and are not described as warning-free upstream code.

The next executable-build supervisor admits only the two exact installed MSVC
helper paths, sizes and SHA-256 hashes, after successful command/output checks.
It still verifies every remaining process belongs to that owned Job before any
termination. No global process-name cleanup is used, no compiler failure is
accepted, and the prior failed report is preserved. Clippy is not repeated.

## Accepted native document-action fixture (2026-11-22)

The two fresh common-engine debug executables built successfully under the
bounded supervisor with zero owned processes after cleanup. They are functional
fixture artifacts, not CUDA release candidates:

- Normal: `native/artifacts/revision-executables-20261122-attempt1/normal.exe`,
  SHA-256 `add9cadbbc2b5af621ba8ecf2364edcf75fdbd92c85b01244ce2466db2887f40`.
- Picker adapter: `native/artifacts/revision-executables-20261122-attempt1/uiTest.exe`,
  SHA-256 `3942bc0f8398bf1e065ad7732e8cf60cf765f751b8641c952ce68f176a3be5f2`.

The first UI launcher failed before launching a fixture because Node's Windows
`--import` argument requires a file URL. Only the supervisor argument changed.
Attempt 2 ran the unchanged native harness successfully, exit 0, no page errors,
and zero owned processes. Its report is
`native/artifacts/native-ui-revisions-v7wmlf/result.json`.

All six defined phases passed: unchanged/forced revisions; real changed source
and missing/restore metadata; stale reader/workspace refusal; late committed
response after reader close; collision and keyboard replacement preserving the
document ID; picker cancellation, normal encrypted reopen and lock denial.
The replacement-reader screenshot was inspected: the new filename/content and
all action labels are readable without clipping at the captured viewport.

The attempt-2 supervisor retains its failed state because its result evaluator
incorrectly expected seven phases. No runtime was repeated to repair this:
`native/artifacts/revision-native-ui-review-20261122/review.json` independently
matches the six exact phase names to the unchanged pinned harness, verifies all
2,191 inputs, both executable hashes, exit 0, empty page errors and zero owned
processes. It preserves the original result, failure, screenshot and their
hashes. `evidence/document-revisions-20261122.json` retains this reconciliation.

Remaining gates: actual OS picker success/permission, generated-document UI,
minimum viewport/dark-theme coverage, production GPU desktop, automatic
background embeddings and full original-app parity. This fixture uses synthetic
copied encrypted data and picker/cancel adapters; it does not prove live model
answers or alter personal documents. Manual steps remain in
`DOCUMENT_REVISION_CALLER.md`.
