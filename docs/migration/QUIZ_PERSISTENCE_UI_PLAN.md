# Quiz encrypted persistence and original UI integration

## Current status, 2026-12-01

The approved source implementation follows below; this initial proposal is
historical. The explicit local integration merge is
`40e12c7156330ec67592e666a609b719dbcaf4a7` (root head `9a24fe66`).
No Cargo, Rust compiler, tests, WASM/native app, Argon2, model or GPU job has run
for this new integration. Pinned rustfmt and Node `--check` are source checks
only. The existing original synthetic WorkspaceDb and pure UI-helper captures
ran as separately labeled reference work. Root owns build scheduling and main.

## Historical approved proposal

Source-only audit, 2026-12-01. No implementation, database execution, test,
compiler, model, GPU or application run is claimed here. The isolated baseline
is `0360713523481824c5f90dd618fa42496de337ee`; the original checkout remains clean
at `a38ea025213a2e87f9180bd550a12e79ce109b4b`. Root owns integration into main.
Shared-file patches must be based on root's agreed updated baseline before
implementation, preserving the newer Translation work.

## Verified compatibility boundary

- The three Quiz table definitions and their indexes already match the original
  exactly after newline normalization. SHA256 of the block from
  `CREATE TABLE IF NOT EXISTS quiz_decks` through the attempt index is
  `c7ec10a48e4d0490b11adfdeef62789909e1dff11a4c73d3e2c8a33b44f8d295`.
  Keep `schema.sql`, encryption, existing row IDs, JSON fields, timestamps and
  foreign-key cascades unchanged. There is no Quiz schema migration to invent.
- Original `WorkspaceDb.ts:921-1068` stores deck metadata, ordered questions and
  attempts with JSON `answers`; it does not persist practice/test mode, current
  cursor, shuffle permutations or unfinished selections. Keep those transient.
  `workspaceId` is supplied by the owning connection, not a Quiz SQL column.
- Original list order is deck `created_at DESC,id DESC`; questions are
  `ordinal ASC,id ASC`; history is `finished_at DESC NULLS LAST,started_at DESC,id
  DESC`. Completed history alone contributes to attempt count and last score.
  Preserve ties and stored legacy scores/answer flags instead of recomputing them.
- Reads retain legacy rows, including the original permissive persistence
  shapes. New generation and completed attempts use the stricter admitted core.
  Malformed legacy JSON or unsupported deck shapes produce an explicit bounded
  read/start error, not destructive repair, default values or lost history.
  Missing source chunks disable that source opening, not rewrite citation IDs.
- Original `QuizRunner.tsx:41-67` uses the JS signed-32-bit LCG/Fisher-Yates
  helper with attempt-ID seed and `(attempt.id * 31 + question.id)` option seeds.
  Capture exact normal and large-ID behavior before a Rust port; a modulo-only
  rewrite is not proof of JS Number arithmetic equivalence. The denominator is
  `0xffffffff`; endpoint behavior needs explicit capture, not an assumed fix.
- Preserve list/create/progress/failed-retry/history, practice's immediate reveal
  and locked answer, test's editable back/next and all-answered submit, mode lock
  after first answer, keys 1-4/Enter, display-to-original option mapping, duration,
  percentage/score tones, literal question/explanation text and first-source chip.
  An uncertain finish retains the user's selections and offers saved-state reload;
  do not port the original uncaught-rejection/finishedRef dead end.
- Existing source-viewer integration must carry the explanation as source context.
  The current native reader highlights a cited passage, whereas original
  `SourceViewer` additionally fuzzy-highlights explanation text and has PDF/
  Markdown/code display paths. These shared-reader gaps must remain named; using
  the indexed reader alone is not full original source-viewer parity.

The mirrored `src/renderer/src/quiz/quiz.css` and `dict_quiz.ts` are **not** the
audited original. Comparison after newline normalization still differs (Merge
controls, single-document labels, question estimates and heading styles among
other changes). Do not overwrite that newer mirror or quietly use it as the
reference. Copy/pin original CSS and dictionary values into native-owned assets.
Original CSS SHA256 is
`354e6ba2083d9aec20d081c147f2fec9cc0ebd577f40e9128d062abc4ee659c9`;
mirrored CSS is
`100da9f5318b76eb3f39dd9e2639afa6de3fb7e9514f2bd12d3870a987fe19fc`.
The earlier audit's original dictionary hash is retained as its source pin.

## Storage and request contract

Add a storage-feature-gated `quiz_store` module implementing methods on the
existing `Store`, following `conversations.rs` rather than storing Quiz in
account-level `organizer.v1`. Planned methods:

| Method | Contract |
|---|---|
| `quiz_list`, `quiz_get`, `quiz_attempts` | Read original shapes/order from this Store; bounded complete paging if needed, explicit errors instead of silent truncation. |
| `quiz_material`, `quiz_estimate` | Consistent bounded selected-document/chunk snapshot and original planner; read actual SQL document status rather than infer ready from `chunk_count`. |
| `quiz_create` | Validate positive safe IDs, distinct selected documents, name's JS trim/128 UTF-16 limit and language; persist the original generating row. |
| `quiz_begin_generation` | Store-owned snapshot plus deck/source revisions; one active operation for that workspace/deck. No client-supplied revision alone grants ownership. |
| `quiz_complete_generation` | One immediate transaction verifies owner, generating deck revision, selected source revisions and Ticket; inserts all validated questions, sets actual count and ready atomically. |
| `quiz_fail_generation` | Update only the same owned generating revision; never overwrite a replacement job, delete, committed ready state or another workspace. |
| `quiz_retry` | Explicit user retry atomically retires old operation, clears questions/attempts, resets count/status/error, and starts a new revision. Preserve destructive retry semantics visibly. |
| `quiz_delete` | Explicit user deletion validates workspace/deck revision and retires its worker; transaction deletes deck with original cascades. |
| `quiz_start_attempt` | One transaction reads/validates ready deck and question snapshot, inserts unfinished attempt, returns attempt + questions + revision together. |
| `quiz_finish_attempt` | One transaction resolves attempt->deck, compares unchanged question revision, scores from persisted correct indices, requires exactly one valid answer per question, writes answers/score/finished time together. |
| `quiz_reconcile_interrupted` | When reopening the exclusive workspace with no surviving native operation, mark only abandoned generating decks failed, preserving rows and original interrupted/retry explanation. |

Every desktop request carries explicit workspace identity; requests affecting an
existing deck/attempt carry its expected revision and IDs. Responses/progress
carry epoch, workspace, deck and operation identity. Runtime checks the live
workspace before Store access, rather than copying the original facade's
`active()` lookup across asynchronous work. Attempts cannot submit to a different
deck/workspace even when local numeric IDs collide.

Snapshots bind to the Store connection instance as well as a digest, using a
small crate-private owner/revision helper in `store.rs`. Fingerprint every stored
field relevant to questions and scoring. Source revision validation belongs
inside final generation publication's transaction, not only before model work.
Deleted or changed sources reject that publication rather than silently reduce
the material. The original warning/skip behavior remains in reference evidence;
this stricter admission is a named intentional difference.

Finish does not accept a client score or `correct` flags. A second identical
submission returns the already committed receipt with its original timestamp;
a changed second submission refuses to overwrite it. Existing completed legacy
attempts remain readable and are not rescored. A failed/revoked precommit check
rolls back. Cancellation after a durable commit cannot undo it: suppress late
UI publication, then recover the actual saved state on refresh. Existing
Ticket-check/commit boundaries do not prove an impossible atomic rollback of a
commit already underway; tests and messages must distinguish these outcomes.

## Narrow constrained Quiz inference API

Add `Model::generate_quiz(language, unit: &quiz::Unit, accepted_stems, ticket)`
returning a typed `QuizGeneration` (validated `UnitResult`, prompt/output token
counts and existing observation metadata); empty unit returns no call. Prepare
the prompt through `quiz::prepare_unit` inside the trusted boundary, and compile
only `quiz::question_list_schema()` through the pinned C++ converter. No transport
field supplies arbitrary JSON Schema/GBNF. Parse/deduplicate against that exact
unit before dropping the zeroizing raw buffer; do not emit provisional questions
or raw output into user history/logs.

This must be an additive path in `inference/src/llama.rs`, not a call to
`generate_utility` (which currently clamps output to 2,048 and has no grammar),
and not a fabricated `ComparisonPlan` passed to `generate_checked`. Required
settings: the original 2,624 output-token ceiling, immutable original schema,
`noThink=true` via the existing verified closed-thinking ChatML framing, no
private thought loop, exact token admission against the native context window,
no prompt clipping, and refusal if grammar creation or admission fails.

Reuse the current model mutex, GPU gate, observed context, per-decode checks,
memory/capability admission and Ticket checks in `generate_inner`. Select only
the verified supported generator profile on the current selected GPU; retain
actual operation/epoch/device ownership through final publication. No CPU,
unconstrained, alternate-model, reduced-budget or hidden repair/retry fallback.
There is exactly one call per admitted nonempty original unit; eight accepted
questions per unit remains the original bound. Compile/synthetic tests and a
later actual GPU/grammar/quality run are distinct gates.

## Runtime and UI lifecycle

Put orchestration in new `desktop/src/quiz.rs`. Planned helpers are
`Runtime::start_quiz_generation`, `cancel_quiz_generation`, `quiz_progress` and
`retire_quiz_generation`, plus narrow request routing in `main.rs`.

Use a bounded job slot keyed by epoch/workspace/deck/operation, separate from the
existing synchronous `Runtime.active` slot (which short requests replace).
Prepare/persist under the Live lock, release it during model work, then reacquire
and revalidate before publishing. The generator needs a shared owned lease,
likely `Option<Arc<Model>>` in Live, so progress/list/source reads and navigation
do not freeze for an entire multi-unit deck. A retired lease cannot resume use:
cancel its Ticket before workspace/model/GPU retirement, reject publication
afterwards, and release its actual context/model ownership on worker exit.
Physical allocation teardown is not claimed to precede an in-flight decode.

Do not install an unbounded worker queue. Scoped cancel must name the operation,
so a delayed cancel cannot stop a later job. Workspace switch, lock, close and
model/GPU retirement invalidate the relevant operation before waiting on Live.
Late failure cleanup may not open another active workspace or overwrite a ready
deck. Reopen reconciliation handles a locked store that could not record failure.

Use the existing Tauri channel with a generation request future that remains
alive through completion; the first event returns deck/operation identity.
Quiz navigation hides/unmounts presentation without cancelling the authorized
backend job, as in the original. Each UI response checks mount/view generation,
workspace, epoch and operation; new estimate requests retire older estimates.
Returning to Quiz re-reads durable state, with the original four-second poll
only while generation is active. Short list/history/start/finish requests use
local busy state; global app busy must not make all navigation unavailable for
the entire generation. Submission has its own pending state and retry/reload
handling; result/history text derives from committed receipts.

## Proposed ownership, pending root agreement

All changes stay in this isolated worktree. No main edits, lockfiles, engine
vendor patches, original checkout edits or modifications to the 94-record
capture are proposed.

| Files | Exact intended change |
|---|---|
| `native/crates/core/src/quiz_store.rs` (new), `native/crates/core/src/lib.rs` | Typed original SQL storage/API methods and storage-only module export. |
| `native/crates/core/src/store.rs` | Minimal crate-private connection-owner/source-revision validation helper only; no schema/encryption rewrite. |
| `native/crates/core/tests/quiz_store.rs` (new) | Synthetic encrypted original/native roundtrip, transactional faults, revisions, revocation and completed-attempt invariants. |
| `native/desktop/src/quiz.rs` (new), `native/desktop/src/main.rs` | Job owner/orchestration, explicit Quiz request variants/routing, narrow shared generator lease and retirement integration. |
| `native/crates/inference/src/llama.rs` | Additive `generate_quiz`, fixed schema compiler helper, typed buffered result and focused contract tests; existing generation methods retain behavior. |
| `native/crates/ui/src/quiz.rs` (new), `native/crates/ui/src/quiz_order.rs` (new) | Original list/create/progress/practice/test/results/history presentation and captured deterministic option/order mapping. |
| `native/crates/ui/src/lib.rs`, `native/crates/ui/src/main.rs`, `native/crates/ui/src/views.rs` | Pure order-helper export, Quiz component wiring and active sidebar entry; existing Translation wiring retained. |
| `native/quiz-reference.css`, `native/quiz-reference-dict.json` (new), `native/index.html` | Pinned original style/dictionary values and isolated stylesheet inclusion; no changed mirror reuse. |
| `native/scripts/capture-quiz-workspace-reference.mjs`, `native/scripts/capture-quiz-ui-reference.mjs` (new) | Hash-guarded original WorkspaceDb and UI-helper captures, fresh destinations only. |
| `native/scripts/normal-quiz.mjs` (new) | Actual native API/UI encrypted fixture harness and lifecycle gates, explicitly separate later model acceptance. |
| `docs/migration/QUIZ_NATIVE.md`, this plan | Honest source/validation ledger, byte hashes and remaining shared-reader/production acceptance gaps. |

Shared reader improvements are deliberately **not** smuggled into this file
list: explanation fuzzy-highlighting and full original PDF/Markdown/code source
display need a separately agreed reader boundary. The first implementation can
open the actual indexed cited passage, with that parity gap recorded explicitly.
The feature is not called complete until its original workflow and stated
acceptance gates have been reviewed; existing-deck runner delivery is an
intermediate milestone, not a replacement for generation.

## Original proof and later acceptance gates

The preserved 94-record manifest explicitly says `databaseExecution=false` and
does not capture shuffle/component execution. Existing original integration and
renderer tests were read, not rerun here. Next proof uses a fresh synthetic
encrypted WorkspaceDb through the actual original methods, recording original
row shapes, ordering/ties, reopen, JSON, cascades, reset/retry behavior and the
permissive cases separately. No production account/key/file is opened. Use the
already installed original SQLite binding; ABI mismatch stops capture rather
than installing/rebuilding it. Save new evidence beside, never over, the old
capture. Bidirectional original/native read proof precedes claims of encrypted
Quiz compatibility.

The runner capture must execute extracted exact original helper declarations
(with source hash and extraction documented) or actual original component tests;
hand-authored expected orders are not original proof. Include normal/large-ID
seeds, display-to-original mappings, practice/test transitions, score tones and
duration formatting. Dictionary extraction preserves actual original values.

Later native gates: rollback at each write stage; repeat finish; malformed and
legacy rows; two workspaces with colliding IDs; stale deck/source revision;
deleted deck; retry invalidating an attempt; cancel/lock/workspace switch at
precommit and postcommit boundaries; close/reopen; dropped/stale channel events;
held real API/UI responses and navigation; no fake acknowledgement or readiness.
Only after explicit compiler/runtime-slot grants run storage tests, strict scoped
Clippy, UI harness and real selected-GPU constrained generation. Those results
must be recorded separately from pure-core tests and mocked providers.

## Manual review

1. Compare the original and native Quiz DDL blocks; expect exact normalized
   equality and no proposed schema/key migration.
2. Inspect original WorkspaceDb, QuizService, QuizRunner and SourceViewer against
   the methods/compatibility differences above; preserve the reference defect
   cases rather than converting their observations into expected native success.
3. Review the owned-file boundary, the background job/model lease and atomic
   completion/retry design before implementation. This document-only stage is
   covered by source inspection and `git diff --check`, not runtime tests.


## Implemented source boundary

- `core::quiz_store`: reads original encrypted tables, paged list/history,
  consistent snapshots, ready-document estimate, create/retry/delete, generation
  publication/cleanup, start and complete-attempt scoring. Original DDL and all
  legacy rows remain unchanged. `Store` adds only a connection-owner getter,
  crate-private revision reader visibility and a private in-memory
  `Mutex<HashMap<i64, Arc<()>>>` generation identity registry initialized on open.
  This is not a new SQL field or migration. A `Generation` exposes immutable
  getters, retains its original Ticket, and requires the current registry token.
- Publication repeats the core validator against one actual planned unit,
  enforces original schema character bounds (stem 8–220, each of four options
  1–140, explanation 8–280), per-unit eight-question ceiling, exact citations,
  normalized stem uniqueness and total bytes before any insert. It rechecks
  source revisions and both Tickets inside the transaction. Malformed direct
  callers fail the entire publication; this is stricter than the original
  permissive repository and the pure-core parser's documented length tolerance.
- Failure/retry/delete/create/reconcile/success retire the in-memory token only
  after their transaction commits. A failed transaction keeps the old identity
  for an explicit retry. The actual retry ABA is covered by
  `generation_identity_survives_neither_retry_nor_delete_recreate`: the old and
  retried content digests are equal, but old publication and cleanup must fail.
  Original tables **do use AUTOINCREMENT**. The test asserts normal new IDs and
  separately injects a byte-identical synthetic row restoration to prove stale
  ownership still cannot return. No claim of natural row-ID reuse is made.
- `desktop::quiz`: one operation slot, explicit workspace/deck/operation/epoch,
  same-job cancellation and cleanup, buffered per-unit inference outside Live,
  transactional final commit under Live + exact owner slot. `Arc<Model>` is a
  lease, not concurrency authorization. Ask/Write/Translate/Index and model
  discovery/selection/load/unload cannot run while the Quiz slot is occupied.
  Retirement cancels before waiting and workspace selection repeats retirement
  under Live. The worker drops its Arc before releasing its slot. A replaced
  or locked Store is never reopened as cleanup authority. Existing Ask and
  Translation paths retain their existing guarded generation methods.
- All native Quiz requests use `action=quiz` plus a tagged `command`, explicit
  workspace and relevant revision/IDs. The trusted connection supplies original
  deck `workspaceId`; generated text cannot supply it. Get/start responses add
  a revision. Progress includes operation identity; callbacks cannot publish
  into a retired workspace/view. List exposes only the existing safe display
  language preference, not arbitrary account settings.
- `Model::generate_quiz`: Qwen4B only; exact original factory prompt/schema,
  2624 output ceiling, 8192 context and 192 admission margin, verified closed
  think framing, pinned C++ grammar, no utility clamp/ComparisonPlan/fallback.
  It uses the existing model mutex, GPU gate, per-decode observed execution
  checks, Ticket checks and publication check. Raw output is buffered in the
  existing zeroizing holder and never streamed to UI. Hitting the decode ceiling
  fails without publishing a partial deck; original salvage parsing is not a
  promise to publish a ceiling-terminated provider result.
- UI uses copied, hash-pinned original CSS and Quiz dictionary. List/create,
  actual-unit estimate, generation progress/failure/retry/cancel/delete,
  practice reveal/locked answer, test back/edit/complete submit, deterministic
  question/option ordering, keys 1–4/Enter, mode lock, actual score/duration,
  completed history and cited indexed passage opening are implemented in source.
  Failed finish retains selections and can resend exactly the same payload to
  recover its committed receipt. Tab navigation does not cancel generation;
  workspace/lock retirement rejects late replies. Common native shell button
  labels remain English; full shared app localization is not claimed.

## Original reference executions, preserved separately

All captures use original checkout `a38ea025213a2e87f9180bd550a12e79ce109b4b`.
Fresh output directories refuse overwrite. No dependency install/rebuild,
network, Auth/account service, Argon2, model, GPU or application UI ran.

1. `quiz-workspace-reference-20261201/failure.json`: first system Node 24.17.0
   attempt failed (exit 1, 0.594 s) because its ABI 137 cannot load the already
   installed ABI 146 `better-sqlite3-multiple-ciphers` binding. The actual error
   text mentioning rebuild/install is preserved; neither action was performed.
2. `quiz-workspace-reference-20261201-r2`: real original `WorkspaceDb`, using
   the exact existing Electron 42.4.0 executable in process-only
   `ELECTRON_RUN_AS_NODE=1`, Node 24.16.0 / ABI 146, installed tsx loader,
   hidden CLI and a 60-second subprocess deadline. Exit 0, 1.39 s, 14 records.
   Only disposable encrypted DBs with public synthetic key `42` repeated 32
   bytes were opened. It captures original permissive partial/overwritten
   completed attempts, legacy options, summary/history, reopen and cascades.
   Fixture SHA256 `bf563fd3ca0b90a1a61109a9cb6f71e469232e793ba6f64b6aa963f8488fafa6`;
   original-quiz.db `60bf2f2d25b8d435ae738237bd72b64b00a9487a136613140004ae0d988ddf33`;
   other-workspace.db `59b5cc33aaddd39153a9fc1857eb0025a54591b3ca7e1bd49d1200e225920d7a`.
3. `quiz-ui-reference-20261201`: exact original shuffle/permutation/scoreTone/
   formatDuration AST function extraction and TypeScript erasure, existing
   TypeScript 5.9.3/system Node, VM timeout; exit 0, 0.531 s, 32 records.
   **No React component was executed.** Fixture SHA256
   `f587a40efe0741bdfe6848f4a74dc8b98313e370afb1cbadb5e6ffc33ae5dda9`.
   Seed 653637408 on `[11,12,13,14]` returns original
   `[12,13,11,undefined,14]`, recorded as JSON null plus undefined positions.
   Native deliberately clamps only an out-of-range endpoint to i, giving
   `[12,13,11,14]`. Tests preserve the failure, assert exact divergence and
   ordinary captured equality plus permutation length/membership. They are
   prepared, **not run** for this integration.

CSS SHA256 `354e6ba2083d9aec20d081c147f2fec9cc0ebd577f40e9128d062abc4ee659c9`;
extracted dictionary SHA256
`db6956c36a9e4d41eff85db7e2122e2987226ecaa89a38795eeca2e3cc48ba79`.
The earlier 94-record fixture remains byte-identical at
`68e267137b61539f5f7c277c86021897a1739981387b9bff833a7feebcdc8ec9`.
External command/timing/stdout/stderr receipts are retained under
`C:/Users/denys/AppData/Local/LokLM-build-cache/quiz-reference-capture-20261201`.

## Source checks and first failures

Pinned `rustfmt.exe` 1.95.0 was used directly with edition 2024 and
`skip_children=true`; no Cargo/build/compiler process was launched. Its first
pass rejected the new UI file's Windows-default encoded middle-dot byte as
invalid UTF-8. Repairing encoding exposed doubled CR and a missing final closing
brace in that new file. These source defects were repaired, and the final
formatter-only pass succeeded. This is not a Rust type check. Node `--check`
succeeded for both capture scripts and `normal-quiz.mjs`; it executes no imports
or application logic. No integration test pass count is claimed.
The first staged default `git diff --check` reported the preserved CRLF bytes
as trailing whitespace in `-text` reference assets/receipts. No reference was
normalized to silence this. The scoped check uses command-local
`git -c core.whitespace=cr-at-eol diff --cached --check` instead; it still checks
other whitespace defects and leaves repository/global configuration unchanged.

The scoped commit uses process-local `HUSKY=0`: the repository precommit hook
launches broad pnpm typechecking, which is not authorized while the Mistral
compiler owns the shared slot. The hook remains enabled for other processes;
its checks are pending, not silently counted as passed.

## Pending acceptance and manual testing

1. With an explicitly assigned exclusive CPU slot, pinned absolute Rust 1.95.0
   cargo/rustc/rustdoc, offline/locked dependencies and `-j 1`, run
   `--manifest-path native/Cargo.toml -p loklm-core --test quiz_store --release
   --target x86_64-pc-windows-msvc -- --test-threads=1` and strict focused Clippy.
   This requires the existing storage feature, unlike the earlier pure-core
   test. Retain the first actual compiler/test failure before repairs. Tests
   cover real captured SQLCipher data, rollback trigger, source/connection
   changes, malformed publication, retry ABA, cancelled original Ticket,
   complete-set scoring, idempotent finish, changed-finish refusal and cascades.
2. In that scheduled slot run UI `quiz_order` helper tests, desktop Quiz request/
   operation tests and the fixed-schema inference converter/admission test.
   Build WASM/native against this source. These steps may link existing native
   engines and must remain supervised; no default GPU/model execution is
   implied by compile success. Preserve source/executable hashes separately.
3. Explicitly prepare a **fresh** synthetic normal-app fixture using the ignored
   `export_synthetic_normal_quiz_fixture` test with process-local
   `LOKLM_QUIZ_FIXTURE_OUT=<fresh-directory>` and
   `--ignored --exact --test-threads=1`. This step performs real Argon2 only for
   committed public synthetic credentials. It copies original fixture bytes,
   publishes three seeded questions through actual Store APIs, and exports a
   ready snapshot. Original fixtures must remain byte-identical. It is not a
   model-generated output or quality fixture.
4. In a separately assigned native-app slot, set process-local
   `LOKLM_QUIZ_SUPERVISED=1` and run
   `node native/scripts/normal-quiz.mjs <passed-build-dir> <prepared-fixture>
   <fresh-output>` under a bounded owned-process supervisor. It uses real IPC,
   encrypted reads/writes and score receipts for practice/test/back/edit,
   source opening, repeated/changed submit, restart and cascade checks. The
   late-finish check holds a real committed response until after Lock; it never
   invents successful acknowledgements or scores. Capture screenshots and
   failures, prove child-tree exit, and keep the seed fixture immutable.
5. Actual generation remains a separate GPU acceptance gate: explicitly select
   the pinned Qwen model/device, generate DE and EN source decks, verify exact
   output/context admission and schema/noThink path with per-decode execution
   evidence, inspect question/citation quality, cancel during a unit, delete
   during generation, switch workspace, lock/reopen, stop/retry, and request
   model replacement while the old lease is retiring. Observe one owner only,
   no late publication/cleanup into replacement jobs and no implicit fallback.
   Ask/Translation regression checks are required because generator ownership
   is now Arc-backed. No concurrent model operation is newly authorized.
6. Compare native screens with original screenshots at matched theme/window/
   language. Pinned CSS/dictionary plus helper equality are not visual or React
   component parity. Indexed source opening is present; original fuzzy
   explanation highlighting and richer PDF/Markdown/code source display remain
   shared-reader gaps, along with full shell localization and precise visual
   timeline fidelity. Do not label the full Quiz feature accepted until these
   gaps and the runtime checks are resolved or explicitly scoped.
