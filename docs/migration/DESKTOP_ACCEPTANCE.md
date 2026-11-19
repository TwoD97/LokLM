# Desktop acceptance ledger — release worktree

Base: `a90cc25`, branch `TwoD97/loklm-rust-release`. This ledger separates code
from exercised workflows. Earlier evidence retains its original artifact/source
identity; it does not certify a newly built executable. This is not full parity.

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

## Integration in progress: checked generation and HTML source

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
Actual integrated normal/picker-adapter executables, UI workflows and real model
generation remain pending at this point. Original Settings modal styles/layout
are also being reused directly for General/System/Advanced; screenshots from the
previous validated milestone do not certify these subsequent edits.

## Remaining release gates (bounded groups)

| Area | Implemented/tested before this milestone | Still missing or unverified |
|---|---|---|
| Vault/session | v6 create/unlock/recovery, encrypted original DB, lock/cancel/restart | Legacy v4/v5 conversion; full copy-first user migration |
| Import | UTF-8/Markdown, limited PDF/DOCX, atomic failures; HTML source core tests pass, desktop integration pending | Rich PDF/DOCX, OCR, codebase import; broader parser equivalence |
| Library | Import/search, this reader/removal slice | Refresh/replacement/folder sync, library filters, tags/folders/pinning and bulk actions |
| Sources | Indexed provenance, citation identities and this browser | Verified original PDF rendering, code-line navigation, generated-document viewer and rich formatting |
| Retrieval/answers | Native CPU embedding/reranker/basic streaming answer, pure compatibility fixtures; checked runtime wiring passes synthetic provider tests | Actual checked model acceptance, full routing/retrieval parity and production vector adapter |
| Conversations | Encrypted history/storage and normal no-model UI acceptance pass | Full message actions/edit/regenerate, scope editor/pins, generated multi-turn acceptance |
| Settings | Encrypted theme/security supported subset passes core and normal UI/restart/five-minute idle tests | Locale/auto answer-language, avatar, full model/resource settings and other timer-duration/active-generation acceptance |
| Productivity | Pure source/calculation helper ports | Translation, summarization, quiz, writing, calendar, notes, tasks/organizer workflows |
| Voice | None in Rust desktop | Transcription, diarization, recording, alignment; microphone acceptance needs coordination |
| Model lifecycle | Explicit hash-checked CPU load/unload with RAM admission | Download/installer flows, full resource planner, user-visible residency/recovery management |
| Packaging/performance | Prior normal executable and limited locked-shell comparison | Current normal workflow proof, installer, matched complete-process active/cold/warm measurements |

Independent owners could take (1) checked-QA route integration with original
reference fixtures, (2) import/OCR worker parity, (3) voice pipeline, or (4)
packaging/update evidence. These need discrete commits and API agreements; no
cross-worktree file overwrite is an integration mechanism. Shared core additions
for this milestone: `Store::document_page(id, offset, anchor, ticket) ->
DocumentPage` and `Store::remove_document(id, ticket) -> Result<()>`.
