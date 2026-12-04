# Bounded private phase: review snapshot

This slice changes only `loklm-inference`. Desktop checked routing remains the
release desktop owner's work. `Model::generate_checked(&ContextPlan, Language,
&Ticket)` and `ParsedAnswer` retain their signatures/shape. Its result adds
`thoughts: ThoughtCounts`; `output_tokens` now counts the **combined** private,
closing, JSON-envelope and EOG tokens. The generation version is
`qwen-chatml-bounded128-gbnf-typed-comparison-v32-2`. Embedding identity, model
hashes, dependency features and lockfile do not change.

The ordinary `generate` path still uses its original no-thinking prefix,
token allowance, streaming filter and greedy decoding. Only checked requests
open Qwen3.5's `<think>\n` segment, with the same separately tokenized trusted
roles and untrusted source/user content. The pinned vocabulary must confirm
one control/user-defined `</think>` token and the exact `\n</think>` suffix;
neither may be an EOG token. This follows the original
`src/main/services/workers/boundedThoughts.ts` adapter and the installed
node-llama-cpp 3.21.1 QwenChatWrapper 3.5 framing.

At most 128 private tokens are sampled greedily. A natural closing token is
committed once. At the cap, the last private token and each forced suffix token
are committed once before grammar-constrained sampling begins. The whole phase
fits inside the existing planned output allowance, not an extra allowance.
Premature EOG fails. The phase has no detokenizer or text callback; returned
telemetry contains only three counts. Cancellation is checked before and after
each sample and decode, including the final natural/forced closer. The final
JSON remains buffered and must reach EOG and pass the existing typed parser.

Every request owns its context and samplers. On success, cancellation or error,
Rust drops them; the pinned binding calls `llama_free`/sampler free. No context
is reused across requests. This is a lifetime/isolation property, not a claim
that native allocations are securely overwritten before deallocation.

## Deliberate boundaries

The pinned C++ converter has a different grammar from node-llama-cpp's converter.
Its audited `space` rule is `| " " | "\n"{1,2} [ \t]{0,20}`. This slice does not
rewrite that rule, invent compatibility with the original compact-rule names,
or introduce the original four-newline termination convention. Strict EOG
remains required. Compact whitespace and exact terminal parity require a
separate converter-specific review and vocabulary tests. The original node
runtime's iterator draining is not copied onto this synchronous Rust runtime;
private contexts are owned and dropped instead of cleared and reused.

Schema/source validation does not prove entailment or full QA parity. Existing
model/UI evidence at earlier commits does **not** validate this new private
phase or its output distribution. Do not describe it as tested on a real model
until a separately coordinated run records its exact source and executable.

## Validation status

The bounded CPU2 validation window passed all **10 inference unit tests** and
strict all-target Clippy (`-D warnings`) on Windows with Rust 1.95.0. The final
test invocation compiled incrementally in 3.47 seconds and ran tests in 0.34
seconds; Clippy completed in 1.21 seconds. These are check durations, not runtime
performance measurements. The first Clippy invocation flagged a mutable loop
range bound; an immutable starting count makes the unchanged budget explicit.
Tests and Clippy were both rerun successfully after that correction. The unit
suite includes the 196 admitted original schema-compilation cases within its
schema test, plus four new bounded-phase test groups. Logs are ignored artifacts
`native/artifacts/bounded-inference-{tests,clippy}.log`.

Release build, actual bounded-model inference and UI execution remain pending
separate grants. No model was loaded, no GPU or shared services changed, and
the CPU slot was explicitly released. Earlier model evidence is not evidence
for this new generation version.

## Manual testing

1. After a build window is granted, set the existing `LIBCLANG_PATH`,
   `CARGO_BUILD_JOBS=2`, `CMAKE_BUILD_PARALLEL_LEVEL=2`, `RUST_TEST_THREADS=2`.
   Run `cargo test --locked -p loklm-inference --manifest-path native/Cargo.toml`
   and strict all-target Clippy for that package. Expect natural/forced closure,
   early EOG, invalid suffix/budget, cancellation before/after sampling/decode
   and each forced closer to pass, along with all existing schema/UTF-8 tests.
   Synthetic IDs/counts mirror `tests/unit/bounded-thoughts.test.ts`; these are
   runtime-boundary cases, not fresh generated original-output fixtures.
2. Build the `checked` release example in that window. After a separate model
   grant, verify at least 8 GiB available physical RAM and run
   `checked.exe generate <explicit canonical Qwen4B.gguf>`. Expect DE/EN cited
   ALPHA-47 answers, private counts at most 128, verified closure, combined
   output within the plan, unchanged basic streaming, cancellation and lock
   revocation. Only synthetic parsed answers and counts may be printed.
3. Extend actual-model coverage to cancellation during private/final decoding,
   comparison and insufficient-evidence outcomes, token-limit failure and a
   clean subsequent request. The existing timer smoke mostly cancels during
   prefill; do not claim it proves every live phase without recording that.
4. Let the release owner exercise checked routing in its Windows executable
   after integration. No UI, migration, installer or deployment acceptance is
   implied by this inference-only slice.
