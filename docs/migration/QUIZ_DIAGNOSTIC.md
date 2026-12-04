# Synthetic Quiz r4 diagnostic (prepared, not executed)

This diagnostic makes one actual `Model::load_on_gpu` / `Model::generate_quiz`
call using the synthetic English material from the failed normal-app r4 run.
It prints the existing `UnitResult.questions`, `rejected`, `truncated_tail`,
`prompt_tokens`, and `output_tokens`. It does not expose raw generation text.
An empty accepted set is retained as diagnostic evidence; a completed capture
is **not** successful Quiz acceptance or source/answer correctness evidence.

The original failed run remains untouched:

- `native/artifacts/quiz-gpu-20261202-r4/ui/generation-2.json`, SHA256
  `929514e815e1e6a7bd704b045cbf85301a01848ea8c4f205aa00b041423dbbda`.
- Original `ui/source-en.json`, and the byte-identical copy at
  `docs/migration/evidence/quiz-diagnostic-r4-fixture/source-en.json`, SHA256
  `ca279508adefbac2ce3aa99fab6d8e8f7a28e23f9e2c7ae62899743875f96315`.
- r4 emitted one planned unit, `ALPHA-47 project`, document/chunk ID 3, then
  `QUIZ: No accepted questions or question limit exceeded`. No rejected-candidate
  diagnostics were exposed by the app. No cause is inferred from that error alone.

The example preserves the captured document title, source bytes, chunk ID/order,
headings, page bounds and language. It invokes actual `plan_quiz` and
`prepare_unit`, logs that resulting unit/plan, then invokes `generate_quiz` once
with `Language::En` and an empty accepted-stem list. The captured source is
synthetic, including the other synthetic document metadata in the receipt.
The public document IPC omits stored `token_count`: **59 is derived**, using the
store's `ceil(pre_storage_utf16 / 3.5)` formula on the unchanged ASCII/no-NUL text.
An encrypted-store read has not independently verified this field. Do not claim
every stored field was captured or verified identical. The one-unit title and
prompt are generated with the production planner; its only chunk is not split.

Production prompt, schema, grammar, parser, token budget (2624), closed-think
framing, penalties, admission, ticket, mutex and per-decode GPU checks are
unchanged. Since QUIZ_GENERATION_PROFILE.md the example passes the explicit
English application language as the original session system prompt language and
records `system_language` in its input receipt. No utility-generation substitute, retry, fallback, model download,
private input, production DB access, or answer repair exists in the example.
If the production method errors before returning `QuizGeneration`, the example
records that error and explicitly marks counts/raw unavailable.

## Scheduling and exact commands

Source preparation grants no compiler or model slot. The coordinator must
schedule each phase separately; a successful build never starts the model.
Run from `C:/Users/denys/orca/workspaces/LokLM/loklm-gpu-document-refresh`.

Build planning (side-effect-free; no compiler/OS Job/model):
First set `$reviewedSourceCommit` to the coordinator-reviewed full commit that
includes the provider-schema correction and this diagnostic. The old normal
build establishes package configuration only; it does not certify new source.

```powershell
python -B native/scripts/validate-quiz-diagnostic.py build --build native/artifacts/quiz-native-validation-20261202-r9 --build-manifest-sha256 76c880b4612da1d80aa7e676cfc028b4c8455392549909fcef04aca660d2a041 --source-commit $reviewedSourceCommit --output native/artifacts/quiz-diagnostic-build-20261202-r1 --plan
```

After the coordinator grants the compiler slot, run that exact command without
`--plan`. It performs strict focused Clippy followed by build, using the existing
immutable `build_context`, pinned absolute Rust 1.95 cargo/rustc/rustdoc, offline
locked resolution, one job, affinity 3, shared `loklm-c1` cache, CUDA 120a-real,
libclang and tool paths from the accepted preview. The Cargo arguments for both
phases are:

```text
--offline --locked --manifest-path native/Cargo.toml --target x86_64-pc-windows-msvc --release -j 1 -p loklm-native -p loklm-inference --no-default-features --features loklm-native/gpu-cuda --bin loklm-native --example quiz_diagnostic
```

Clippy adds `-- -D warnings`. The normal package root stays in feature resolution.
The wrapper sets `RUSTUP_AUTO_INSTALL=0` and `RUSTUP_NO_UPDATE_CHECK=1`. It verifies
HEAD matches the explicitly reviewed new commit, rejects tracked native/fixture
changes and untracked native inputs, and records actual compilation-source pins
(including vendor/lock files), example, fixture and supervisor before/after.
The earlier normal-build manifest is not reused as new-source proof. The corrected
provider schema must be in the reviewed commit before scheduling a new build.
No shared source globals or production code are changed.

After a successful build, review its `result.json`, executable hash and unchanged
source map. Assign its **reviewed** SHA256 to `$approvedDiagnosticManifestSha`.
Do not substitute the normal app manifest hash at this step. Then plan runtime:

```powershell
python -B native/scripts/validate-quiz-diagnostic.py run --build native/artifacts/quiz-diagnostic-build-20261202-r1 --build-manifest-sha256 $approvedDiagnosticManifestSha --output native/artifacts/quiz-diagnostic-gpu-20261202-r1 --model E:/Projects/4Ie/LokLM/models/Qwen3.5-4B-Q4_K_M.gguf --registry-index 0 --layers 33 --execute-model --exclusive-gpu-slot --plan
```

Only after the coordinator grants the GPU slot, run without `--plan`.
The existing local Qwen4B SHA is
`00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4`.
Registry index 0 / 33 layers match r4. Loader admission and observed device name
are retained; the slot flag records coordination, not independent workload
inventory or full-offload/performance proof. Actual placement and per-decode GPU
guards remain inside the production loader/generator. Runtime copies the approved
diagnostic executable and checks the existing accepted runtime DLL package.

Both modes reuse `preview_validation.run_owned`: suspended child admission into
an owned Windows Job, memory limits, cancel marker, hidden launch, unconditional
owned-tree termination/wait, and temporary `SetThreadExecutionState` restoration
after Job cleanup. Build is bounded to 1800 seconds, runtime to 600 seconds.
The awake guard does not prevent manual sleep. Runtime is explicitly enrolled
with `model_execution=True`; build is false. Output directories must be fresh.
Failures retain phase logs and `result.json`; no automatic retries occur.

## Manual testing (pending scheduling)

1. Run each `--plan` command. Expect argv/pins/deadline only, with no created output
   directory, compiler, Windows Job, model load or fixture unlock.
2. With the compiler slot granted, build. Expect strict Clippy/build logs, pinned
   executable, `source_unchanged: true`, and zero owned processes after cleanup.
   A changed approved source/receipt must fail before compilation.
3. With the GPU slot granted, run once. Expect `input`, `loaded`, `diagnostic`,
   `complete` JSON records and `diagnostic_captured`; inspect every rejection and
   token count. Zero accepted questions must remain zero in the evidence.
4. On a separately scheduled attempt, create its output `cancel` marker during
   execution. Expect failed/cancelled supervision, preserved logs, zero owned
   processes and restored execution state. An invalid model/fixture/executable
   hash must fail before model launch. Missing enrollment must reject immediately.

These are pending integration checks, not claims from source inspection. No
compiler, native executable, model or GPU was invoked while preparing this slice.
