# GPU document revision integration

This checkout combines the accepted CUDA desktop base `476ca8cd` with the separately accepted document refresh, replacement and reindex implementation. The integration preserves the donor's exact 2,191 admitted inputs, including its compiled WASM frontend. It changes no dependency versions or engine implementation. The integrated source is currently uncommitted; the base commit alone is not its source identity.

The source transfer is recorded in `evidence/document-revision-integration-20261125.json`. The donor's 26 affected core tests, 13 desktop tests and six native no-model phases remain separate evidence; they do not establish this combined GPU runtime.

## Current validation

- Build attempt 1 stopped before compiler launch because admission rejected the rustup Cargo symlink. No application failure occurred. Evidence is preserved.
- Attempt 2 invoked the already installed, hash-checked Cargo binary directly. It reached its 1,200-second bound during native CUDA compilation: exit 124, zero owned processes, no compiler error, and unchanged source/frontend/historical executable hashes. This is not a completed build.
- Attempt 3 continues from the exact recorded native cache after verifying its full snapshot against attempt 2. It retains the same sources, flags, locked offline graph, two CPUs and 1,200-second bound. This continuation is not accepted until its own terminal report. Read-only inspection confirmed native progress across different CUDA units rather than a restart from the first unit.
- Attempt 3 subsequently reached its limit with all 144 CUDA object files present, but without a complete executable. Its terminal result is exit 124 with zero owned processes and unchanged source/history. Attempt 4 verifies that newer cache snapshot before continuing the remaining native/Rust/link work; neither timed-out attempt is relabeled as a successful build.
- Attempt 4 completed successfully: supervisor exit 0, zero owned processes, 435.672 seconds for this continuation, with source, frontend and historical artifacts unchanged. The preserved CUDA picker-adapter executable is 52,787,200 bytes, SHA-256 `145176ec37a5a440dd72526f9db0c29a737f31ac1a302bbe8c75beddd1032bf7`. Its generated CUDA/CRT configuration passed the recorded checks. This is build evidence only; the two known vendor warnings remain disclosed.
- The separate normal `gpu-cuda` build completed successfully in 140.5 seconds, exit 0, zero owned processes and unchanged source/history. Its preserved executable is 52,784,128 bytes, SHA-256 `c9128508bb60d85ae60b63e9d7d944d703283737474e56829880bcaca0155e56`. It contains no `ui-test` feature.
- `native/scripts/gpu-document-revisions.mjs` passed all five integration phases with three actual GPU-generated answers and six model loads. The supervisor exited 0 in 188.218 seconds including admission/final verification, with zero owned processes, unchanged admission, no forced app closure, no page errors and no unexpected page network requests. Only the existing synthetic file/model picker adapters were enabled for the GPU phases; the final normal reopen used the separate normal executable.

Observed results: the original source produced “seven Euro” with document 1/chunk 1; refresh retired that chunk and its citation while preserving conversation text; asking before reindex returned the required-index error without public output. GPU reindex then produced “11 Euro” with document 1/chunk 2. After encrypted restart the index had zero pending passages and the new answer again cited chunk 2. The normal executable reopened and read the revised source with no model loaded. All three answers used the bounded-128 checked route and real reranking. These are synthetic functional observations, not broad model quality or latency benchmarks.

Durable evidence is recorded in `evidence/gpu-document-integration-20261125/manifest.json`. Original per-attempt evidence remains under `native/artifacts`; timed-out builds remain failures rather than being relabeled as passes.

The focused runtime must prove five phases: initial GPU indexing and unchanged refresh; changed-source retirement and refusal to use stale vectors; GPU reindex with the new answer and citations; encrypted restart preserving the revised index; and a final reopen/read in the separate normal CUDA executable. It preserves actual receipts and model output, with no provider mock, direct database writes or repaired output. Old and new synthetic prices differ so copying an old answer cannot pass the new answer check. The final normal reopen does not automate a physical model or file picker and does not load models.

The original normal CUDA executable and the prior GPU picker adapter remain preserved in `loklm-rust-release`. The new integration is not a replacement installer, full original parity claim, warning-free vendor build, performance benchmark or model-quality evaluation. Physical file-picker operation and full message/routing parity remain separate gates.

## Manual testing

1. Use a dedicated test vault with the integrated CUDA build once its build/runtime gates pass. Select the actual CUDA GPU in Settings and load the existing generator, BGE embedder and reranker. Do not use a personal vault for this synthetic check.
2. Import a small Markdown file containing an explicit fact, index the workspace and ask about it. The answer should cite the imported passage.
3. Choose Refresh without editing the file. It should report that the source is unchanged; indexing again should find no pending passages.
4. Change the fact in the original file, then choose Refresh. The document ID and conversation text should remain; old source links should retire and the UI should request indexing.
5. Ask before reindexing. The app should request an index with the selected embedder instead of answering from the old vector.
6. Index, ask in a fresh conversation and open the citation. Both answer and cited passage should reflect the new fact.
7. Restart, unlock, select the GPU and load the same model profiles. Indexing should report no pending passages; a new answer should still use the revised source.
8. Separately exercise Replace file and forced Reindex through their visible actions. Cancel the picker and try a stale document view: cancellation must leave the stored revision intact, and a stale revision must be rejected and reconciled. These no-model UI boundaries were already covered in the donor; normal OS picker success remains a manual gate.
