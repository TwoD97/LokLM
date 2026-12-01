# Desktop acceptance ledger — release worktree

Base: `a90cc25`, branch `TwoD97/loklm-rust-release`. This ledger separates code
from exercised workflows. Earlier evidence retains its original artifact/source
identity; it does not certify a newly built executable. This is not full parity.

## Current acceptance overlay — 2026-12-01

This overlay separates shipped local artifacts from newer tested executables.
The sections below it are historical records, including their then-current
"newest", "missing" and remaining-gate statements; they retain their original
source/binary scope and do not override the dated evidence here.

| Scope | Recorded acceptance | Boundary |
|---|---|---|
| Existing Windows local preview, 2026-11-29 | Unsigned installer `E:/LokLM-Releases/LokLM-Native-Preview-0.1.0-CUDA-sm120a-setup.exe` and portable `E:/LokLM-Releases/Windows-CUDA-Preview-20261129/`; portable UI, current-user install, installed UI, same-version reinstall and `/UPDATE` uninstall passed | Accepted local preview only; these artifacts have not been refreshed with the later organizer or Writing binaries |
| GPU document revision integration | Five phases, three actual checked GPU answers and six model loads; refresh/reindex/restart provenance and separate normal reopen passed | Original GPU phases used the disclosed picker adapter; normal reopen loaded no model. This is not a packaged GPU inference retest |
| Native organizer, 2026-12-01 | Notes acceptance, followed by Todos/Calendar/Notes/Markdown native workflows on the Calendar executable; saved screenshots inspected | Separate earlier executable identities, no model load; those workflows were not all rerun on the later Writing executable |
| Newer normal Writing executable, 2026-12-01 | Source `86248c72`, 56,643,584 bytes, SHA256 `d3a4c5760cd1edc121137ccb89fd0f999ca4ba6dc81b188aa337e086a127b313`; build checks and four native UI phases passed, both screenshots inspected | Positive UI rewriting/copy used explicit in-page adapters; no actual OS clipboard or positive native GUI model IPC acceptance |
| Separate actual Writing GPU run | Twelve DE/EN Qwen3.5-4B rewrites, cancellation, lock and a clean subsequent request completed on RTX 5090 | Functional smoke only; not a general quality or performance pass, nor GTX 1080 Ti acceptance |
| Newer Translation normal executable | SHA256 `469e1ff256a7a423b3d74a8e3532d3ec01c4534aeb7c91a28288e6e506b94f5b`, 56,790,016 bytes; 38 core/30 inference/13 desktop checks, WASM/normal build and six native UI phases passed; both screenshots inspected | Positive UI translation/clipboard used adapters. Separate actual five-case GPU run completed, but paragraph/repetition preservation issues remain; no full quality or packaged acceptance |

Exact evidence: [local preview closure](evidence/windows-cuda-preview-20261129/closure.json),
[GPU integration](GPU_DOCUMENT_INTEGRATION.md), [Notes](ORGANIZER_NATIVE.md),
[Calendar and Todos](CALENDAR_NATIVE.md), and
[Writing manifest](evidence/writing-native-20261201/manifest.json).
The packaged normal executable remains SHA256
`c9128508bb60d85ae60b63e9d7d944d703283737474e56829880bcaca0155e56`;
its installed payload differs only by Tauri's recorded three-byte `UNK` to `NSS`
bundle marker, with installed SHA256
`217859bed91fe2a4f983faf19388dddf74ef894d02e284d355fd4f559e7ba6a7`.

Open gates remain: packaged GPU inference retest; clean-host/future-version
upgrade and interactive uninstall deletion-checkbox acceptance; 40 unresolved
dependency notice texts and public distribution review; full original feature,
localization/settings and Mistral engine parity; matched UI framework performance;
and GTX 1080 Ti support/acceptance (the existing package targets `120a-real`).
Writing additionally needs positive real native GUI model IPC, OS clipboard,
on-demand provider loading and broader quality acceptance. Its
[saved review](evidence/writing-native-20261201/gpu/quality-review.json) records
unchanged English Concise output, German Concise register change and unsupported
details/grammar in German Expand; these are not relabeled as passes. See
[Writing boundaries](WRITING_NATIVE.md). [Translation](TRANSLATION_NATIVE.md) now
has compiler/native UI and separate GPU functional evidence, with explicit content
preservation failures. Its newer binary has not replaced the released packages.
No full-parity or public-release acceptance is claimed.

## Historical validated checkpoints — 2026-11-21

The newest normal executable is the common-only GPU-settings candidate,
SHA256 `49757ea7cf303729d92d847aa45b997e4d20ca1871ba6cc20f9d66a7b8d564cc`,
16,503,296 bytes, built from application source `554e91d4`. It is preserved in
the separate short target recorded by
[its manifest](evidence/windows-gpu-common-executable-20261121.json).
Five real native UI phases passed for unavailable-backend controls, rejected
missing/stale selection requests, workspace preservation and lock/reunlock.
Both screenshots were inspected. This common-only build intentionally cannot
load a model; no GPU discovery or inference was exercised. See
[the integration evidence](GPU_DESKTOP_INTEGRATION_20261121.md).

Earlier accepted functionality is still separately attributed to its tested
source and binary: [Copy and regeneration](MESSAGE_ACTIONS.md),
[47-case original document chunking and import provenance](DOCUMENT_CHUNK_PARITY.md),
and [retrieval scope before candidate limits](SCOPED_RETRIEVAL.txt).
The latest Settings harness did not rerun every historical workflow. It must
not be used to certify full parity or all earlier workflows on the new binary.
The tables below retain their historical milestones; the remaining-gates table
reflects these newer bounded results.

## Current binding engine and UI gates

The coordinator relayed user confirmation on 2026-11-19: separate llama.cpp and
mistral.rs builds from one codebase, no llama.cpp runtime in the mistral.rs build,
GPU-backed inference without CPU-only fallback, footprint first then speed, no
training. The implemented Rust/WASM UI is preserved pending an equivalent Tauri
Rust/WASM versus Tauri React measurement. No renderer advantage is established.
See [GPU and UI acceptance scope](GPU_UI_ACCEPTANCE.md). Current CPU binaries and
prior model smokes retain their historical functional identities; they do not
meet the GPU gate. The prepared CPU checked-model run is superseded and held.

## Validated no-model milestone: original latest-turn regeneration

Reference behavior is `ChatView.tsx`'s guarded read/delete/send cycle, its
`ChatView.regenerate.test.tsx` cases, `WorkspaceDb.deleteLatestTurn`, and
`tests/integration/conversation-turn-regenerate.test.ts`. This slice adds the
existing original message-action classes and refresh icon to the final assistant
message; it does not redesign the Chat UI or implement other message actions.

| Behavior | Implemented | Validation |
|---|---|---|
| Regenerate the final completed exchange | Verify the whole stored message snapshot, atomically delete exactly the last adjacent user/assistant pair, then ask the same question with the persisted prefix | Core and normal no-hit refusal workflow pass; no generated-model equivalence claimed |
| Reject stale or incomplete history | SHA-256 revision covers all message IDs/roles/content in a single SQLite read snapshot, including messages outside the visible page; backend rechecks inside the deletion transaction | Hidden-prefix change, stale IDs, newer incomplete tail and wrong-conversation core tests pass; unseen newer exchange rejected/reloaded in normal UI |
| Cancel during preflight / after deletion | Before deletion, preserve messages; after commit, restore question to composer without sending; one busy cycle prevents duplicate/new sends | Real-backend response-barrier native harness passes both boundaries and duplicate/send guards |
| Lock and workspace isolation | Explicit current workspace/conversation admission plus session Ticket checks; late callbacks cannot restore private state | Core revocation and native lock/scope/restart tests pass |
| Atomicity and provenance | Second-delete failure rolls back both messages and citation cascade; preceding messages and source records remain | Synthetic storage-fault/reopen core tests pass; normal fixture/source preservation passes |
| Bounded histories | Regeneration revision capped at 16,384 messages and 16 MiB content; oversized history remains readable through existing pages but regeneration fails without deletion | Count-bound core test passes; explicit compatibility limit, no full-history truncation |

`native/scripts/normal-regenerate.mjs` uses a copy of the original synthetic
vault and real no-hit refusals. Its timing barriers delay actual successful IPC
fetch responses only; they do not replace backend results or a model provider.
All 44 core and three desktop release tests pass, as do strict core/desktop
all-target and WASM UI Clippy, WASM/normal builds and 19 normal parser cases.
The repeated history/settings workflow passes with 11 inspected screenshots
across both harnesses. The initial UI lint check flagged three existing
assignment-spacing sites and one new nested conditional; these were corrected
before the final successful checks and builds.

Application source `2601450c`, shared core `f1c5fda1`; normal binary 16,358,912
bytes, SHA-256 `55e099d6171bada390187412c4e7d99ab5fec14ec0bcb646b77cf0e08f97eea1`.
See [build/source manifest](evidence/windows-regenerate-executable.json) and
[normal workflow evidence](evidence/native-regenerate-normal.json).
Root's concurrent `ac2878d5` packaging-only commit does not change application
inputs. Both native harnesses exited cleanly and CPU/native slots were released.
The previously frozen `03e30200` and `12eb3251` executables do not contain this
slice. GPU generation/cancellation, keyboard-only action acceptance, rich message
rendering, other message actions, complete routing and renderer comparisons
remain separate gaps. This is a partial desktop milestone, not full parity.

## Current bounded milestone: library reader and removal

Compared against `DocumentPreview.tsx`, `SourceViewer.tsx`,
`DocumentService.deleteDocuments`, `WorkspaceDb.listChunksForDocument` and the
original schema/fixture. Existing native commands/UI were inspected, not inferred
from the older matrix. The desktop previously could neither open its document
list nor remove an entry; citation viewing returned one chunk only.

| User workflow | Implementation | Acceptance evidence |
|---|---|---|
| Open an imported document without a search | Implemented, stored indexed revision | Windows Markdown/PDF/DOCX and normal-executable acceptance pass |
| Read every indexed passage in source order | Implemented, 20 passages per request, previous/next, headings/page labels | 45-page core fixture and 45-section Windows Markdown pagination pass |
| Open a citation in its document context | Implemented, page selected from actual anchor position and cited passage marked | Core cross-document anchor denial and both Windows executable variants pass; within-page scrolling is manual |
| Remove an entry with explicit confirmation | Implemented, original file retained, no bulk removal | Original DB fixture plus Markdown/PDF/DOCX and normal-executable workflows pass |
| Remove dependent FTS/native vectors/citations/tags | Atomic database cascade; repeated removal is a no-op as in Electron | Core cascade, late-vector rejection, restart and storage-fault rollback tests pass |
| Keep a document after declining removal | Implemented | All four Windows workflows pass |
| Lock/cancel/workspace isolation | Session checks on reads/writes, explicit IPC workspace, UI state cleared on lock/workspace creation/switch; cancellation reloads durable documents | Core revoked/canceled tests and Windows workspace/lock/cancel/restart workflows pass |
| Removal during generation/indexing | UI removal disabled during any busy operation; backend serializes store access with generation/indexing; cancellation retires UI callbacks | Late-vector write rejected by FK; actual concurrent model test remains pending and requires isolated model slot |
| Original Electron database compatibility | No schema change, existing provenance returned unchanged | Original encrypted DB fixture reader/removal tests |
| Normal Windows executable, source/hash provenance | Built in this worktree, 15,457,792 bytes | Nine normal parser checks and copied-vault Windows library workflow pass |
| Installer | Missing | Tauri bundling is disabled; no installer/signing/update claim |

Pagination displays the **indexed passages**, including the original chunker's
overlap. It does not reconstruct lossless original bytes or claim full PDF/rich
document viewer parity. Missing or changed external files cannot silently replace
stored evidence because this reader never reads them. Removal preserves historical
message text but cascades its citation rows, matching the original schema.
Original Lance files are untouched; only the native encrypted derived index is
used by this preview. This milestone does not implement Lance purge/migration.

Build checks: 37 core tests passed; the final two library regression tests were
rerun after matching Electron's idempotent-removal semantics. Rust/WASM release
build and strict release Clippy for core/desktop all targets pass. Normal binary
SHA-256: `577f5d027c40a701433d795f9c5d4a46ba1eb14ce14b0c0f79c6debd021154e6`.
The picker-adapter binary is saved separately under ignored `native/artifacts`.
Application source: desktop `76c2a5a` and shared core `49ae4dc`. Full input/binary
hashes are in [the build manifest](evidence/windows-library-executable.json).
Actual Windows evidence: [Markdown](evidence/native-library-markdown.json),
[normal executable](evidence/native-library-normal.json),
[PDF](evidence/native-library-pdf.json), and [DOCX](evidence/native-library-docx.json).
These no-model functional runs all closed cleanly. They do not test normal OS
picker automation, model/removal races, installer behavior or comparative speed.
Later conversation source edits were deliberately not compiled into those saved
binaries; the normal harness checks the recorded binary hash before launching.

## Validated bounded milestone: history, supported settings and original UI reference

Normal no-model Windows acceptance passes; this is **not complete parity**. The original
`styles.css`, `shell/shell.css`, `library/library.css` and `chat/chat.css` are now
direct build inputs, preserving the user's design tokens and established shell,
library, chat and reader classes. Library and Chat are distinct mounted views;
unported modules are explicitly disabled. Native window decorations, simplified
sidebar workspace controls, settings layout, message actions/Markdown and full
source rendering still differ from Electron and remain visual/interaction gaps.

| Workflow | Implemented | Tested |
|---|---|---|
| Conversation create/list/rename/delete | Original encrypted tables; 50-chat pages, explicit delete confirmation | Core ordering/isolation/cascade and normal native create/rename/keep/delete tests pass |
| Message history and saved citations | Latest/older 50-message pages, canonical links authorized only by stored rows, legacy numbered text unchanged with separate saved sources | Original Electron fixture, 60-message pagination, restart and deleted-source tests pass |
| Persistent user/refusal/failure turns | User saved before generation; assistant plus citation rows atomic; same-session interruption note; revoked lock cannot publish late persistence | Core storage/cancel/fault and native refusal/model-unavailable/restart tests pass; actual model races pending |
| Context history | Existing original complete-context allocator; existing document scope retained | Allocator reference tests pass; actual generated multi-turn answers pending |
| Theme and auto-lock | Existing encrypted `user.settings` string, only theme and 0/5/15/60-minute fields exposed; unknown fields preserved; UI activity feeds idle deadline | Core encryption/rollback and native theme/restart tests pass; real five-minute idle lock observed at 304690 ms (within polling tolerance) |
| Original visual reference | Original styles imported directly; Library table, Chat, source dialog, blue palette/light theme | WASM/native release pass; dark/light Library/Chat/Settings/reader screenshots inspected; 900×620 CSS viewport has no horizontal overflow |

All 41 core tests pass with two build jobs/two test threads; strict release
Clippy for core/desktop all targets passes. `normal-history.mjs` exercises the
next **normal** executable against a new copy of the original synthetic vault;
it does not load models or represent generated-answer equivalence. Normal binary is
15,878,144 bytes, SHA-256
`5c50e5b4ea32292e6973140a878b2f0e777d3af33c2b08e515b54607eb7b98ff`,
application source `db4e78c`, shared core `89ef219`. See the
[build manifest](evidence/windows-history-executable.json) and
[normal acceptance](evidence/native-history-normal.json), including screenshot
hashes. All own native/CDP processes closed gracefully; both build and browser
slots were released. Never/15/60-minute durations and active-generation idle
behavior remain unmeasured. Saved library
binaries retain their previous identities, including a frozen normal copy in
`native/artifacts/loklm-native-library-normal.exe`.

## Validated no-model integration: checked routing and HTML source

Reviewed exact owner contributions were cherry-picked, without file overwrites:
inference `97fc89c` → `5365e42`, `03b10cb` → `1fad34b`; documents `aa05042` →
`0c4b793`, `0002b08` → `ac97d0c`. The saved history artifact above remains frozen.

Desktop wiring now calls bounded128 checked generation for standalone native
retrieval. History and codebase prompts retain the ordinary path. Checked output
is buffered until parsed and citation-validated; a rejected result never falls
back to ordinary prose. The experimental evidence-assessment environment route
fails explicitly as unported. This is not full QA routing: summary/corpus routes,
contextualization, query expansion and the remaining retrieval parity gaps still
need implementation. Structural validity is not semantic entailment.

HTML imports preserve the original `.html` contract: inert UTF-8 source with Node
replacement semantics and one leading BOM removed, filename title, `text/html`,
plain logical page 1, original-byte hash/size and unchanged external source file.
They do not decode a DOM, execute scripts, fetch links, accept `.htm`, or archive
an extra raw-byte copy inside the vault. Source metadata is now returned from
the original document columns. No schema migration is introduced.

Validation so far: 7 affected core integration tests pass; release document
tests 10, inference tests 10 and desktop orchestration tests 3 pass with two
jobs/two test threads. All 451 original HTML parser reference outputs match.
Strict release all-target Clippy and WASM/native builds pass. The integrated
normal executable is 16,332,800 bytes, SHA-256
`12eb3251673013cf2b41472c79e9a69391841c330019d35cff71262c03da6811`,
built at `14eefd0` with application source `03cd4d4`; later packaging-only commits
are not this binary's source identity. Normal parser dispatch passes 19 PDF/DOCX/
HTML cases. See [build provenance](evidence/windows-integrated-executable.json).

[Normal native acceptance](evidence/native-integrated-normal.json) passes copied
original vault/history, canonical source links, rename/new/delete confirmations,
refusal/failure persistence, restart, themes, workspace denial and lock. The
[HTML picker-adapter run](evidence/native-integrated-html.json) passes original
UTF-8/BOM source behavior, filename/hash/size/MIME/page-1 metadata, escaped source,
search anchor, keep/confirm removal, unchanged original bytes and zero resource
fetches/script execution. This does not automate the normal OS picker.

Six new screenshots were inspected. Original Settings modal styles/layout are
reused for General/System/Advanced, but the light-theme Save settings label was
unreadable: functional save passes while this visual check fails. That defect
has a source correction removing the native primary-button override so the
original Settings button foreground/background and hover pair apply together.
The subsequent Settings correction milestone below validates the rebuilt control;
the frozen integrated artifact and its failure screenshot remain unchanged. Other original UI differences remain listed above. Both fixture processes
and CDP connections closed gracefully; no model was loaded. The separate checked
model harness builds, but actual generated answers, private-phase runtime behavior
and generated multi-turn/cancel/lock races remain pending coordinated model work.

### Explicit chunking equivalence gap

The preexisting Rust `chunking.rs` counts Unicode scalars while original
`documents/chunker.ts` uses UTF-16 `length`/`slice`, including hard splits and
200-unit overlap. Astral characters at boundaries can therefore change chunks.
`CHUNKER_VERSION = loklm-rust-scalar-v1` is currently an exported constant, not a
persisted import-version enforcement mechanism. Passing current small fixtures is
not complete chunker equivalence. Repair requires actual original boundary cases
(emoji, overlap, tables and split surrogates), an explicit representation policy,
and versioned new-import provenance. Existing imported chunks/indexes must not be
silently rewritten. This is a known release parity gap, not a claimed equivalent
optimization.

## Validated Settings correction with original styles

Normal executable `03e302009b1cfff2c86583759fb2e2f1956dc7c82f5a40ae17b44b6c7736a04f`
is 16,332,800 bytes, built from `d1c1ea0` with UI correction `c306bfa`; root's
packaging-docs-only `e8dfd35` changed during the build and is not a new application
input. See [build manifest](evidence/windows-settings-executable.json) and
[normal no-model acceptance](evidence/native-settings-normal.json).

The original Settings button foreground/background and hover styles now apply
together. Dark General and light Advanced save labels are readable both hovered
and at rest in inspected screenshots. Normal copied-vault history, saved sources,
rename/new/delete, theme/security restart, workspace denial, confirmed source
removal and lock pass again; 900×620 CSS viewport has no horizontal overflow.
Nine saved screenshots were inspected. All 19 normal parser dispatch checks pass.
This does not claim full UI parity, GPU inference or matched performance.

All owned build/native/CDP processes exited and the slot was explicitly released.
The original `12eb3251` normal, old HTML picker adapter and prior evidence retain
their identities. New frozen normal copy:
`native/artifacts/loklm-native-settings-normal.exe`. No model inference ran.

## Integrated code parser boundary (not a folder-import UI)

Reviewed owner commits `96c8a99` and `a632a46` were cherry-picked as `c20ca08`
and `4938e6a`. The release worktree's documents 14 and desktop 3 release tests
pass, including 110 actual original code/SQLite cases (254 chunks), the prior
451 HTML cases, and checked orchestration tests. Strict release all-target
Clippy passes for documents/desktop. The original owner's debug cancellation
example measured 82 ms cancellation and 81 ms lock from entry with a 5 ms request,
then a clean subsequent parse; this is recorded owner evidence, not a local rerun.

`documents::code::parse_code(bytes, options, ticket)` returns source text and
separate original pre-storage UTF-16 units versus actual stored text, explicit
NUL/surrogate transformations, original heuristic metadata and legacy virtual
line numbers distinct from mapped physical source lines. No source/index is
rewritten. See the exact contract and bounds in
[CODE_SOURCE.md](../../native/crates/documents/CODE_SOURCE.md).

This pure parser is not yet routed by desktop import. Filesystem/ignore policy,
classification, extension admission, source retention/provenance storage, fresh
embedding handling and UI source-line display remain integration gates. Stored
text must not silently replace the original pre-storage embedding input. This
does not fix the separate general Markdown/page scalar-vs-UTF-16 gap above.

## Remaining release gates (bounded groups)

| Area | Implemented/tested before this milestone | Still missing or unverified |
|---|---|---|
| Vault/session | v6 create/unlock/recovery, encrypted original DB, lock/cancel/restart | Legacy v4/v5 conversion; full copy-first user migration |
| Import | UTF-8/Markdown, limited PDF/DOCX, atomic failures; HTML original-source integration; 47 original UTF-16/Markdown chunking cases and versioned import/native readback pass | Rich PDF/DOCX, OCR, codebase import; broader parser equivalence, unsupported-unit tokenizer equivalence and real OS picker acceptance |
| Library | Import/search, this reader/removal slice | Refresh/replacement/folder sync, library filters, tags/folders/pinning and bulk actions |
| Sources | Indexed provenance, citation identities and this browser | Verified original PDF rendering, code-line navigation, generated-document viewer and rich formatting |
| Retrieval/answers | Historical CPU model evidence; checked runtime synthetic tests; selected-document scopes before limits and digest-bound new vector inputs pass core tests | Actual GPU checked/model acceptance, full routing/retrieval parity and actual new vector-adapter execution |
| Conversations | Encrypted history/storage, guarded latest-turn regeneration and completed-assistant Copy pass normal no-model UI tests | Other message actions/edit, actual OS clipboard permission, scope editor/pins, generated multi-turn acceptance |
| Settings | Encrypted theme/security supported subset passes core and normal UI/restart/five-minute idle tests | Locale/auto answer-language, avatar, full model/resource settings and other timer-duration/active-generation acceptance |
| Productivity | Pure source/calculation helper ports | Translation, summarization, quiz, writing, calendar, notes, tasks/organizer workflows |
| Voice | None in Rust desktop | Transcription, diarization, recording, alignment; microphone acceptance needs coordination |
| Model lifecycle | Historical CPU evidence preserved; explicit GPU-selection/session ownership and fail-closed common-only desktop pass CPU and native UI checks | CUDA/second-engine build/link, real discovery/load/execution/cancel proof, download/installer flows, full resource planner and residency/recovery management |
| Packaging/performance | Integrated normal workflow proof; packaging preparation owned separately; limited locked-shell comparison | Installer install/uninstall/clean-host acceptance, license review and matched complete-process active/cold/warm measurements |

Desktop owner retains checked-QA routing and integration. Independent scoped
work can cover import/OCR or codebase parser parity, voice pipeline, and
packaging/update evidence; packaging already has a separate owner. These need discrete commits and API agreements; no
cross-worktree file overwrite is an integration mechanism. Shared core additions
for this milestone: `Store::document_page(id, offset, anchor, ticket) ->
DocumentPage` and `Store::remove_document(id, ticket) -> Result<()>`.
