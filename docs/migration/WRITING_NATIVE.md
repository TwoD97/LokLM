# Writing service boundary

Original-boundary preparation on 2026-12-01 in the isolated Writing worktree.
Rust compilation/reference tests and strict Clippy passed on
2026-12-01 at `8b62c873`; exact logs/status are in `evidence/writing-language-20261201`.
That checkpoint had no dependency, lockfile, provider, desktop or account-data changes.

## Native integration in progress

The desktop now has a Writing route using the original `writing.css`, all six
modes, ephemeral source/result state, elapsed time and detected-language display.
`write_text` validates empty input before model readiness, uses the captured ELD
and Writing prompt, and calls the loaded selected generator. Session utility
generation uses the existing exact tokenizer budget, observed GPU context,
no-thinking framing, cancellation and lock checks. Since 2026-12-04 its sampler
is the original chat-session profile described below; the ordinary chat,
Translation utility and checked-generation sampler branches are unchanged.

The response is buffered and checked before publication; no Writing draft or
result is stored in the account or conversation database. Source/style changes
clear the result. Rewrite failure preserves an earlier result and the source;
cancel keeps the source and retires late output. Lock unmounts the view. Clipboard
failures remain visible, while replies arriving after lock/navigation are retired.

Remaining original-parity gates include on-demand loading of the configured
provider, configurable providers and actual model rewrite quality. Writing
requires loading the generation model in Settings first and inherits the shared
session prompt described below.

Packaging now inventories the embedded ELD Apache-2.0 notice, modification record
and provenance separately from Cargo dependencies and rejects changed tables or
notices. The existing released preview remains unchanged.

`core::writing` ports the original six DE/EN instructions, exact prompt text,
ECMAScript trimming, UTF-16 input token estimate, 300-token instruction reserve,
128 minimum output allowance and 2048 output ceiling. Output cleanup removes
only the original leading labels and fully enclosing quote pairs under the
original rule. Arbitrary preambles, Markdown, HTML and think blocks are not
silently stripped by this layer. Think removal is the separate original
`generateRaw` responsibility and remains a required native caller gate.

`prepare` takes an explicitly supplied detected language. `detection_input`
retains the original first 2000 UTF-16 units, even if a surrogate pair is split;
it must not be lossily converted and fed to a substitute detector. Original
`detectResponseLanguage` uses ELD 2.0.3's large table and fallback rules. That
detector is now ported as source in `core::language`, with compiler/reference
validation passed. `prepare_detecting_language` uses that port with the original
English fallback. See LANGUAGE_NATIVE.md for data provenance and limitations.
The estimate never bypasses the native
model's exact tokenizer admission or authorizes silent truncation. Session,
model readiness, cancellation, output publication and on-demand GPU loading
remain caller responsibilities, not implemented placeholders in this module.

## Original reference evidence

`capture-writing-reference.mjs` ran the actual original WritingService and
language detector with synthetic provider responses. It captured 12 exact
prompts and 67 service cases: all modes/languages, context limits, BOM/NEL,
astral UTF-16 boundaries, readiness/empty precedence, empty model responses,
echoed labels, enclosing/internal quotes and literal markup. No LLM, app, GPU,
training or network operation ran. Original source equality was verified before
capture; six application sources and all 21 ELD package files are hashed in the
fixture. A second capture added full ELD provenance and preserved every original
case/prompt byte value; the first capture remains in ignored artifacts.

Canonical fixture `native/crates/core/tests/fixtures/writing-original.json`:
299620 bytes, SHA256
`da8eccb79dce9b125f45b4716f17474395a7f7e1617716c6bb5e289b8702c8dd`.
Git attributes preserve its bytes. Three Rust test groups are prepared against
the actual capture passed, alongside two detector test groups. Synthetic provider text is explicitly
not evidence of generated rewrite quality.

## Generation profile parity (2026-12-04)

The original `WritingService.improve` was one `llm.generateRaw(prompt,
{maxTokens, noThink: true})` call on the bundled `LlamaChatSession`
(`WritingService.ts`, `modelsWorker.ts` `llmGenerateRaw`). That session's
system prompt was `llmSystemPrompt`: `buildSystemPrompt(language, depth)` from
`LlamaService`, where `language` starts as the persisted baseline
(`src/main/index.ts`: `basic.answerLanguage` unless `auto`, else the UI
`basic.language`, default German) and is then moved by every chat turn
(`QAService.setLanguage`). The depth is `answerDepthFor`: the full 4B profile
at an 8192-token window is `standard`; the lite 4B is also `standard`. The
worker added `repeatPenalty {lastTokens 256, penalty 1.1, frequencyPenalty
0.15}` with no temperature, so node-llama-cpp sampled greedily and punished only
the last 256 **response** tokens with the newline token removed, never prompt
tokens. This Writing line's reference is the `4651557`/v0.7.4 `prompt.ts`, which
the existing `core::qa::system_prompt` files were generated from; the a38ea025
Quiz prompts differ and are not reused here.

Native changes:

- `Vault::response_language` returns the persisted baseline exactly as the
  original computed it at login; unsupported or malformed values fall back the
  way the organizer locale already does. Per-turn chat switches and the codebase
  prompt mode are not inherited: Writing is stateless and the native desktop
  does not carry chat session language state. This is a documented policy
  difference, not an original behaviour.
- `write_text` passes `qa::system_prompt(response_language, Standard, false)`.
  The rewrite instruction continues to follow the detected text language.
- `Model::generate_session_utility` samples with `Penalties::ChatResponse`: a
  response-window penalties sampler rebuilt each step from the last 256 response
  tokens minus `vocab().nl()`, then greedy, accepting the token once unless it
  is end-of-generation. `generate_utility` (Translation profile) keeps its
  existing chain. The `ResponseWindow` code is the same as the Quiz line's
  `QUIZ_GENERATION_PROFILE.md` implementation so both lines merge to one copy.
- The GPU `writing` example uses the session profile with an explicit English
  system prompt. It has not been re-run; the 2026-12-01 GPU results above were
  produced with the earlier utility chain and are retained unchanged.

Known remaining deviations after this slice: the native path applies its loop
detector and the streaming think filter to the raw output, and never loads a
parked model on demand. Both branches that carry this code (`quiz-profile-20261202`
and this Writing branch) now contain the same `Penalties`/`ResponseWindow` hunks
in `native/crates/inference/src/llama.rs` next to different neighbours
(`generate_quiz` there, `generate_session_utility` and `admit_completion` here),
so merging the two lines needs one manual pass over that file; everything else
is identical content and merges cleanly. The branches were deliberately not
merged here.

## Session, truncation, clipboard and localization parity (2026-12-04)

**Shared session prompt.** Original `QAService.answer` called
`setLanguage(language)` and `setCodebaseMode(codebase)` on the shared provider
before every ask, whether or not the model was loaded, and the checked route
forced document mode. Later Writing calls inherited whatever the last turn left.
Native `Live.session_prompt` now records `(language, codebase)` when a chat turn
reaches generation admission, is cleared by lock, and `write_text` uses it;
before the first turn the persisted answer-language baseline in document mode
applies, exactly as before. Depth stays `standard`. This mirrors an original
hazard: a German session prompt says "Antworte immer auf Deutsch" while the
rewrite instruction asks for the detected text language; the Quiz GPU run r7
observed that conflict for its own prompt. It is retained for parity and must be
weighed in a real Writing GPU review, not hidden.

**Truncation.** Original `generateRaw` returned the text generated so far when
`maxTokens` stopped it, and `cleanOutput` then ran on that text. The native
adapter previously refused any output that reached the ceiling. Session utility
generation now admits it (`admit_completion`); chat and checked answers still
refuse. A trailing incomplete UTF-8 sequence at the cut is dropped by the
existing decoder rather than published as replacement characters.

**OS clipboard.** The view still calls `navigator.clipboard.writeText` during
the click, like `WritingView.copyOut`. If the WebView rejects, it now sends the
exact same text to the new `copy_text` desktop request, which places it on the
Windows clipboard as `CF_UNICODETEXT` through `windows-sys` (already a locked
dependency of the inference crate; `Cargo.lock` gained one dependency edge, no
new package). Text with interior NUL or over 1 MiB is refused; the application
never reads the clipboard. Non-Windows builds return an unsupported error. The
desktop round-trip test runs only with `LOKLM_CLIPBOARD_TEST=1` because it
touches the real clipboard; it restores previous text content. The chat message
copy keeps its existing WebView-only path.

**Localization.** All 25 original `writing.*` strings were captured from
`dict_writing.ts` with Node's native type stripping
(`capture-writing-dictionary.mjs`, fixture `native/crates/ui/tests/fixtures/
writing-dictionary.json`, 3,912 bytes, SHA256
`edab05d980004141fd1ea07951d2050d18b0e14dbaa3b2ac0474fb3cb1e411b9`) and ported
to `loklm_ui::writing_text`. The view resolves them in the account UI language
(`basic.language`, German default, English fallback) that `status` now reports,
including mode labels, errors and the `{mode} · {lang} · {s} s` line. Two
native-only strings exist: the model-unavailable error, because the original
"still loading" wording would be untrue without on-demand loading, and the
"Copied" confirmation that replaced the original icon swap. The sidebar label
and the rest of the shell remain English as in the other native views.

**On-demand loading** was not ported. The original awaited `ensureLoaded()` on
the bundled model path it already knew; the native preview has no persisted
model path, loads only through the explicit GPU picker, and any such load is a
model run that cannot be tested in this CPU-only slice.

### CPU validation of this slice (2026-12-04)

Same pinned toolchain, flags and target directory as the table above; no CUDA
feature, model, GPU, executable or WASM bundle. The strict desktop Clippy run
first failed on two unused imports in the non-test build and passed after they
were removed; nothing else changed between the runs.

| Phase | Result |
|---|---|
| `loklm-core` all tests | 78 passed |
| `loklm-core` strict Clippy, all targets | passed |
| `loklm-core --no-default-features --test writing --test language` | 5 passed |
| `loklm-inference --lib --features engine-llama` (CPU) | 33 passed, including the new completion-admission test |
| `loklm-inference` strict Clippy, lib and examples | passed |
| `loklm-native --features engine-llama` tests | 17 passed (session prompt, request parsing, NUL rejection) |
| `loklm-native` strict Clippy | passed |
| `loklm-native` clipboard round-trip with `LOKLM_CLIPBOARD_TEST=1` | 2 passed once on the real Windows clipboard; previous text restored |
| `loklm-ui` host tests | 12 passed, including the 25-key dictionary fixture comparison |
| `loklm-ui` strict Clippy, wasm32, all targets | passed |

The real desktop was not launched; the localized view, the clipboard fallback
path from the WebView and session inheritance across an actual chat turn remain
to be exercised in a normal-executable run.

### CPU validation on the reinstalled machine (2026-12-04)

Run from this worktree with pinned Rust 1.95.0 (`59807616`), offline, locked,
release, `-j 4`, no CUDA feature, no model, no GPU, no executable or WASM bundle,
in a separate short target directory while another line used the GPU:

| Phase | Result |
|---|---|
| `loklm-core` all tests (storage default) | 78 passed, 0 failed, 0 ignored |
| `loklm-core` strict Clippy, all targets | passed |
| `loklm-core --no-default-features --test writing --test language` | 5 passed (67 Writing cases, 12 prompts, 610 detector cases inside) |
| `loklm-inference --lib --features engine-llama` (CPU) | 32 passed, including the new penalty-window test |
| `loklm-inference` strict Clippy, lib and examples | passed |
| `loklm-native --features engine-llama` tests | 13 passed |
| `loklm-native` strict Clippy | passed |
| `loklm-ui` strict Clippy, wasm32, all targets | passed after the two upstream organizer fixes were cherry-picked |

The desktop test build used the ignored placeholder `native/dist/index.html`.
Nothing here is runtime, model-quality or acceptance evidence; the Writing route
has not been exercised with a model since this change.

## Accepted checks and remaining quality gaps (2026-12-01)

The normal CUDA executable is 56,643,584 bytes, SHA256
`d3a4c5760cd1edc121137ccb89fd0f999ca4ba6dc81b188aa337e086a127b313`.
Evidence is in `evidence/writing-native-20261201/manifest.json`. The build passed
9 core, 30 inference and 13 desktop tests, strict application/core/UI Clippy,
WASM and normal native compilation. Existing dependency warnings remain recorded.
An initial redundant standalone CUDA build was interrupted; its incomplete output
is preserved separately and is not accepted evidence.

Native UI acceptance passed four recorded phases and both light/dark screenshots were
inspected. Positive rewriting and clipboard responses in that UI run were
explicit in-page adapters. Real backend empty/readiness/invalid-mode/locked
rejections passed. No actual OS clipboard was touched.

A separate actual pinned Qwen3.5-4B CUDA run completed all twelve DE/EN rewrites,
cancel (170 ms), lock (165 ms) and a clean subsequent request. No private thinking
was published and the meeting identifier, weekday and time survived in every
sample. This was on RTX 5090 with background desktop GPU use, not an isolated
performance benchmark or target GTX 1080 Ti acceptance.

Manual review is **not a general quality pass**: English Concise was unchanged;
German Concise unnecessarily changed register; German Expand added unsupported
report-purpose/details and a grammatical error. All original outputs and the
per-case review are retained. The captured original Writing prompts remain
unchanged; no weak output was relabeled or edited into a pass. Real native GUI
positive-model IPC, on-demand model readiness, full localization/settings parity,
and broader rewriting quality remain open.

The first GPU preflight rejected ordinary WDDM desktop processes. The corrected
supervisor retains that inventory, checks free VRAM and known model workloads,
and explicitly declines exclusive-performance claims. It never stops other apps.

## Reinstalled Windows CUDA verification (2026-12-07)

The normal CUDA executable built from application source `7cb825a3` is
56,647,168 bytes with SHA256
`9379dbce66f5f7c6df66c34b864966fc21d10080e5ae16eb224b633a3bc0a5e4`.
The supervisors used Rust 1.95.0, CUDA 13.3.73 targeting `120a-real`,
`C:/w12n` for the native binary and GPU example, and `C:/w12w` for WASM.
The cold attempt passed 10 selected core, 32 inference and 17 desktop tests,
strict Clippy and the WASM bundle, then reached its 40-minute limit in the
final executable phase. The retry passed all eight phases with the warm
cache. Both jobs released all owned processes. The evidence and digests are
in [the Writing verification manifest](evidence/writing-native-20261204/manifest.json).

The normal executable passed the five synthetic UI acceptance phases. The
copied fixture used German UI language, and the light and dark screenshots
show the localized Writing heading, modes, controls and metadata. One probe
rejected `navigator.clipboard.writeText`, forwarded the real `copy_text`
request unchanged and verified the Windows Unicode clipboard contents by
hash, including the whitespace, line break and emoji. The remaining positive
Writing samples in that UI check were adapter responses.

The first CUDA example preflight measured 10,059 MiB free on the RTX 5090
at 100% utilization and stopped before model load. After GPU scheduling was
confirmed, the existing process check also rejected an idle Ollama listener.
The revised preflight retains the 12 GiB minimum and other workload checks.
It now verifies the listener PID, checks for model-runner child processes and
GPU engine activity, and requires an empty model inventory from the local
Ollama instance. Windows' console host is included in the GPU engine check.

The pinned Qwen3.5-4B example then completed all twelve rewrites on the
RTX 5090 with 33 requested layers and the English standard session prompt.
Cancellation took 172 ms, lock revocation took 176 ms, and a clean request
succeeded afterward. All owned processes exited. The desktop fixture UI
language was German, while the separate inference example used the English
prompt that an English app baseline would select.

The English session prompt requires English, and the detected German rewrite
instruction requires German. All six German samples still returned German
and all six English samples returned English. All twelve results exactly
matched the prior UTF-8 runtime output and preserved the meeting ID, weekday,
time and instruction to bring the report. English Concise returned its source
unchanged, German Concise switched to formal address, and German Expand
introduced unsupported details and a grammatical error. These three quality
issues recurred under the agreed prompt policy. The per-case evidence records
the two historical digest discrepancies alongside the exact UTF-8 comparison.
[Per-case review](evidence/writing-native-20261204/gpu/quality-review.json)

Positive-model IPC in the normal desktop, inheritance after a live chat turn,
on-demand readiness, broader quality and validation on the GTX 1080 Ti remain
unrun in this verification.

## Manual testing

1. From this worktree, use the existing Node/tsx loader and run
   `native/scripts/capture-writing-reference.mjs <original-worktree> <new-output>`.
   The script refuses changed application sources and existing output files.
   Expect 12 prompts, 67 cases, `modelExecution:false`, and the fixture hash
   above when the recorded package sources are unchanged.
2. After organizer native acceptance has released all compiler/native children,
   run `queue-writing-validation.py --after <organizer-queue-output> --output
   native/artifacts/<fresh-writing-check>`. It waits for successful organizer
   checks and compiler quiescence, then runs the pinned offline/locked release
   `loklm-core --no-default-features --test writing --test language` tests and strict Clippy.
   The bound is ten minutes, one build/test worker, no model or new dependencies.
   A failed upstream queue, source drift or failing test stops without retry.
3. Check all 12 prompts byte-for-byte, all 67 service capture outcomes, the
   preserved split surrogate, and zero remaining owned processes. Do not mark
   Writing usable until its detector, real GPU caller, original UI, clipboard,
   cancellation/lock and same-language rewrite acceptance are integrated.
4. From a fresh Windows shell with `CUDA_PATH_V13_3` set, build a candidate with
   `python -B native/scripts/build-notes-preview.py --output <new-build>
   --target C:/loklm-n --wasm-target C:/loklm-w`. Run
   `python -B native/scripts/supervise-writing.py --build <new-build>
   --output <new-ui-check>` against the copied synthetic fixtures. Check real
   empty, unavailable-model, invalid-mode and locked-backend rejection, the six
   synthetic completion modes, cancel and late-error retirement. The harness
   rejects the WebView clipboard call once and hashes the exact text read back
   from the real Windows clipboard after native `copy_text`. Inspect the saved
   theme screenshots.
5. In a separately scheduled GPU window, run
   `python -B native/scripts/validate-writing-gpu.py --output <new-gpu-check>
   --after-build <new-build> --target C:/loklm-n --model <absolute-pinned-Qwen4B-path>
   --registry-index 0`. Use the registry ordinal for the selected GPU. The
   example requests 33 layers and the English standard session prompt. Review
   all twelve samples for source facts, output language and requested style.
   Expect cancel and lock revocation and a clean subsequent request.
