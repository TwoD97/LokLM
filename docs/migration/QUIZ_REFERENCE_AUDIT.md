# Original Quiz reference audit — 2026-12-01

Read-only source audit of `E:/Projects/4Ie/LokLM`, verified present at commit
`a38ea025213a2e87f9180bd550a12e79ce109b4b` with clean `git status --short`.
No original app, test suite, build or model was run. A subsequent bounded
deterministic reference capture is recorded below. The file hashes identify
the inspected reference; comments and existing tests are not runtime acceptance.
The current native checkout only exposes a disabled Quiz sidebar button in
`native/crates/ui/src/views.rs`; this audit adds no implementation.

## Original visible workflow

- `QuizView.tsx` is mounted with the active workspace ID as its React key.
  It lists decks, opens creation and runs attempts. A four-second poll refreshes
  while any deck is generating. Leaving the view removes subscriptions but does
  not cancel backend generation; returning recovers status by polling.
- `CreateQuizDialog.tsx` offers name (128 UTF-16-unit input limit), ready
  documents only and Auto/German/English. A 150 ms debounced estimate returns
  section count, not question count. Zero estimated sections shows a hint but
  does not disable creation. Name and at least one selection enable Generate.
- `QuizListView.tsx` shows generating progress/elapsed time/cancel, ready Start,
  failed error/Retry, last completed score and expandable history. Delete invokes
  deletion directly, without confirmation, including while generating.
- `QuizRunner.tsx` creates an attempt when opened. Questions use deterministic
  Fisher–Yates order seeded by attempt ID; options use seed
  `attempt.id * 31 + question.id`. Display selections are translated back to
  original option indices before submission. Default Practice immediately reveals
  and locks an answer; Enter advances after reveal. Test mode permits back/next
  and answer changes, hides reveals and requires all answers before Submit.
  Mode changes are disabled after the first selection. Keys 1–4 select options.
- `QuestionCard.tsx` renders text literally, reveals explanation and opens only
  the first source chunk through the existing `SourceViewer`, passing explanation
  for highlighting. Results show correct count/percentage, duration, question
  review and history. History hides unfinished attempts; score tones are >=80%,
  >=50%, otherwise low. Closing an unfinished run does not persist selections or
  offer resume; the unfinished attempt row remains.

## Exact service and prompt boundary

`QuizService.validateCreateInput` trims using JavaScript semantics and checks
name length 1–128 UTF-16 units, nonempty document-ID array and integer workspace
ID. It does not validate each ID, duplicate IDs, positive/safe integer bounds or
the language enum. Auto language examines each existing selected document's
title plus first chunk, sliced to 600 UTF-16 units: German umlauts or its German
word regex win before the English regex, then default English. This is the
original Quiz heuristic, not the ELD Writing detector. Explicit `de`/`en` pass
through. Language resolves before creating a `generating` deck with count zero.

`units.ts` filters blank chunks, sorts by ordinal, packs consecutive chunks by
top-level heading change or a nominal 1,800-token budget, then absorbs packs
below 250 tokens into the previous neighbour when possible, otherwise the next.
Documents never merge. Token count is stored `token_count`, or
`ceil(JavaScript text.length / 3.5)`. Title comes from the final heading element
of the largest chunk, or document title. Every unit is retained; there is no
sampling/deck cap. Absorption can cross section boundaries and exceed 1,800;
an individual oversized chunk is never split. The comments calling these hard
limits are stronger than the implementation.

`generation.ts` makes one `generateRaw` call per nonempty unit, sequentially.
Grounding is full chunk text with whitespace collapsed, formatted
`[chunk:<id>] <text>`, one per line. Exact bilingual templates and JSON schema
are in hashed `prompts.ts`; use these bytes for a reference capture rather than
reconstructing prompts from this summary. Both templates include document and
section titles, require 1–8 distinct grounded understanding/application MCQs,
four plausible distinct options with exactly one substantive correct answer,
grounded explanation and supplied chunk IDs primary-first, prohibit filler,
all/none-of-the-above correct answers, preambles/code fences/extra fields, and
end with `/no_think`. There is no previous-stem avoid-list in the prompt.
Call options are `jsonSchema: QUESTION_LIST_SCHEMA`, `maxTokens: 2624`
(`8 * 320 + 64`), `noThink: true` and optional abort signal.

Schema: outer array 1–8 objects; stem string 8–220; options exactly four strings
of length 1–140; `correct_index` enum 0/1/2/3; explanation string 8–280;
`source_chunk_ids` integer array with at least one entry. These bounds are not
all rechecked by the TypeScript validator.

`Registry.ts` chooses the configured provider and can fall back from external
provider to bundled on its fallbackable errors. Thus one service-level call is
not a guarantee of one physical provider invocation. Bundled `LlamaService`
requires an already loaded model, passes schema/noThink/token budget to the
worker and removes think output. The worker uses utility context when admitted,
otherwise saves/resets/restores main history, and sets zero thought-token budget.
Crucially, `grammarForSchema` returns null for missing grammar capability or
construction failure: generation then proceeds unconstrained. Ollama's original
`generateRaw` ignores both schema and noThink and only trims returned text.
Comments mentioning JSON retry in those provider paths are stale for this Quiz
pipeline: Quiz itself performs no repair/retry call.

## Parsing and acceptance

`jsonSalvage.ts` scans balanced top-level brace runs respecting strings/escapes;
it does not require the surrounding array. `parseAndValidateArray` strips code
fences, parses each complete object, drops invalid objects, keeps valid objects
before a truncated tail and stops on a balanced object that fails JSON parsing.
Surrounding prose is tolerated.

The validator requires trimmed nonempty stem/explanation, exactly four nonempty
string options distinct after NFKC/lowercase/non-letter-or-digit normalization,
and integer correct index 0–3. Eight DE/EN all/none patterns are forbidden as
prefixes of the normalized correct option; those phrases remain allowed as
distractors. Allowed integer source IDs are filtered without deduplication.
If none survive, the first allowed chunk ID is silently inserted; only an empty
allowed set prevents this fallback. This is original tested behavior, not proof
that the cited chunk supports the question. Field max lengths and schema minimum
lengths, exact property set and semantic entailment are not validator gates.
Stems are normalized identically and deduplicated against earlier accepted
questions and the current batch, capped at eight accepted questions per unit.

Warnings for missing documents/empty content are emitted; the renderer ignores
warning events. An empty plan fails the deck. A unit with no valid questions is
skipped without retry; zero questions over the whole deck fails. Accepted questions
remain in memory until all units finish; question events report counts, not
durably saved rows. At completion the service inserts rows, updates count and
marks ready in three separate operations. Any caught failure tries to mark failed
and emits error. There is no model-quality evaluation beyond these structural
checks. Failed unit output may be logged up to 1,000 characters in the original;
this is a privacy-sensitive original behavior, not a required native logging rule.

## Persistence, IPC, retry and revocation

Current storage is per-workspace encrypted SQLite via `WorkspaceDbFacade`,
`WorkspaceDb` and `schema.sql.ts`, not the PGlite claimed by stale integration-test
comments. Existing `quiz_decks`, `quiz_questions`, `quiz_attempts` tables carry
JSON text for document IDs/options/source IDs/answers and epoch-second times.
Question and attempt rows cascade when a deck is deleted; `(deck_id, ordinal)`
is unique. Document/source IDs are JSON values without source foreign keys:
removing a document does not establish a Quiz-source cleanup contract.
Insertion of a question batch is transactional; generation completion and retry
are not single transactions. List summaries count completed attempts only and
choose latest by finished time then ID. Question order is ordinal then ID.

Preload and main handlers expose list/get/create/estimate/delete/regenerate,
generate/cancel events and start/finish/list attempts. Estimate explicitly checks
integer IDs, unlike create. Retry clears questions, deletes all attempts and
sets generating/error null; it does not reset `question_count` immediately.
UI offers retry only for failed decks, but IPC does not enforce that state.
Starting an attempt likewise has no ready/nonempty gate. Finish validates each
submitted question's deck membership and index 0–3, then counts matching indices.
It does not enforce unique/comprehensive answers or prevent re-finishing an
already finished attempt. Empty answers are explicitly accepted by a unit test;
duplicate correct submissions can inflate score beyond deck size.

Generation controllers are keyed only by caller-supplied stream ID; there is no
per-deck operation guard. The service checks abort after loading material and
before each unit, but has no explicit final abort check before persistence.
IPC suppresses all events after abort, including the service's cancellation error;
the UI comment promising that event is therefore inaccurate. Status polling may
recover failure, but cancellation at a yield boundary can close the generator
without its failure transition. Cancellation after navigation is not recoverable
from the UI because new mounts do not reconstruct stream IDs.

Lock guarantees must not be inferred from comments. The only bulk Quiz abort
loop is the registered auto-lock callback. `AuthService` invokes that callback
in the inactivity timer's `finally`, after `lock()` has closed stores/persisted
and zeroed the session. Explicit `auth:lock`/`auth:logout` handlers do not execute
that abort loop. Login/unlock reconcile lingering generating decks to failed
with an interrupted/retry error. A native port needs its own demonstrated session
revocation and late-publication protection.

All ID-keyed Quiz facade methods re-resolve the active workspace; only create/list
are explicitly workspace keyed. Generation holds that facade across awaits,
while workspace activation does not cancel Quiz work. Unlike documents/chat,
there is no pinned `quizzesFor(workspaceId)`. This is a source-visible isolation
defect risk when local IDs collide, not an exercised exploit or desired parity.
UI subscriptions also have a source-visible lifecycle issue: the cleanup effect
depends on the map of handles, so every map replacement unsubscribes all handles
from the previous map, not only on unmount. Runner finish has no rejection catch;
a failure can leave its scoring placeholder and finished guard stuck.

## Existing tests inspected, not executed

- Unit `quiz-units`, `quiz-generation`, `quiz-generate-unit`,
  `quiz-validate-input` and `quiz-scoring`: planning, parsing/salvage, normalization,
  citation fallback, one-call/no-retry, call budget, dedup and basic scoring.
- Integration `workspace-db-quiz` and `quiz-repo`: actual database lifecycle,
  ordering, JSON roundtrip, stuck-deck reconciliation, attempt summaries,
  clear/delete behavior and workspace store deletion. They insert synthetic
  questions directly; they do not prove model generation or IPC race safety.
- Renderer `CreateQuizDialog`, `QuizListView`, `QuestionCard`, `QuizRunner`,
  `QuizResults`, `QuizDeckHistory` tests use mocked API responses. They cover
  displayed controls, practice/test flow, option mapping, source opening and
  history, not actual GPU/grammar/lock/cancellation or cross-workspace races.

## Captured original reference — 2026-12-01

`native/scripts/capture-quiz-reference.mjs` now executes the actual original
Quiz helpers and `QuizService`, with an explicit in-memory synthetic store and
canned provider responses. It imports no AuthService, database or production
provider. Nine admitted original source files matched this audit's SHA256s before
and after execution. A single Node/tsx process ran under a Python subprocess
60-second timeout, exited 0 in 0.593 seconds and emitted no stderr. No app, GPU,
model, network, original account or real persistence operation ran.

The [fixture](evidence/quiz-reference-20261201/fixture.json) contains 4 exact
DE/EN prompt cases, 15 unit plans, 25 parsing cases, 12 normalization cases,
8 scoring cases, 11 create-input validations, 7 unit-generation cases and 12
service cases: **94 records total**, plus the original schema/budgets and
captured synthetic diagnostics. Size: 157,962 bytes; SHA256
`68e267137b61539f5f7c277c86021897a1739981387b9bff833a7feebcdc8ec9`.
The [manifest](evidence/quiz-reference-20261201/manifest.json) records source
hashes, script hash, counts and execution scope. Local Git attributes preserve
the evidence bytes. Captures refuse changed admitted sources and existing output
directories; the preserved fixture is never rewritten by the capture command.

Records marked `referenceDefect` explicitly retain observed original behavior:
first-chunk citation fallback, missing schema-length enforcement, incomplete or
duplicate score submissions, unchecked create fields, a final provider result
being persisted ready after abort, and iterator closure leaving generating
status. These are compatibility observations from synthetic service execution,
not desired native behavior or actual IPC/lock-race acceptance. Provider grammar
fallback, UI, database and native contracts above remain source-audit findings.

## Minimal next native slice (proposal, not implemented)

The bounded original capture above is complete. A pure core reference slice can
next port its exact DE/EN prompt bytes, unit plans, normalization/parser outcomes
and scoring, including the defects as explicitly labeled reference cases.
Port the deterministic
helpers against that capture without exposing a usable Quiz UI or invoking a
model. Keep original citation fallback and permissive scoring recognizable in
reference evidence; do not silently advertise them as safe native acceptance.

The next independently reviewable slice can read existing quiz tables and run a
stored synthetic deck through practice/test/history with the original stylesheet.
Use explicit workspace/session identity and transactionally guarded attempt
submission. Any stricter validation must be documented as an intentional safety
change with legacy-data read compatibility, not falsely called exact behavior.
Generation is a later slice: actual native schema/grammar support, exact token
admission (including oversized original units), selected GPU provider, serialized
deck operation, transactional completion/retry, cancellation/lock/source-revision
checks, and real generated-question review must be separately demonstrated.
No CPU fallback, installer acceptance or broad Quiz parity follows from this audit.

## Manual testing

1. Use the existing original checkout `E:/Projects/4Ie/LokLM` and its installed
   `node_modules/tsx/dist/loader.mjs`; do not install dependencies or load models.
   From the native worktree, choose a fresh output directory with an existing
   parent, outside the preserved evidence directory.
2. Under a single-process supervisor with a timeout of at most 60 seconds, run
   `node --import file:///E:/Projects/4Ie/LokLM/node_modules/tsx/dist/loader.mjs
   native/scripts/capture-quiz-reference.mjs E:/Projects/4Ie/LokLM <fresh-output>`.
   The recorded run used Python `subprocess.run(args, timeout=60)` with no shell.
   Expect exit 0, the eight count groups above and all execution flags false.
3. Check `fixture.json` against the manifest's byte size/SHA256. With the recorded
   sources and Node/Unicode versions, expect the preserved fixture hash above.
   Inspect the four prompts and schema; confirm single-call invalid output has
   no retry and an empty unit makes no call.
4. Inspect the separately marked defect cases: wrong citations fall back to ID
   2; three repeated correct answers score 3 against two questions; partial/empty
   submissions are accepted; abort during the final canned response still yields
   ready, while closing at a unit event leaves generating. None is a native pass.
   Source drift or an existing destination must fail rather than replace evidence.

## Source SHA256 inventory

Paths below are relative to the verified original checkout. Hashes were read
directly from those files; no fixture execution or synthetic output is claimed.

| Source | SHA256 |
|---|---|
| `src/shared/quiz.ts` | `837e12369b9f876ec68b3973c135611694004330f631efce5e84cc5dfc7470c6` |
| `src/main/services/quiz/QuizService.ts` | `dbbac2010a13df075a5ff4fbb40fb4b2ecec02e29fb1c8078e1752d2870910c4` |
| `src/main/services/quiz/units.ts` | `6ae7803e768d21e09f06c3aed63578a19d3ea04df61f0ce1f2757a6724b654f6` |
| `src/main/services/quiz/generation.ts` | `df6ae440aa3a2f753f3b10a208771a807de251240262e76bdf21e729c55c7510` |
| `src/main/services/quiz/prompts.ts` | `161b2d287e7ddda7c9f3af48e3de0c03f5a5b4a8bb0ae3f96e41019f429026e3` |
| `src/main/services/quiz/jsonSalvage.ts` | `d7b2bddf8e90d99f896645a2c1bc3738ebd4509066fd344496d2ad13790ea5d4` |
| `src/main/services/quiz/scoring.ts` | `1d8ffeb07a09c3fbe6a42cd9e014cc3da5e20665902f1acdd097dbf418e59ef7` |
| `src/main/services/quiz/types.ts` | `94fb74e7447dacb75e15146a61f76509c401ad29fc55712e1bb8a618cceec1ef` |
| `src/main/index.ts` | `16de87cd8dc9d9464abebbab5735ba479d3a290f26ef446f222f5604ff11d0ef` |
| `src/preload/index.ts` | `660f34540effe968d677be3a97cac1dd8868af23f15bebf004803857b424e450` |
| `src/main/services/storage/WorkspaceDbFacade.ts` | `4fa4024ef2069a08dfc6e4c6f30bb91b0dffdd2e9b835b6c25ecb189df7c5ab1` |
| `src/main/db/sqlite/WorkspaceDb.ts` | `0acb3818e28c861c79a88a30dc1c27c7dedad49aece71cc829849c2c4079fac1` |
| `src/main/db/sqlite/schema.sql.ts` | `fb657e89dc5c5462708c90e7e9f7b7a67564306012e75b3a572da855484b25a5` |
| `src/main/services/auth/AuthService.ts` | `e136e3564d3d4d16ec3f7c79ce7c2c5362cb7b04e14e8c2edf168398a82a6a66` |
| `src/main/services/providers/Registry.ts` | `5ffdf1ad68c9336edddf49d9ae34f0ea63e6c6ef18a6487c0b6627f9a4198bbc` |
| `src/main/services/providers/ollama/OllamaLlmProvider.ts` | `8feb199b27fe21245de30133efb43b98ed2ec8baad84634287fc8a3003827921` |
| `src/main/services/llm/LlamaService.ts` | `267268a7ff18b60a5e80facc15a08785e55e60f815a9c8ff57f5b28ca619416d` |
| `src/main/services/llm/prompt.ts` | `5dc684cddf4e5e78a4ac13a96a40dd56c2861b54a883f35801d9b83d37c51e94` |
| `src/main/services/workers/modelsWorker.ts` | `4766291f8c1676e248cf3bdd66059a86dfd52ef015ec3d6f7446c296ca4076c1` |
| `src/renderer/src/shell/AppShell.tsx` | `082e89eecc313a12adf6b72f5ca0bbbe53a807092750395d2cfaa168006022ca` |
| `src/renderer/src/quiz/QuizView.tsx` | `7f34c0c69b108c14746e90eb295139d6ca18a38f48935da5c66bba0a2dbb81df` |
| `src/renderer/src/quiz/CreateQuizDialog.tsx` | `2f4685dba87fe1a950d9afe5f34766b0ab9e70927fc9a33869d0fb0d620d9658` |
| `src/renderer/src/quiz/QuizListView.tsx` | `d483899eb0edcbda932c23c8fd899abff97322d08e25605c830e3fdb0116ce7d` |
| `src/renderer/src/quiz/QuizRunner.tsx` | `ac771161cd0a9b0126f0d659e3024c84dca48b4b82bdbfded2480e7d8a4b8e3a` |
| `src/renderer/src/quiz/QuestionCard.tsx` | `f0084fd02ffa412df934a881a67f9eee24337c7cd953bf10362c3d3b1d03d1c2` |
| `src/renderer/src/quiz/QuizResults.tsx` | `1b6f9451ec954f46f8d85634a0554d872522b94e1245bee542a4b619637d92bc` |
| `src/renderer/src/quiz/QuizDeckHistory.tsx` | `50b407882e910dba1ade1fdb88191c3a7fa74b8eef4194471e4ebe0ee700a025` |
| `src/renderer/src/quiz/quiz.css` | `354e6ba2083d9aec20d081c147f2fec9cc0ebd577f40e9128d062abc4ee659c9` |
| `src/renderer/src/i18n/dict_quiz.ts` | `6ec3a955d1e99f265ff5884b01f3457211c766b2d408d13140c836c13d9d092c` |
| `tests/unit/quiz-generate-unit.test.ts` | `9e6c5420b75b39f3fa979cf8b3b827ec1b21a4ffe5a4617f62f788575f4b4476` |
| `tests/unit/quiz-generation.test.ts` | `866cad81664a4d447dffe2a20176c1a2c8c6206e0f9fb5f8b28fe77f3f33c820` |
| `tests/unit/quiz-scoring.test.ts` | `f83b3979d050377e0173c3100f47b2a8e7647b8e1a6131b226230c445c7d7d81` |
| `tests/unit/quiz-units.test.ts` | `ccbf72b04369d38fc35e359ed155a2aed1802922008d42513969af49cce5b7ee` |
| `tests/unit/quiz-validate-input.test.ts` | `cb83dde16319244e50616b69f582d251256db72e345e4738e69845d7f51081e4` |
| `tests/integration/quiz-repo.test.ts` | `77f6d8ee361c283cbce56c848c6bc04b8a6ebd19d3f189ee22486688be35b61d` |
| `tests/integration/workspace-db-quiz.test.ts` | `11e2d007cbe84094d1b015137e8832c2bc551a0980b049ba4be778a5ad350517` |
| `src/renderer/src/quiz/CreateQuizDialog.test.tsx` | `f6bc13168b8a5e5cf809b4bcfecbfe979fcab0568c1b30b2abd385b184b3fa6a` |
| `src/renderer/src/quiz/QuestionCard.test.tsx` | `c46c2a4783a602c55633346ff304828fefa63aa06dcb02b7388219313b176466` |
| `src/renderer/src/quiz/QuizDeckHistory.test.tsx` | `6561a14813dcd4b75e3a59d403580117005d77da97ffd8455795501d3ddddd86` |
| `src/renderer/src/quiz/QuizListView.test.tsx` | `aa9ba9633975c87928958a7b933f88c416f6495fb883d5dc3ca8d7e326b00c65` |
| `src/renderer/src/quiz/QuizResults.test.tsx` | `45476b67b9d6139032313743257c95bc29bdd4fd77b477393909d63873a7c06f` |
| `src/renderer/src/quiz/QuizRunner.test.tsx` | `00295f80abb34ece15fdd54df97446602c6297bd4ed982b387bbd85d9efedb51` |
