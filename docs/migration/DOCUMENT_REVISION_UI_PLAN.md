# Document revision controls: versioned Electron contract and native wiring

Read-only source audit at isolated `loklm-document-refresh` HEAD
`476ca8cd1c435b3198539d82d266e7553562fba8`. This document is the only authored
file in this slice. No implementation, compilation, tests, browser, picker or
model ran. The release checkout, GPU harness and accepted executables are
untouched. Core revision API ownership belongs to the separate core worker;
the API below incorporates root's approved refinements, but implementation and
validation remain separate.

## Reference provenance correction

The initial audit read the **newer committed Electron implementation in the
release/isolated checkout**, not the older `E:/Projects/4Ie/LokLM` checkout.
Its earlier unqualified use of “original” was ambiguous. All relative Electron
source paths and line anchors below refer to the newer release reference unless
explicitly marked legacy; native paths refer to the isolated implementation base.

| Reference | Absolute DocumentService path | Checkout HEAD | File SHA-256 |
| --- | --- | --- | --- |
| Newer release Electron, required workflow target | `C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/src/main/services/documents/DocumentService.ts` | `476ca8cd1c435b3198539d82d266e7553562fba8` | `4aa82867db9139da92b0892270af902ce05aa9af54111ad8fc3363caa0b8039f` |
| Same newer Electron bytes read for this plan | `C:/Users/denys/orca/workspaces/LokLM/loklm-document-refresh/src/main/services/documents/DocumentService.ts` | `476ca8cd1c435b3198539d82d266e7553562fba8` | `4aa82867db9139da92b0892270af902ce05aa9af54111ad8fc3363caa0b8039f` |
| Older E-tree legacy Electron | `E:/Projects/4Ie/LokLM/src/main/services/documents/DocumentService.ts` | `a38ea025213a2e87f9180bd550a12e79ce109b4b` | `adb767404ab2b85bd9058ccd804b2855784264833024135b104eedff2ccb3285` |

Read-only HEAD/file-hash checks confirmed these identities for the correction.
The newer file's most recent modifying commit is
`b654d50efaec6ac9c286394439187d85075f9ba1`; its history also contains
`5012a4446832e64921e6e462a194a0bf40a79685`,
`40fe51316fae01740cef5bc07423672667e8d9a9` and
`ef999ebbb4b8c0b007014566f204856e2f8be269`. The legacy file's most recent
modifying commit is `5c3290f8d1a8161d0a7885784ec3d82966ff10c6`.
Checkout HEAD and last file-modifying commit are deliberately distinguished.

| Boundary | Older E-tree legacy behavior | Newer release Electron behavior to retain |
| --- | --- | --- |
| Refresh shortcut | At `:246`, matching mtime and non-null stored hash returns unchanged without checking size. | At `:524–529`, size must also match. Same-mtime changed-length content cannot take that shortcut. |
| Replacement collision | At `:185–207`, validates the new file, purges vectors and resets chunks before source metadata is written. No explicit other-document target-path precheck occurs before that reset; a later collision can therefore follow destructive retirement. | At `:459–462`, checks `findByWorkspaceAndPath` and rejects a different document before stopping/resetting. This is a preflight, not an atomic collision guarantee; native commit must recheck. |
| Generated sources | Legacy Refresh/Reindex uses the filesystem path; no generated-source handling in these methods. | Refresh returns unchanged for generated sources; Reindex reads stored generated text and rejects its absence; Replace clears `generatedText`. |
| Session/workspace ownership | Legacy methods obtain the currently active document facade directly; no `withDocument`/`assertSession` guards or indexing-stop/drain sequence in these actions. | `withDocument` binds origin/serialization, session checks follow asynchronous stages, and `stopDocumentIndexing` drains conflicting work before retirement. Replace IPC captures original workspace before the picker yields. |
| Vector/chunk retirement | Legacy `purgeDocumentVectors` precedes chunk reset (`:195–196`, `:265–266`, `:291–292`). | Newer `resetDocumentChunks` captures old IDs, retires relational rows, then drains/purges captured vector IDs before replacement indexing (`:679–692`), with late-write ownership checks. |

Both are real reference versions, but they must not be combined into one
historical claim. Root requires preserving the newer generated/session/collision/
mtime-size/indexing safeguards; the older failure ordering is evidence to avoid,
not a target to reproduce. Atomic native revision publication is a separately
reviewed safety improvement over both Electron implementations. Generated reindex,
soft-missing workflow and full background queue parity remain future gates when
not implemented by the current bounded core slice.

## Newer release Electron actions are three different operations

| Action | Actual original behavior | Cancellation/error behavior |
| --- | --- | --- |
| Refresh | Probe existing source; generated documents return unchanged. Matching stored mtime, size and non-null hash short-circuits. Otherwise hash; equal bytes update mtime only. Changed bytes retire old chunks and enqueue parsing/indexing against the same document ID. | Missing source stamps the soft-missing marker and preserves indexed content. A reachable source clears that marker. Size/read failures surface; do not turn them into a successful no-op. |
| Reindex | Force reparsing even when bytes/hash are unchanged; preserve document ID/path/title. Generated sources use stored generated text. Update file metadata and clear missing markers. | Missing/unreadable/unsupported/oversized source fails before resetting chunks. Missing stored generated text also fails. |
| Replace source | Native single-file picker; original document/workspace captured before it yields. Validate selected file and reject a path belonging to another document before reset. Same document ID, new path/basename title/MIME/size/hash/mtime; clear generated text and missing markers; always reindex. | Picker cancel returns null and performs no mutation. Session invalidation after the picker aborts. Duplicate-target validation is in the service, not the picker IPC; transactional rechecking is still required. |

References:

- `src/main/services/documents/DocumentService.ts:448–610`: all three actions.
- `src/main/index.ts:1525–1603`: original picker, origin capture, cancellation
  and action result shapes.
- `DocumentService.ts:679–692`: capture old chunk IDs, retire relational rows,
  then drain/purge their vectors before replacement indexing. This original
  sequence is not an atomic replacement transaction; do not describe new atomic
  publication as identical internal timing.
- `src/main/db/sqlite/WorkspaceDb.ts:371–379`: reset chunk/token counts and
  summary/summary embedding/identity along with chunks. Citation rows cascade
  from deleted chunks (`schema.sql.ts:106–110`); message text is not rewritten.

The original library menu (`DocumentActionsMenu.tsx:202–264`) exposes Refresh
only for original-file sources; Replace and Reindex remain available for
generated documents too. Buttons close the menu and restore trigger focus.
Only deletion has its own confirmation UI; do not invent a mandatory confirmation
for every refresh/reindex. Original Replace filters include supported document
extensions plus All files; actual parser admission remains authoritative.

`LibraryView.tsx:367–408,481–495` handles Reindex errors with the original retry
failure text, treats a canceled Replace as no change, and refreshes rows after
success. Refresh returns `{ok,outcome}` and refreshes the missing-source banner;
it does not currently show the status toast suggested by an IPC comment.
Background indexing progress subsequently refreshes the library. These are
distinct from native's explicit GPU Index operation.

## Proposed narrow native API wiring

Root approved private same-Store `DocumentRevision` snapshots with getters for
ID, source path/hash/mtime, title/MIME and revision digest,
`document_revision(id, Ticket)` and
`revise_document(snapshot, RevisionMode, RevisionInput, Ticket)`; modes are
Refresh, Reindex and ReplaceSource, outcomes Unchanged/Reindexed with retired
chunk/citation counts. Input is raw bytes, optional prepared chunks and mtime;
core computes the raw-byte hash. Same-hash Refresh needs no parse and changes
only mtime/cleared missing markers; other actions require prepared chunks and
atomic compare-and-set retirement/insertion. A missing-source metadata-only
method remains a separate later API.

1. Add explicit IPC actions for Refresh, Reindex and Replace source, with
   workspace, document ID and an expected revision digest. Do not accept a
   source path, replacement metadata or a client-created snapshot from IPC.
   A read of the current document supplies only the digest; the opaque snapshot
   is never serialized. On mutation, capture a fresh private snapshot and compare
   its digest with the client's expected digest before picker/parse dispatch.
   Retain that same private snapshot across the work; core compares again at
   commit. A mismatch means “This document changed. Reopen it and try again.”
   The digest is not a substitute for session/workspace/Store ownership checks.
2. Validate workspace/document and snapshot before filesystem work or picker.
   Refresh/Reindex obtain the existing path from the snapshot. Replace captures
   the snapshot before the normal picker and checks Ticket/workspace/revision
   again afterward. Picker cancellation reports a no-op without retiring evidence.
   Use the existing bounded parser dispatch and supported-format policy; do not
   silently broaden native support to every extension listed by the old picker.
3. Read/hash/parse the admitted source into bounded prepared input. Keep the old
   indexed revision readable until the reviewed core transaction commits. Check
   Ticket before/after blocking stages and before publication. Root's transaction
   rechecks store ownership/revision and target-path collisions; service-level
   preflight is not enough. A stale snapshot, parse failure or cancellation
   before commit preserves the original revision and citations.
4. A successful content commit retires the old chunk IDs, citations, cached
   summaries and vectors according to the core API. Same-hash Refresh must not
   clear them; forced Reindex and Replace do, even for identical bytes.
   Return structured `outcome`, workspace/document ID, replacement reader page,
   refreshed library and conversation page, and retirement counts. Do not use
   generic removal's `removed_document` response, which means the document row
   disappeared. Preserve the existing conversation/source scope and document ID.
5. Native has a separate explicit GPU Index action, not the original background
   embedding queue. After new chunks commit, say “Source refreshed. Index this
   workspace to update semantic search.” or “Source replaced. Index this
   workspace to update semantic search.” Do not claim fully indexed/ready model
   retrieval until actual indexing finishes. A Reindex label must explain whether
   it rebuilds parsed passages only; the original parse-plus-background-embedding
   behavior remains a separate gap if not included in this slice. No CPU fallback
   or automatic model load is authorized by the revision action itself.

## Controls and view ownership

Candidate native files for later root integration are desktop `src/main.rs`, UI
`src/main.rs` and `src/reader.rs`, plus original-style library action placement
in `views.rs` if all three controls are exposed from the library row menu.
Current native reader has only paging and Remove (`reader.rs`); current IPC
has no revision actions. Adding reader buttons alone is useful but must not be
reported as exact original row-menu placement/keyboard parity.

Use the existing busy state to disable duplicate document actions, imports,
Ask, indexing and workspace/source selection while a revision runs. Lock/Cancel
remain available. A dedicated document-view generation must retire pending
success/error updates on reader close, document switch, navigation, lock and
away/back to the same document. The existing generic `Ui::run` checks the global
generation but does not by itself retire every reader-close/navigation response;
do not reopen a dismissed reader merely because parsing completed later.
Capture workspace/document/revision/view generation when issuing the action and
publish only into that still-current view. Backend authorization remains decisive
even when controls are disabled; direct stale IPC must also fail.

On committed replacement, clear old `source`, reader selection, search hits and
transient answer citation state before applying the new reader page. Reload the
selected conversation so its retired citation bindings disappear. Keep historical
message text and its literal markers unchanged; the existing message reader only
exposes citation bindings backed by surviving chunks. Never redirect an old marker
to a newly parsed chunk merely because an ordinal matches. Clear summaries and
vectors in the transaction, not opportunistically in UI code.

Result wording should distinguish: unchanged; missing source with old indexed
copy retained; picker canceled; source refreshed/replaced; forced passage rebuild;
and subsequent semantic indexing needed. Missing markers/dismissal banners,
generated sources, source mtime metadata and background progress are existing
original features absent from the minimal native Document shape. They require
real storage/read APIs or an explicit remaining-parity statement, not fabricated
fields or a generic “Done” message.

## Focused acceptance proposal

Preserve original fixtures and port behavior from
`tests/unit/document-mutation-lifecycle.test.ts:124–145,148–335`,
`LibraryView.workspace.test.tsx`, `DocumentActionsMenu.test.tsx` and the existing
native encrypted revision/snapshot tests once the core slice exists.

Required cases: unchanged/touch-only Refresh preserves chunk IDs/citations;
same-mtime changed-length source is refreshed; missing Refresh preserves indexed
reader and sets its real missing state; forced same-byte Reindex retires old IDs;
Replace picker cancel/duplicate/unsupported input leaves evidence untouched;
successful Replace keeps document ID and changes title/path; source collision and
stale revision at commit reject atomically; old citation markers do not resolve
to replacement chunks; refreshed semantic search requires actual new vector input
publication; generated Reindex/Replace behavior is covered or explicitly unsupported.

Separate timing cases must cover cancel before commit, cancel after commit with
accurate final-state reconciliation, lock during picker/parser, navigation away
and back, and delayed errors. The UI must never describe a committed transaction
as rolled back merely because its reply was suppressed. On same-session uncertainty,
re-read current revision; after lock, defer reconciliation until explicit unlock.

## Manual testing (future integration; not executed)

1. Use an isolated synthetic vault containing an imported file, cited conversation
   and real indexed vectors. Refresh untouched/touched-only bytes; expect unchanged
   evidence. Change content, then Refresh; verify new stored passages and retired
   citations, followed by explicit semantic-index state.
2. Force Reindex with identical bytes. Verify the same document ID, new chunk
   identities and no old summary/vector/citation bindings. Test generated sources
   separately rather than claiming filesystem coverage establishes them.
3. Choose Replace source through the normal OS picker: cancel, choose another
   already-imported path, then choose a valid new file. Only the valid replacement
   commits; the original file remains untouched. Inspect title/path and history.
4. Repeat with a missing/oversized/unsupported file, a stale reader, lock/cancel
   during work and reader navigation away/back. Require no stale UI resurrection
   and accurate committed-versus-preserved state after reconciliation.

No runtime gate or implementation completion is asserted by this plan.
