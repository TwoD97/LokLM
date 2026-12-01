# Writing service boundary

Original-boundary preparation on 2026-12-01 in the isolated Writing worktree.
Rust compilation/reference tests and strict Clippy passed on
2026-12-01 at `8b62c873`; exact logs/status are in `evidence/writing-language-20261201`.
That checkpoint had no dependency, lockfile, provider, desktop or account-data changes.

## Native integration in progress

The desktop now has a Writing route using the original `writing.css`, all six
modes, ephemeral source/result state, elapsed time and detected-language display.
`write_text` validates empty input before model readiness, uses the captured ELD
and Writing prompt, and calls the loaded selected generator. Utility generation
uses the existing exact tokenizer budget, observed GPU context, no-thinking
framing, cancellation and lock checks. Its sampler uses the original 256-token
repetition window, 1.1 repeat and 0.15 frequency penalties with greedy sampling.
The ordinary chat and checked-generation sampler branches are unchanged.

The response is buffered and checked before publication; no Writing draft or
result is stored in the account or conversation database. Source/style changes
clear the result. Rewrite failure preserves an earlier result and the source;
cancel keeps the source and retires late output. Lock unmounts the view. Clipboard
failures remain visible, while replies arriving after lock/navigation are retired.

Remaining original-parity gates: on-demand loading of the configured provider,
full settings/provider/system-language inheritance, localization, real clipboard
permission/success and actual model rewrite quality. This slice requires loading
the generation model in Settings first and uses the original default English,
standard, non-code system prompt. It does not silently substitute another model.
The `normal-writing.mjs` success/copy probes use explicit in-page adapters; they
are renderer tests, not generated-quality or OS clipboard evidence.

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
4. Build a fresh candidate with `python -B native/scripts/build-notes-preview.py
   --output native/artifacts/<new-build>`. Run `supervise-writing.py --build
   native/artifacts/<new-build> --output native/artifacts/<new-ui-check>`.
   This uses only copied original synthetic fixtures. Expect real empty,
   unavailable-model, invalid-mode and locked-backend rejection, six renderer
   modes, exact literal output/copy, cancellation and late-error retirement.
   Inspect both saved theme screenshots. The supervisor owns all native/WebView
   processes and bounds the run; no model or actual clipboard operation is made.
5. In a separately scheduled GPU window, compile/run the `writing` inference
   example with `LOKLM_WRITING_GPU_SUPERVISED=1` under an owning bounded process
   supervisor, the explicit existing pinned Qwen4B path, selected registry index
   and 33 layers. Review all twelve DE/EN outputs for facts, language and requested
   style. The synthetic ALPHA-47 checks alone do not measure writing quality.
   Expect cancel/lock revocation and a clean subsequent request. No CPU fallback.
