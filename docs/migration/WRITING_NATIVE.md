# Writing service boundary

Source preparation on 2026-12-01 in the isolated Writing worktree. This does not
enable a Writing screen or claim model-quality, language-detector, or native
runtime parity. Rust compilation/reference tests and strict Clippy passed on
2026-12-01 at `8b62c873`; exact logs/status are in `evidence/writing-language-20261201`.
There are no dependency, lockfile, provider, desktop or account-data changes.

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
