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

## Remaining release gates (bounded groups)

| Area | Implemented/tested before this milestone | Still missing or unverified |
|---|---|---|
| Vault/session | v6 create/unlock/recovery, encrypted original DB, lock/cancel/restart | Legacy v4/v5 conversion; full copy-first user migration |
| Import | UTF-8/Markdown, limited PDF/DOCX, atomic failures | HTML, rich PDF/DOCX, OCR, codebase import; broader parser equivalence |
| Library | Import/search, this reader/removal slice | Refresh/replacement/folder sync, library filters, tags/folders/pinning and bulk actions |
| Sources | Indexed provenance, citation identities and this browser | Verified original PDF rendering, code-line navigation, generated-document viewer and rich formatting |
| Retrieval/answers | Native CPU embedding/reranker/basic streaming answer, pure compatibility fixtures | Full calibrated routing and structured checked-QA runtime integration; production vector adapter |
| Conversations | Current answer only in tested executable; new encrypted history APIs/tests in progress, not compiled or validated | Persisted conversation/history management and complete chat workflow |
| Settings | Fixed preview defaults only | Encrypted settings editing/consumption, appearance/locale/avatar, model/resource settings |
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
