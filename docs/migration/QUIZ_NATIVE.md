# Native Quiz deterministic core

Source preparation on 2026-12-01 in isolated branch
`TwoD97/loklm-quiz-core-20261201`, based on `f6fdfd0b`. This adds only a pure core
module and focused reference tests. It has not been compiled or run yet; the
compiler slot remains reserved by the coordinator. It does not expose Quiz in
the native app or implement storage, generation, attempts, IPC or a provider.

`core::quiz` supplies typed document/chunk/unit planning, the exact captured
DE/EN prompt and JSON schema, per-unit call preparation, structural response
validation, normalized stem deduplication and completed-attempt scoring.
Reference evidence is the original
[94-record capture](evidence/quiz-reference-20261201/manifest.json), whose fixture
SHA256 is `68e267137b61539f5f7c277c86021897a1739981387b9bff833a7feebcdc8ec9`.
Tests consume that preserved fixture directly and assert its byte hash.

Planning retains original stable ordinal order, 1,800 estimated-token packing,
under-250 absorption, largest-chunk heading and UTF-16 fallback token estimate.
An oversized chunk remains intact; small-pack absorption may cross headings or
exceed 1,800. Those are original planner semantics, not model-context admission.
Call preparation retains whitespace collapse, exact chunk markers, the original
schema, 2,624 output-token ceiling and `noThink`. It performs no call for an empty
unit. Neither returned schema nor the prompt's `/no_think` proves that a future
provider enforces grammar or private-thinking suppression.

Normalization uses the already locked `unicode-normalization` and `regex`
dependencies: NFKC, whole-string lowercase, non-letter/non-number collapse.
The focused tests cover all 12 captured normalizations; broad Unicode-version
equivalence outside that capture is not claimed. Native strings are valid UTF-8;
there is no lossy conversion of lone UTF-16 surrogates into model input.

Parsing preserves balanced-object salvage, prose/fence tolerance, valid prefixes
before malformed/truncated output, four distinct options, valid correct index,
the original DE/EN lazy-answer patterns, literal explanation text and supplied
allowed source IDs. A report exposes rejected-object reasons and truncated tails
without logging raw model output. It does not prove semantic grounding. Original
schema field min/max lengths remain schema constraints rather than being newly
asserted by this structural parser; tests explicitly preserve the captured
length-gap observations. Actual grammar support remains a caller gate.

Intentional differences from original defects are explicit:

- Missing or entirely foreign citations reject the question with
  `NoAllowedCitation`. The captured original cases fabricate the first allowed
  ID; native code never does. Filtering supplied IDs to the allowed set and
  preserving their order/duplicates remains original behavior.
- Completed submissions require one answer for every question. Duplicate or
  unknown answer IDs, invalid option indices, partial/empty submissions, empty
  completed decks and duplicate/invalid deck question records are rejected.
  Valid completed answer order and scores remain unchanged. Partial UI drafts
  are a future persistence concern, not completed-attempt scoring.
- The captured create-input and service cancellation defects are reference
  observations only. This module does not port those services or imply their
  cancellation/workspace/lock contracts have been implemented.

Bounded admission refuses, rather than truncates: over 4,096 documents, 50,000
chunks, 64 MiB material/expanded labels, 1,024 heading elements per chunk,
1 MiB raw response, 4,096 extracted objects or 50,000 question/answer/accepted-stem
records. IDs and token arithmetic stay within JavaScript safe integer range.
The original eight accepted questions per unit remains the explicit output
ceiling. Planning receives caller-authorized document grouping; it does not
authorize chunk ownership, read source files or verify revisions. Exact tokenizer
admission, selected GPU provider/capabilities, session/workspace/revision checks,
transactional completion/retry, cancellation and output publication remain
caller-owned work. No dependency, lockfile, storage, UI or engine change is made.

## Prepared validation

Seven focused test groups compare 15 actual original plans, 4 exact prompt
strings, the schema, 12 normalizations, 25 parsing cases, 7 unit-call/dedup cases
and 8 scoring cases. The negative tests assert both the preserved original
observations and deliberate native rejection. Additional checks cover stable
submission order, corrupt deck shapes, JSON numeric representations, Unicode
whitespace, oversized units and bounded refusal. No model or fake provider is
needed to exercise this native core.

## Manual testing

1. After the coordinator releases the compiler slot, use the pinned Rust 1.95.0
   toolchain, locked/offline dependencies and one build/test worker in this
   isolated worktree. Run the focused `loklm-core --no-default-features --test
   quiz` release tests and strict scoped Clippy. Do not start a GPU or native UI.
2. Verify the fixture hash above and the four prompt byte comparisons, including
   DE/EN Unicode titles. Inspect the oversized-unit case: its 4,000-token input
   must remain intact, with later model admission still required.
3. Inspect the two citation-fallback observations: original returns ID 2, native
   rejects. Inspect duplicate/partial/empty scoring observations: original accepts
   them, native rejects. Valid complete scores and submitted ordering must match.
4. Confirm oversize requests return errors without partial output or source
   slicing. Record actual test/compiler results before calling this core accepted.
   GUI, persistence, real grammar/model output and full Quiz parity remain open.
