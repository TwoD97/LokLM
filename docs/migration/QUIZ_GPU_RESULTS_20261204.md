# Quiz GPU results on the reinstalled machine — 4 December 2026

Follow-up to QUIZ_GPU_RESULTS_20261202.md after the Windows reinstall and the
original-profile change (QUIZ_GENERATION_PROFILE.md). The normal Quiz build and
the six no-model UI phases passed again, and the real-model run r7 passed all
four runtime phases. Actual GPU Quiz **factual acceptance remains failed**: the
English deck was generated in German, and only one of six questions is both
fully grounded and in its deck language. Raw synthetic evidence and hashes are
under `evidence/quiz-gpu-20261204/`; no vault, WebView profile or private data
is included.

## Environment

Reinstalled host (user changed), RTX 5090, CUDA 13.3.1 (nvcc 13.3.73),
Rust 1.95.0, trunk 0.22.2, wasm-bindgen 0.2.130. The pinned Qwen3.5-4B Q4_K_M
model was not present on any local disk and was downloaded from the installer
manifest URL; its SHA256 matched the pinned
`00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4`
(2,740,937,888 bytes). Commit 3c24a819 re-pinned `pinned_rust.py`,
`preview_validation.py`, their tests and the two Quiz harness scripts to the new
profile; other lines' scripts still carry the old user path.

Two build attempts failed for environment reasons and are not retained:
r12 stopped in MSBuild's `CUDA 13.3.targets` with an empty `CudaToolkitDir`
because the launching shell predated the CUDA install and lacked
`CUDA_PATH_V13_3`; r13 compiled the CUDA backend but its inference test binary
exited with `STATUS_DLL_NOT_FOUND` because the CUDA `bin` directories were
missing from that shell's PATH. Both variables come from the system environment
in a fresh shell; the supervisor itself sets neither.

## Build r14, normal r4, GPU r7

Source `3c24a81985e9d14e82d8936e1e3155601c7c9552` passed 60 core (1 ignored),
2 host UI order, 33 inference and 18 desktop tests, strict application Clippy,
release WASM and the normal CUDA build in 222.75 seconds (compile artifacts
were warm from r13). Sources stayed fixed, the old preview stayed unchanged
and zero build processes remained. Normal executable: 57,123,840 bytes, SHA256
`0e72ef142541b7624c522cd5a6b704563f2532b2cd0b14b53792a837339b2d20`.
Build manifest SHA256:
`c999443aedde5d4e06f5988d3cd14e5c157c8c2e1244f41388a1b8f4cf711587`.

The synthetic fixture was re-exported from this source. Its vault bytes equal
the r6 fixture (`60db0975…`); the SQLite metadata file differs (`92c761ba…`).

Normal UI r4 passed all six phases in 24.453 seconds with zero owned processes
and an inspected readable German results screenshot (3/3).

Actual GPU r7 passed all four runtime phases in 65.906 seconds: owned picker,
CUDA load (2,729,969,664 weight bytes placed on CUDA0, 33 layers requested,
full offload not proven by status), English and German generation with
citations and persisted scoring, cancellation and lock retirement, and the
spawned child exit with code zero. Harness source pins stayed unchanged and zero
owned processes remained.

## Independent factual review of r7

Six questions were generated (en deck 4, de deck 2; r6 had 5 and 4). All six
answer keys select the intended fact, all six selected options, explanations
and citations are supported by the captured source, and there are no duplicate
facts or stems. Two defects stop acceptance:

1. **Language.** All four questions of the `en` deck are German. The fixture's
   application language is `de`, and since the profile change the unit session
   uses the a38ea025 German standard system prompt, which opens with "Antworte
   immer auf Deutsch … antworte ausschließlich auf Deutsch". The model followed
   it over the English unit prompt. By construction this is the original
   session configuration (application language governs the system prompt, the
   deck language only the unit prompt), but the Electron app was not run to
   confirm it behaves the same, and r6 with the previous prompt produced
   English for the same deck.
2. **Stem grounding.** German question 8 asks about a "BETA-2" project; the
   source only has BETA-62. Key, option and explanation are otherwise correct.

Counting the r6 way (language ignored) r7 is 5/6 fully supported versus 7/9
in r6; counting language, only German question 9 (budget 900 euros) is a fully
accepted item (1/6; r6 9/9 language-correct). English coverage is four of six
source facts (start day and delivery day untested), German two of six.

This is a same-source single-run observation on a different machine, model
copy and executable. R5 (5/11) and r6 (7/9) stay as recorded. No answer key,
option or prompt was rewritten in this run. Prompt token counts are not exposed
by the normal Quiz IPC or the harness, so the profile document's estimate was
not measured. Factual quality, the application-versus-deck language policy,
wider document coverage, GTX 1080 Ti performance and full rewrite acceptance
remain open.

The independent review SHA256 is
`9e500d019a7a54fb74763825978d01c26f5117273dea5d597707867d0f719755`
(`evidence/quiz-gpu-20261204/r7/independent-quality-review.json`).

## Manual testing

1. Open a fresh shell (so `CUDA_PATH_V13_3` and the CUDA `bin` directories are
   present), run `build-quiz-preview.py` into a new output directory and check
   `result.json` reports `passed`, `source_unchanged` and the executable hash.
2. Export the fixture with the ignored `export_synthetic_normal_quiz_fixture`
   test into a fresh directory, then run `supervise-quiz.py` and
   `supervise-quiz-gpu.py` (plan first) with the pinned model path, the full
   source commit and the build manifest SHA256.
3. Read `ui/quality-review-en.json` and `-de.json` against `ui/source-*.json`:
   check every stem, option, key, explanation, citation and the language of
   each deck before claiming any factual result.
