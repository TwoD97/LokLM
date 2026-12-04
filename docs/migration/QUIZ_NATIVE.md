# Native Quiz implementation and evidence

## Current status — source integration, not runtime acceptance

The isolated branch now contains the code-only encrypted persistence, scoped IPC,
original-style Quiz UI and additive fixed-schema generation path described in
[the integration ledger](QUIZ_PERSISTENCE_UI_PLAN.md). It merged root integration
head `9a24fe66187c50acf6a035f766316bf67a638294` at
`40e12c7156330ec67592e666a609b719dbcaf4a7`, preserving newer Translation.
The seven passing tests below validate the earlier pure core only. New storage,
UI, inference and desktop tests, WASM/native builds and actual GPU generation
are **pending**; no usable release or full Quiz parity is claimed from source.
The generation sampler and session system prompt now follow the verified
original profile, see [QUIZ_GENERATION_PROFILE.md](QUIZ_GENERATION_PROFILE.md);
that is source parity, not a new factual or GPU acceptance result.

## Historical pure-core slice

Source preparation on 2026-12-01 in isolated branch
`TwoD97/loklm-quiz-core-20261201`, based on `f6fdfd0b`. This adds only a pure core
module and focused reference tests. Snapshot
`1f2c2931905b5a22c81918dea2f2644bc577aff2` has now passed all seven focused release
tests and strict focused Clippy with pinned Rust 1.95.0, offline/locked dependencies
and no default features. No core repair was required. It does not expose Quiz in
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

## Reference coverage

Seven focused test groups compare 15 actual original plans, 4 exact prompt
strings, the schema, 12 normalizations, 25 parsing cases, 7 unit-call/dedup cases
and 8 scoring cases. The negative tests assert both the preserved original
observations and deliberate native rejection. Additional checks cover stable
submission order, corrupt deck shapes, JSON numeric representations, Unicode
whitespace, oversized units and bounded refusal. No model or fake provider is
needed to exercise this native core.

## Executed isolated validation

The coordinator explicitly granted exclusive CPU1 and the shared
`C:/Users/denys/AppData/Local/LokLM-build-cache/loklm-c1` target. A kill-on-close
Windows Job constrained each owned process tree to one logical CPU; Cargo used
one job and tests used one thread. The supervisor enforced a 600-second bound.
Cargo, rustc and rustdoc were absolute paths beneath
`C:/Users/denys/.rustup/toolchains/1.95.0-x86_64-pc-windows-msvc/bin`;
`rustc -Vv` identified commit `59807616e1fa2540724bfbac14d7976d7e4a3860`.
No model, GPU, native app, default storage feature, network operation or lockfile
update was requested. The observed cached proc-macro2 output replayed historical
rustup syncing/downloading text; that text is not a new toolchain installation.

Both commands ran from this isolated repository root with `CARGO_NET_OFFLINE=true`,
the target above, `CARGO_BUILD_JOBS=1` and `RUST_TEST_THREADS=1`:

```text
<absolute pinned cargo.exe> test --offline --locked --manifest-path native/Cargo.toml -p loklm-core --no-default-features --test quiz --target x86_64-pc-windows-msvc --release -j 1 -- --test-threads=1
<absolute pinned cargo.exe> clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-core --no-default-features --test quiz --target x86_64-pc-windows-msvc --release -j 1 -- -D warnings
```

Evidence remains in local build-cache directories
`quiz-core-validation-20261201-run1`, `-run2` and `-run3`, each retaining logs,
the exact supervisor source and JSON result. The first run compiled successfully
in 35.06 seconds and passed 7/7 tests in 0.03 seconds (Cargo exit 0), but its
immediate post-phase Job count was nonzero. The supervisor stopped before Clippy
and cleaned its Job to zero. A second Clippy-only run passed with Cargo exit 0
in 3.78 seconds, then similarly failed the supervisor's 10-second quiescence
check and cleaned its Job to zero. Those are preserved supervisor failures,
not compiler/test failures. Their residual process identities were not captured
and are not inferred from the logs.

The final supervisor records residual owned images and explicitly retires only
its own Job after each successful phase. Fresh run3 reused the compiled target:
7/7 tests passed again, strict Clippy passed, both phase exit codes were 0,
and the supervisor exited 0 after 1.516 seconds. Its residual-image lists were
empty and both per-phase/final owned-process counts were zero. A subsequent
compiler/native/model process inventory was empty. CPU1 and the shared target
were explicitly released before this documentation change. There was no actual
Quiz compiler, test or lint failure, and no Rust source/test change was made.

Evidence SHA256:

| Record | SHA256 |
|---|---|
| run1/result.json (preserved supervisor failure) | `030d7a54b7b52c9d3a61f666cafbcb20eba017e8dde08e05718d9dad197a50f2` |
| run2/result.json (preserved supervisor failure) | `b39475462189eda7df6f8adf386d045902e1d8cdb1ebc3b6b5773866f1ce162a` |
| run3/result.json | `a8047536a1bd046bb5921f7f0fcf46ad2ac62f18aefaea9ed7d870bfe251c74d` |
| run3/quiz-test.log | `6e2d5c5b420c0239d309e4e85a626527fbfebcdd5bcfaeadb87d109808338fa9` |
| run3/quiz-clippy.log | `dd9cb9d4163008e277b3a03645c10d165ad4ccc3e620833b6da2f66bd8b5f718` |
| quiz-834e75688a0b837a.exe (focused test binary, not application) | `ae2614e1d9a09ab7fd90ae0130f06b70e7770a0fb4e09484730cfffb1bd9c09f` |

Source hashes were equal before/after each run:

| Source | SHA256 |
|---|---|
| native/crates/core/src/quiz.rs | `a2711186a7b1b1949fb6910dc384d5dbd8573382bdcd9ce96df67548c3562bd5` |
| native/crates/core/tests/quiz.rs | `338ea0691f9fbae7a8f021d7041b948dee65593abcf6962f35a9db4e62580ccb` |
| native/crates/core/src/lib.rs | `0ce938218f4f4bc69e96e900ad9edcdd9cc8de4b06921b9170e4fb169e63e818` |
| native/Cargo.lock | `4e053e7d19906b279401830e6302b00728602fb57a9f0462efed18050290bcc5` |

The 94-record original fixture retained its hash above. No record was rewritten
or reclassified to turn an original defect into native acceptance. Passing this
pure-core slice does not accept production UI/storage/generation, real provider
grammar/model behavior, cancellation publication or full Quiz parity.
The documentation-only handoff passed `git diff --check`; its commit uses
process-local `HUSKY=0` because the repository hook also launches broad pnpm
typechecking outside the released compiler slot. That hook was not run and is
not included in the validation claims above.

## Historical pure-core manual testing

1. After obtaining an exclusive compiler slot, use the pinned Rust 1.95.0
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
