# Normal Quiz real-model acceptance — source prepared

This separate harness has not run against a native app, Windows picker or model.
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
  `#32770`, exclusively same-PID owner chain, filename Edit/Combo ID and enabled
  Open Button ID 1 are required. It writes the already hashed absolute path,
  reads it back exactly, revalidates ownership/handles, then invokes Open.
  No keyboard, focus, clipboard, coordinates, general UI automation or picker
  bypass. Modern DirectUI/unsupported controls fail closed; actual compatibility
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
