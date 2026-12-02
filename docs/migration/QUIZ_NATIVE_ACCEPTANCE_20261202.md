# Quiz normal Windows acceptance, 2 December 2026

The normal CUDA executable at source `1b6f2dc3` now passes synthetic encrypted
Quiz persistence and native UI acceptance. This is a bounded feature milestone;
actual generated-question quality, GPU Quiz cancellation and the complete rewrite
are not accepted by these results. The historical installer remains unchanged.

Executable: 57,153,536 bytes, SHA256
`8908232aeebff5e4c4eca5bf79d4fcdbf0db6c64d42fe0646ca184fa7335255f`.
Actual build receipt SHA256:
`76c880b4612da1d80aa7e676cfc028b4c8455392549909fcef04aca660d2a041`.
The receipt binds the full actual source map, pinned toolchain, CUDA sm120a
configuration and executable; a HEAD label alone is insufficient provenance.
It is an RTX 5090 build, not GTX 1080 Ti acceptance.

## Validation

Run r9 passed in 229.625 seconds: 59 core tests, 2 host UI ordering tests,
31 inference tests and 17 desktop tests; strict scoped core/native/WASM UI
Clippy; release WASM and normal Windows CUDA builds. Sources and previous
packaged executable stayed unchanged; all owned processes exited. The existing
upstream cc::Tool::env and disabled-Mtmd warnings remain; dependency-wide
warning-free validation is not claimed.

Public fixture export used the already-built ignored Quiz storage test and the
synthetic encrypted vault. It passed in 0.250 seconds. Native acceptance passed
in 18.782 seconds with no model or GPU initialization, no page errors, two app
launches and zero owned processes after cleanup:

- Actual get/start, incomplete-answer and foreign-workspace rejection.
- Practice keyboard selection, source mapping, score and duplicate finish.
- Test navigation/back/edit/complete submit, results and attempt history.
- A real committed finish response was delayed; lock retired its late UI result.
- Create/estimate, actual missing-model failure, retry and deletion.
- Restart preserved completed receipts; deck deletion cascaded correctly.

The inspected results screenshot has readable scores, attempt rows and source
buttons. English synthetic questions under German UI are intentional. The
English Previous/Next pagination labels on German UI remain a separate original-
reference localization follow-up. No generated question was graded by this test.

## Preserved failures and corrections

The evidence/failures directory retains each earlier failure. r1 was stopped
because an old cached rustup diagnostic was initially mistaken for a fresh
update; its exact cached-byte provenance corrects that interpretation. r2 exposed
an Arc<Model> provider-call mismatch; r3 an invalid encrypted in-memory test
fixture; r4 argument-count Clippy; r5 a view-macro comparison parse; r6/r7 the
unsigned estimate predicate lints. Each was fixed without changing expectations.

r8 passed tests, scoped Clippy and WASM, then Windows slept at 03:46:52 local and
resumed at 05:50:13. Windows System Kernel-Power42/Power-Troubleshooter1 metadata
confirms that interval. The supervisor rejected its 2,400-second deadline after
resume (elapsed 7,644.422 seconds), with zero owned processes. Native compilation
had no completion result. r9 reused the existing cache and unchanged sources;
r8 is not counted as a pass.

## Manual testing

1. Use the existing Windows CUDA development machine and explicit synthetic
   fixture, not personal data. For reproduction reserve one compiler slot and
   run `python -B native/scripts/build-quiz-preview.py --output <fresh-build>`.
   The script selects pinned Rust 1.95.0, locked/offline dependencies and one
   build job. Require passed result/source stability/zero owned children.
2. Export a fresh public fixture with the already-linked `quiz_store` executable:
   `--exact export_synthetic_normal_quiz_fixture --ignored --test-threads=1
   --nocapture`, with `LOKLM_QUIZ_FIXTURE_OUT` set to a fresh directory. The
   bounded root exporter and its hashes are recorded in fixture-export evidence.
3. Run `python -B native/scripts/supervise-quiz.py --build <passed-build>
   --fixture <fixture> --output <fresh-output>`. This launches the normal app
   with an isolated copied vault and WebView profile. Expect six passing phases,
   no page errors, unchanged original fixture and no leftover owned processes.
4. In the synthetic workspace choose Quiz. Start practice, use a number key,
   inspect reveal/explanation and open the cited source. Switch to test mode:
   incomplete submission must be disabled, Back must retain answers, and a
   complete submission must show matching score/history after restart.
5. Create a deck with no loaded model: generation must fail explicitly without
   fabricated questions. Lock while the harness delays a real completed finish;
   its late reply must not reopen the results. Delete a deck and confirm its
   history disappears while unrelated source documents remain.
6. Use QUIZ_GPU_ACCEPTANCE.md separately for actual generation. Its reviewed
   harness requires the immutable approved build-manifest hash and separate
   harness source pins. Model-labelled correctIndex is scoring evidence only;
   review all stems/options/explanations against cited source independently.

Evidence: `evidence/quiz-native-20261202/`. Raw logs, build manifest, fixture export,
UI result, inspected screenshot and earlier failures are byte-preserved. The
artifact hash manifest excludes only itself. No installer was republished.
