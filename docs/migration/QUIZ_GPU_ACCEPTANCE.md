# Normal Quiz real-model acceptance

Current status: three actual attempts stopped in picker/admission handling;
successful model loading and Quiz generation remain unproven. The r3-backed
picker correction below is source/mock-tested only and awaits a separately
granted runtime attempt. Earlier source-preparation evidence is retained below.
It does not replace `normal-quiz.mjs`: that seeded no-model UI harness is unchanged.
The new source uses the same explicitly prepared synthetic fixture, copied into a
fresh private vault. No original fixture bytes, user vaults, schema or production
GPU/picker APIs are changed. Only an explicitly assigned native/GPU slot may run it.

## Owned files and compatibility boundary

- `native/scripts/normal-quiz-gpu.mjs`: real normal-binary dispatch, generator load,
  source creation, DE/EN generation, citation reads, attempts, score persistence,
  admission probes and cancellation/lock evidence.
- `native/scripts/quiz_model_picker.py`: narrow Win32 OS picker driver. Exact
  spawned app PID, exact `Select Qwen3.5-4B-Q4_K_M.gguf` title, unique visible
  `#32770`, empty or exclusively same-PID owner chain, filename Edit/Combo ID and enabled
  Open Button ID 1 are required. It writes the already hashed absolute path,
  reads it back exactly, revalidates ownership/handles, then invokes Open.
  No keyboard, focus, clipboard, coordinates, general UI automation or picker
  bypass. Unsupported filename controls still fail closed; r3's exact 1148
  Edit/ComboBox/ComboBoxEx32 hierarchy is now recognized. Successful selection
  remains untested. The helper is an owned descendant of the supervisor Job.
- `native/scripts/supervise-quiz-gpu.py`: passed normal CUDA binary and explicit
  full source commit plus coordinator-approved build-manifest SHA256,
  executable/model hashes, fresh output, explicit registered
  CUDA device and 120–1800 second runtime budget. Uses the shared Job runner;
  no compiler probes/build or model downloads.
- `native/scripts/preview_validation.py`: additive keyword arguments
  `run_owned(..., model_execution=False)` and
  `run_native(..., model_execution=False, limit=NATIVE_LIMIT, source_pins=None)`. Existing no-model
  callers retain their flags, phase order, argv/env and bounds. Model supervision
  passes true explicitly, with a 45-second cleanup allowance beyond the inner
  deadline. Existing host RAM admission/stop thresholds and Job teardown remain.
  Optional separate harness source pins are verified before admission and after
  cleanup; a changed/missing source fails acceptance. The GPU wrapper pins its
  own script, JS harness, pure assertions, picker, shared runner, pinned_rust and
  Job helper. These current harness bytes are not called historical build bytes.
- `native/scripts/test_quiz_gpu_harness.py`: pure/mock ownership, ambiguity,
  unsupported controls, filename readback failure, ownership change, deadline,
  plan purity and model flag/cleanup contracts.
- `native/scripts/quiz-gpu-assertions.mjs` and its dedicated Node test: pure
  non-ready atomic-publication and final ready-count checks, no app imports.

## Evidence and limits

The pin is Qwen3.5-4B-Q4_K_M.gguf SHA256
`00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4`.
The harness requests the actual inventory, selects the explicitly supplied CUDA
registry index, loads generator through normal production IPC and the real OS
picker, and retains the actual 33-layer load-placement report. Build manifest
hash, source commit, inference/Quiz source hashes, native process log and complete
parsed progress/response receipts identify the implementation used.
The explicitly approved manifest hash binds the build receipt's actual source
map, including any dirty-but-stable build inputs. HEAD and `source_unchanged`
alone do not prove a clean build or bind those inputs to the named commit.
The coordinator must review the concrete receipt before supplying its digest;
this harness does not infer that approval from the commit label. The manifest is
read/hash-checked as one byte snapshot in the supervisor and rechecked by the JS
harness before app launch. Current harness before/after pins are recorded
separately in `supervisor.json`.

Normal Quiz IPC does not export the inference layer's per-decode GPU report. Its
internal decode admission/proof checks are not independent instrumentation from
this harness. Load placement is explicitly not labelled kernel/full-offload proof.
The supervisor reports model execution enabled even for a failed model attempt;
actual dispatch/progress records distinguish how far that attempt reached.

Two authored synthetic fact documents (DE/EN) are saved through the existing
`save_translation` source-commit/index API, explicitly as fixture preparation;
no model-generated translation claim is made. Actual Quiz create/generate and
poll responses are retained. Each generated source chunk is resolved through
real Source IPC and must belong to that language's document. Questions, options,
model-labelled correct answer, explanation and exact cited text go into
`quality-review-en.json` and `quality-review-de.json`, with blank reviewer fields.
Scoring selects the model's own `correctIndex`: this proves persistence/scoring
mechanics only. It cannot prove the answer, distractors, explanation or language
is correct. Success remains `mechanics_passed_quality_review_pending`.
Every observed pending/generating/failed poll must expose zero questions and a
zero stored question count; observations are retained before assertions. Ready
polls and the final reply/fresh persisted read must have matching nonzero counts.
A run with no non-ready observations is labelled timing-inconclusive, not
atomic-visibility coverage. These sampled checks cannot prove the absence of an
unobserved transient.

During the EN generation's `starting` event the harness sends a stale-revision
delete, foreign-workspace GPU selection, current-workspace selection and invalid
target workspace selection. Rejections must be actual semantic admission errors,
not malformed protocol payload errors. Each records before/after operation,
epoch, stopping flag and timestamps. The valid generation must still publish a
ready deck. Each individual probe whose before/after samples do not enclose the
same live job is labelled timing-inconclusive; final ready alone is not overlap
proof. The build must include the reviewed workspace/delete lifecycle fixes.

Separate real jobs request exact-operation cancellation and lock on the first
`unit` event. Both must fail generation without a done event/ready publication;
after job retirement (and real unlock/reconciliation after lock), the deck must
be failed with zero questions and no completed attempts. A publication that won
the race is a failed cancellation test, not silently counted as coverage. This
is cancellation at unit announcement, not proof of interruption within a CUDA
kernel. API-started generation does not exercise renderer progress retirement;
the unchanged seeded native harness covers held completed-response UI retirement.

The harness drives production IPC through the real WebView; generated-question
play/score here is an API path. The seeded harness separately exercises practice,
test navigation, keyboard, reveal, UI results, source reader and restart.
No broad quality/parity or performance claim follows from either harness.

## Manual testing (only after coordinator assigns the slot)

1. Finish the normal CUDA build and the seeded no-model Quiz native acceptance.
   Prepare a fresh fixture using the existing explicitly scheduled ignored
   `export_synthetic_normal_quiz_fixture` test. Confirm no other owned compiler,
   model or GPU task is running. Use the already known absolute pinned model path
   and explicitly reviewed registry index; do not discover credentials/models.
2. Inspect the side-effect-free plan:

   ```text
   python -B native/scripts/supervise-quiz-gpu.py --build <passed-build> --fixture <prepared-fixture> --output <fresh-output> --model <absolute-known-Qwen3.5-4B-Q4_K_M.gguf> --registry-index <reviewed-index> --source-commit <full-build-source-commit> --build-manifest-sha256 <approved-result.json-SHA256> --seconds 1200 --plan
   ```

3. In the granted slot, run that command without `--plan`. Expect the real owned
   file picker to select only the exact pinned file. A missing, foreign, ambiguous
   or modern unsupported picker must stop without entering another window.
   Preserve the first failure and use a new output directory for any later run.
4. Inspect `supervisor.json`: model_execution true, no leftover owned processes,
   phase exit success and cleanup complete. Inspect `ui/result.json`: successful
   mechanics state, fixture unchanged, actual load report, DE/EN receipts,
   cancellation/lock records and every admission probe's overlap classification.
   An inconclusive overlap is still an open acceptance case.
   Also require `harness_source_unchanged:true` and inspect its independent
   before/after source maps against the reviewed harness revision.
5. Review each quality JSON against the exact authored and cited source: language,
   stem, all four options, uniquely correct supported answer and explanation.
   Record a separate review artifact; do not alter captured model/source evidence.
   Both manual quality acceptance and actual OS picker compatibility remain open
   until these steps have genuinely run.

## Source-only checks

Initial source commit `ab910afd` passed nine dedicated synthetic tests and 17
shared tests. Independent source review then found the missing partial-publication
assertion and the commit-only provenance gap; that historical source is preserved.
The follow-up passed 11 dedicated synthetic tests (0.050 seconds), 17 shared
tests (0.067 seconds), and five pure Node publication tests (90.9871 ms).
No Win32 or subprocess calls were executed by those mocked tests. Shared checks
include exact Translation phase argv/env/order and cleanup.
Node syntax check passed; no app/model/provider was imported or executed by it.
`git diff --check` also passed. No compiler/model/Argon2/native app was run.
The shared runner's captured pre-edit SHA256 was
`c43cc3f76896cf9fa118ec673613fdab0d754b138a51b1289e134852e8fd69af`;
its initial `ab910afd` SHA256 was
`43f7fbabba5c489cb4168146c5b0f6fb9c82b606ae21ba6c6d57d0085ef6245b`.
After the reviewed source-pin follow-up it is
`c947ea5805c1f8da6ffe8c1044a426e0fa1b485349df09bf3b3a9661ad7df1b8`.
The unchanged seeded `normal-quiz.mjs` SHA256 is
`619248e4c147000a34a9c1bc34cf5e682e56edbc0e4021d9c20f6649333425aa`.

## First native attempt and scoped supervisor repair

Coordinator evidence from the first actual main-tree GPU attempt is preserved:
the owned picker timed out after 30 seconds, BEFORE the recorded host sleep
interval 06:05:40–06:50:36. The attempt later reached its whole 1245-second
supervisor deadline and released all owned processes. No loaded model was proven.
Sleep cannot explain the earlier picker mismatch. That first failure is not
replaced or reclassified by the following source-only repair.

Actual build/native owned jobs now acquire
`SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED)` on the supervising
thread and restore its returned previous state after Job cleanup in `finally`.
API acquisition/restoration failures fail the report. Import and `--plan` do
not load/call this Windows binding. No display, away-mode or power-plan request
is introduced. This prevents idle system sleep while the owned job is active;
it cannot prevent manual sleep. The primary contract is
[Microsoft SetThreadExecutionState](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate).

Picker admission remains exact and unchanged. Failed picker runs emit a bounded
snapshot of at most 16 top-level windows owned by the spawned app PID, with
256-character captions and at most 128 control metadata records each. PID is
checked BEFORE any top-level caption read. Foreign captions and all child text
(including file-list contents) are excluded. Controls expose only handles,
class/ID, visibility/enabled state and bounded parent metadata. Unsupported
layouts still fail; this diagnostic does not authorize a picker bypass.

The actual `load_model` response/rejection is observed and written independently
to `load-model.json`, even while the picker remains pending. A pending result is
recorded as pending rather than inferred success/failure. `picker.json` retains
the helper diagnostic. `failure-before-cleanup.json` is written before modal
close attempts; `result.json` includes final cleanup state. Close dispatch,
app exit, browser close, native log closure, fixture verification and report
writes have separate short bounds. The harness explicitly exits after reporting
so pending IPC timers cannot retain it indefinitely; the supervisor remains
responsible for terminating every remaining owned descendant.

Only lightweight mocks/static checks ran for this repair: 19 shared Python
contracts (0.066 seconds), 14 picker/GPU contracts (0.028 seconds), four exact
extracted JS lifecycle-helper tests (89.2319 ms), Node syntax and diff checks.
No Windows power/picker API, compiler, native app, model or GPU was executed.
The earlier application pagination commit `969ad66` is preserved, and main's
frozen application build/source is untouched.

Repair source hashes (before → after, working bytes):

- preview_validation.py:
  `c947ea5805c1f8da6ffe8c1044a426e0fa1b485349df09bf3b3a9661ad7df1b8` →
  `fbf997e142e69d49957c1282cc92516a8198614c6f6f718133ae542a2c40b1d8`
- quiz_model_picker.py:
  `e68dc50abbf2d86104e37f57495ccff62bd44f5bae8915958aabffa16574dc3b` →
  `8530376f2383e0779a726505ce745cd94ebb94af30df9209b7c8590028a221b6`
- normal-quiz-gpu.mjs:
  `5f45f6302b8554dbeb38e797505e061338efaa274cf409f3626a048f839beeac` →
  `40c92693bda449f3d93858960581ba073e888af2efe9f835d3bfb01304d2c092`

For the next separately granted runtime attempt, first inspect the owned-window
snapshot and independent load result if selection still fails. Preserve that
attempt; do not broaden control admission until its actual metadata explains
the mismatch. Require supervisor `execution_state.restored:true` and zero owned
processes after cleanup. Manual sleep remains outside this guard's guarantee.

## r3 observed ownerless picker and filename hierarchy

The r3 attempt failed after 23.797 seconds and released all owned processes.
Root's prior `0d2f2536` class-buffer repair remains intact. Its actual hidden
self-owned STATIC-window diagnostic had shown GetClassNameW's 32768-character
buffer returning ERROR_INSUFFICIENT_BUFFER; the repaired helper uses 512 and
rejects failed/truncated class reads. This follow-up does not alter that fix.

Retained input:
`native/artifacts/quiz-gpu-20261202-r3/ui/picker.json`, SHA256
`77aaddf873a49fca76b7b90823e0293187a2e9af5c0641f694887c5c24402d1c`.
Its nested stdout JSON proves one visible enabled exact-title `#32770` dialog
HWND 723082 in freshly spawned PID 46352 with an empty owner chain. It reports:

- Edit ID 1148, HWND 526498, parent chain `[657566, 526492, 723082]`;
- ComboBox ID 1148, HWND 657566, parent chain `[526492, 723082]`;
- ComboBoxEx32 ID 1148, HWND 526492, parent chain `[723082]`;
- enabled visible Open Button ID 1, HWND 3016900, parent `[723082]`.

The three filename controls are visible/enabled and share PID 46352. The capture
also distinguishes the unrelated address control ID 41477. No file-list text
was read for this decision, and the original r3 evidence remains untouched.

Admission now accepts an empty owner chain only after the existing unique,
visible, exact class/title/spawned-PID match. Every foreign owner still rejects.
The new Edit1148 case requires the exact two parent roles, all three control
IDs 1148, same PID, visibility/enabled state and consistent full parent chains.
A bare Edit1148, reversed/missing/different parent, foreign PID, address field,
duplicate candidate or unsupported role remains rejected. Existing known 1001
and 1152 cases, exact path readback, final ownership recheck and Open ID 1 checks
are preserved. This is a real OS picker compatibility correction, not a bypass.

Only `quiz_model_picker.py`, `test_quiz_gpu_harness.py` and this document changed
in main. Seventeen focused mocked tests passed in 0.033 seconds; diff check
passed. No native/model/UI/Cargo execution occurred in this follow-up. Application
source/build remains frozen; localization commit `969ad66` remains isolated.

Working-byte hashes before → after:

- picker: `9d733d3dc2d3732dab154ac104876690ad0112fa638457298aff594374b0812c`
  → `6f4a016b1641b9e3a688e1cb47ddc03328bd7850c1a2c4cc6a60f1f9d9b674f1`
- focused tests: `054edaa742290dc2b697a0c6dd6da30378588c85f29375d8c9ff9f615db78687`
  → `e2c981e1198b8f36fade28e4914eecf6df1be003b18626d52280f527e43c9576`

Manual testing remains queued: run the existing bounded supervisor in a fresh
output directory using the approved unchanged application manifest. Expect the
exact owned picker to accept the pinned filename, then require an actual model
load receipt before evaluating generation. Any next failure is new evidence;
retain it rather than changing owner/control rules without its actual metadata.

## r5 close teardown receipt correction (harness only)

The original r5 report remains failed and untouched:
`native/artifacts/quiz-gpu-20261202-r5/ui/result.json`, SHA256
`6c87fdffc1cabddb078e73d45da93bf93e5d1fd5f96c9094da32c663f046fa9c`.
It retained all four GPU workflow phases and an empty page-error list, then
`cleanupError = Error: Error: page.evaluate: Target page, context or browser has been closed`.
Its `native.log` is zero bytes (last-write UTC 2026-12-02 08:05:08); no child exit
code was recorded. Supervisor cleanup reached zero owned processes after
148.859 seconds. None of those facts establishes a graceful app exit code of 0,
so this fix does not retrospectively upgrade r5 or its question quality.

The existing no-model `normal-quiz.mjs` ignores close-dispatch rejections and only
requires a non-null exit code. This GPU harness now uses a stricter independent
helper: subscribe to the exact spawned child's exit event before issuing close,
then accept the exact observed Playwright teardown message only when that child
was live at dispatch and confirms exit code 0 without a signal. Both event data
and the child object's final PID/exit state must agree. Prior app exit/page closure,
foreign/changed child identity, nonzero or signal exit, dispatch/exit timeout,
unrelated dispatch rejection, browser-detach failure and log-close failure remain
failures. The bounded supervisor still owns final process-tree cleanup.

New reports retain `closeChildPid`, `closeDispatched`, `closeRequestedAt`,
`closeDispatchError` when present, `closeTeardownObserved`,
`closeTeardownAccepted`, and `childExit` (PID, code, signal, timestamp, observation
source). An observed teardown alone is not acceptance. Existing `gracefulClose`
is true only after app, browser and log cleanup all finish successfully.

Validation: `node --test --test-concurrency=1 native/scripts/test-quiz-gpu-lifecycle.mjs`
passed 15 tests in 94.358 ms; `node --check native/scripts/normal-quiz-gpu.mjs`
and scoped `git diff --check` passed. Tests execute the exact marked helper and
outer close function with fake process/page/browser/log objects, without loading
Playwright, the native app, a model or the GPU. No application, grammar, core,
no-model harness or historical evidence changed.

Working-byte hashes before → after:

- `normal-quiz-gpu.mjs`:
  `86275412c04661613a8c48927001eb31977f5c73f9737860d9453f8998d7dc30`
  → `e3b12cc8cd1ae4cced4aa0573dd3214a9fcd29539a63d56075775b8899232abf`
- `test-quiz-gpu-lifecycle.mjs`:
  `763c7921b137ebd4db5f5623a9ac1273d41b960802f4fd42f93454b7b14b435e`
  → `37b7ee0b3d60a4f1edfbcb8b5044b4404c966395cf8ba0ceb9210c7c5a4ce233`

Manual testing remains scheduled separately:

1. Run the existing GPU supervisor with an approved build/manifest and a fresh
   output directory. Complete all workflow phases, then close normally. Expect a
   matching spawned-child exit-0 receipt and either a normal close response or the
   exact teardown message with `closeTeardownAccepted: true`.
2. Inspect the final report and supervisor receipt. Any unrelated close failure,
   nonzero exit, timeout or residual owned process must still fail the run. Review
   generated question correctness independently; lifecycle acceptance does not
   establish answer quality.
