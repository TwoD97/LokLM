# Quiz generation profile parity

The native Quiz profile used in r7 inherited the original chat-session system
prompt and the original greedy repeat-penalty sampling profile. This is a source-level
parity change verified against the a38ea025 original and the pinned
node-llama-cpp 3.18.1 package. It is **not** GPU acceptance and does not claim
to fix the r5 (5/11) or r6 (7/9) factual results; those remain open gates in
QUIZ_GPU_RESULTS_20261202.md.

## Verified original profile (a38ea025, node-llama-cpp 3.18.1)

Every Quiz unit was one `llm.generateRaw(prompt, {jsonSchema, maxTokens,
noThink})` call (`src/main/services/quiz/generation.ts:56-61`) on a
`LlamaChatSession` whose `systemPrompt` was `llmSystemPrompt`
(`workers/modelsWorker.ts:489,520`), set from
`buildSystemPrompt(this.language, this.answerDepth())`
(`llm/LlamaService.ts:618`). `answerDepth` maps the full profile to `standard`
(`LlamaService.ts:156-160`); the language is the application response
language, default `en`, changed by `setLanguage` (`LlamaService.ts:262,417`),
never the deck language, which only reaches `buildUnitQuestionPrompt`
(`quiz/QuizService.ts:139-143`). The worker passed
`repeatPenalty: REPEAT_PENALTY` = `{lastTokens: 256, penalty: 1.1,
frequencyPenalty: 0.15}` to every generation (`modelsWorker.ts:628-632,776`);
no temperature was set.

`package.json` pins `node-llama-cpp ^3.18.1`; the installed package (npm
`node-llama-cpp-3.18.1.tgz`, SHA256
`8384f18e8c779f96794b68ebff861d6ecee9feb84707f5d79d013461481bb892`) shows:

- `LlamaChat.js:1009-1020` (`getPenaltyTokens`, file SHA256
  `71142250cd483640324af8ad1e4c393881d9e6792819787bac2eaf1c77276e36`): punished
  tokens are `this.res.slice(-lastTokens)` — the **response** tokens only — with
  the vocabulary newline token removed because `penalizeNewLine` is unset. Prompt
  tokens are never punished. The window is sliced first, then filtered.
- `LlamaChat.js:1878-1884`: `punishTokens`, `maxPunishTokens`, `penalty`,
  `frequencyPenalty`, `presencePenalty` (undefined → 0) reach the context.
- `LlamaContext.js:1725,1750-1756` (SHA256
  `c7047eb2e14f60e410b5ec008422066bf23aadba6cc42fea28c5321c235ffeb7`):
  `temperature = 0` by default; the filtered token list is sent each step.
- `llama/addon/AddonSampler.cpp` (SHA256
  `f1516d58d3cfd55a48eced106fe6487bf65b4b112b4b32b9c78cf1d6c9718a3e`): lines
  204-205 select `llama_sampler_init_greedy` for temperature ≤ 0; lines 118-134
  chain penalties, then grammar, then greedy; lines 338-420 rebuild the
  penalties sampler from the filtered list whenever its ring buffer no longer
  matches it, so the effective penalty state each step is exactly the counts of
  the filtered last-256 response tokens; lines 160-175 accept the sampled token
  into the grammar only when it is not end-of-generation.

The original prompt bytes were regenerated from `a38ea025:src/main/services/llm/
prompt.ts` with Node's type stripping. Its CRLF SHA256 is
`5dc684cddf4e5e78a4ac13a96a40dd56c2861b54a883f35801d9b83d37c51e94`, the hash the
Quiz reference capture recorded for that file. `buildSystemPrompt(lang,
'standard')` yields `native/crates/core/src/quiz_prompts/en-standard.txt`
(3,042 bytes, SHA256
`7fe9d01823279f4606c1731b1a8fe1a94c1f5d94e627575f7dec7aac066ffacf`) and
`de-standard.txt` (3,385 bytes, SHA256
`0b40dec315a6a077f9b752e980659e1ee7db6a292669ddd7e94b5fba7779513f`).

The existing `core::qa::system_prompt` text was **not** reused: it mirrors a
later `prompt.ts` and differs from the a38ea025 output from line 5 onward (the
citation instruction). Baseline-byte equality therefore failed, and the Quiz
prompts are kept as separate files guarded by `.gitattributes` `eol=lf` and a
hash test.

## Native gap before this change

`Model::generate_quiz` framed an **empty** system message and sampled with
`chain([grammar, greedy])` and no penalties (`native/crates/inference/src/
llama.rs`). The vendored `json_schema_to_grammar` space rule
(`common/json-schema-to-grammar.cpp:229`, `| " " | "\n"{1,2} [ \t]{0,20}`)
admits newline tokens inside Quiz output, so newline exclusion is not moot.

## Native implementation in the r7 baseline

- `core::quiz::system_prompt(Language)` returns the original standard-depth
  prompt for the application response language.
- `GenerationInput.penalties: Penalties` replaces `utility_penalties`.
  `Utility` keeps the existing utility chain (penalties accept every sampled
  token through `LlamaSampler::sample`). `ChatResponse` is the original profile.
- `ResponseWindow` holds `LlamaSampler::penalties(n_vocab, 256, 1.1, 0.15, 0.0)`
  (`vendor/llama-cpp-2-0.1.161/src/sampling.rs:600`) and the response tokens.
  Each step it `reset()`s (`sampling.rs:151`; `llama-sampler.cpp:2982`), accepts
  `penalty_window` = last 256 response tokens minus `vocab().nl()`
  (`vocab.rs:120`), applies to `ctx.token_data_array_ith(idx)`
  (`context.rs:377`), applies the grammar/greedy chain, reads
  `selected_token()` (`token/data_array.rs:63`), and accepts the token into the
  chain once unless it is end-of-generation. With at most 256 accepted tokens
  the ring buffer never evicts (`llama-sampler.cpp:2919-2935`), so counts equal
  the original filtered list exactly.
- `generate_quiz(system_language, language, unit, accepted_stems, ticket)`:
  `system_language` is the application response language, `language` the deck
  language. Grammar, schema, parser, 2624-token ceiling, framing checks and
  admission are unchanged.
- `native/desktop/src/quiz.rs` supplies `system_language` from the vault's
  `basic.language` preference (`organizer_preferences().language`, normalized to
  `en`/`de`; anything else is refused). The original session language was
  mutable per turn; the native policy is the persisted preference.
- `examples/quiz_diagnostic.rs` passes an explicit English system language and
  records `system_language` in its input receipt.

Intentional differences: the native window is rebuilt from the filtered list on
every step rather than only on ring-buffer mismatch; both yield identical penalty
counts. The pinned vendored `llama_sampler_init_penalties` takes `n_vocab` while
3.18.1's llama.cpp did not; the penalty arithmetic (`llama-sampler.cpp:2950-2980`)
is the same multiply/divide and frequency/presence formula.

## Validation on the reinstalled machine (2026-12-04)

Windows was reinstalled on 2026-12-04 (user `2D-Base`); the previous pinned
paths under `C:/Users/denys` no longer exist and no CUDA toolkit, trunk, pnpm or
pinned Qwen model is installed yet. The pinned Rust 1.95.0 toolchain (commit
`59807616`) was reinstalled through rustup, libclang 18.1.1 was unpacked from
the pip wheel, and the vendored CRT bridge's CMake settings (Visual Studio 17
2022, x64, `MultiThreadedDLL`) were supplied by hand. The CMake try-compile
failed under the old long target path with MSB6003 at the MAX_PATH limit
(`LongPathsEnabled` is 0); a short `CARGO_TARGET_DIR` fixed it. `cargo fetch
--locked` filled the empty registry; `native/Cargo.lock` kept SHA256
`4e053e7d19906b279401830e6302b00728602fb57a9f0462efed18050290bcc5`.

CPU-only, offline, locked, release, `-j 8`, all with Rust 1.95.0:

| Phase | Result |
|---|---|
| `loklm-core` QUIZ_TESTS set (13 test targets) | 60 passed (59 + new prompt test), 0 failed, 1 ignored |
| `loklm-core` strict Clippy, same targets | passed |
| `loklm-inference --lib --no-default-features --features engine-llama` | 34 passed (33 + new window test) |
| `loklm-inference` strict Clippy (`--lib --examples`, same features) | passed |
| `loklm-native --no-default-features --features engine-llama` tests | 18 passed (17 + new language test) |
| `loklm-native` strict Clippy, same features | passed |
| `loklm-ui --lib quiz_order::tests` (host) | 2 passed |

Stable Rust 1.100.1 passes the same tests but fails strict core Clippy with six
new-toolchain lints (`fetch_update` deprecation, `chunks_exact`), so the 1.95.0
pin stays authoritative. The desktop test build used an ignored placeholder
`native/dist/index.html` because trunk is absent; the WASM, `gpu-cuda` and
normal-executable phases did **not** run. The `quiz_diagnostic` example body is
behind `gpu-cuda` and is therefore not compile-checked by this validation. No
model was loaded, no GPU was used and no acceptance result changed.

## Manual testing

1. Run the core `quiz` tests: the new prompt test must report both SHA256 values
   above and that each prompt differs from `qa::system_prompt(lang, Standard)`.
2. Run the CPU inference lib tests with `--features engine-llama`: the window
   test must show slice-then-filter order and the 256 constant.
3. Rebuild the normal CUDA executable through the reviewed supervisor on a
   machine with CUDA 13.3, then run the Quiz GPU harness with a fresh output
   directory. Compare prompt token counts with r6: by the original estimate
   `ceil(utf16 * 2 / 7)` the system prompt adds about 870 (EN) or 968 (DE)
   tokens per unit, so exact admission stays far below the 8192 window.
4. Independently review the generated stems, options, keys and explanations
   against the cited source. A pass here is a new factual result; it must not be
   written over r5/r6, and this profile change is not claimed as its cause.

## GPU follow-up

The first real-model run with this profile (r7, 4 December 2026) passed its
runtime phases but produced German questions for the English deck because the
fixture's application language is `de`; see QUIZ_GPU_RESULTS_20261204.md. The
factual gate remains open.

### Deck-language policy for the rerun

New native decks default to the selected documents' detected Quiz language and
offer explicit German or English translation at creation. The resolved deck
language is persisted. Generation and retry use it for both the original
standard-depth system prompt and the unit prompt. For translation, the unit
still carries the original source text and chunk IDs. The application language
continues to localize the Quiz interface.

Rerun the normal CUDA build and the supervised Quiz harnesses with fresh
outputs after GPU release. The real-model harness uses the German app fixture,
automatic English and German decks, and a German translation of the same
English source. Compare the first two case receipts against
`QUIZ_GPU_RESULTS_20261204.md` r7 and report the translation separately using
`quality-review-en-to-de.json` against `source-en.json`. Check the language
of each stem, option and explanation, and review the grounding of every
question against its citations, including names such as BETA-62.

The follow-up builds and factual reviews are recorded in
[Quiz desktop GPU reruns on 7 December](QUIZ_GPU_RESULTS_20261207.md). The
native unit now asks about directly stated facts and prompts for a short
explanation in the deck language. The parser rejects changed numeric
identifiers in a stem when the unit source contains that identifier family.
