# Native document revision caller and controls

The isolated `loklm-document-refresh` checkout has now passed 26 affected
core tests, 13 desktop unit tests, strict core/WASM UI Clippy and the actual
WASM release build. Desktop Clippy exited 0, and six actual native interaction phases passed with
normal/UI-test debug binaries and copied synthetic encrypted data. Exact
cleanup/result-review caveats are retained in `DOCUMENT_REVISION_VALIDATION.md`.
No actual OS picker success, model or GPU acceptance is claimed. Existing
release binaries and accepted evidence are unchanged.

## Owned implementation boundary

- `native/desktop/src/main.rs`: explicit `document_revision`,
  `refresh_document`, `reindex_document`, `replace_document_source` requests;
  private snapshot and selected workspace/Ticket ownership; actual picker and
  core calls; reader metadata and structured durable-state responses.
- `native/desktop/src/document_revisions.rs`: bounded source reading and exact
  existing text/Markdown/HTML/PDF/DOCX parser/chunker paths. No model operations.
- `native/crates/ui/src/main.rs`, `reader.rs`, `views.rs`: original Refresh,
  Replace file… and Reindex labels, original library action-menu classes,
  keyboard menu navigation, reader controls, and document-view retirement.
- `native/scripts/native-document-revisions.mjs`: prepared synthetic copied-vault
  native acceptance. Its six phases passed; picker/cancel use disclosed adapters.

No core, manifest, dependency, lockfile, inference, original Electron, CSS or
release-checkout edits belong to this caller slice. The parent separately owns
the core `mark_document_missing(snapshot, Ticket)` metadata-only CAS,
`replacement_path_owner(path, Ticket) -> Option<i64>` exact query, and snapshot
`missing_at() -> Option<i64>` getter. Missing timestamps retain the existing
SQLite seconds convention. Caller compilation requires these reviewed APIs.

The workflow target is the newer retained Electron implementation, SHA-256
`4aa82867db9139da92b0892270af902ce05aa9af54111ad8fc3363caa0b8039f`.
The older E-tree source is a separate legacy reference, not the whole parity
target. `DOCUMENT_REVISION_UI_PLAN.md` pins both trees and their actual differences.
English labels are copied from `src/renderer/src/i18n/dict_library.ts:69–71`;
menu classes/keyboard conventions come from `DocumentActionsMenu.tsx`.

## Admission, preparation and publication

Library actions obtain a metadata-only current digest immediately after the
operator selects an action; reader actions use the digest of the reader's stored
revision. Mutation IPC accepts a document ID, selected workspace and digest,
never replacement bytes/path or a client-created Store capability. The backend
captures its own opaque snapshot and compares the digest before any picker or
source read. That exact capability remains alive across all preparation and is
checked again by the core transaction. A stale reader receives the explicit
changed-document error rather than silently adopting a new revision.

The current native runtime holds its Live mutex through the entire operation.
Existing native Index uses the same mutex and has no detached publication job;
revision cannot retire its chunks while that Index operation is still running.
Cancellation and lock use the existing independent Ticket path. Workspace
selection cannot swap the Store under a pending picker/parser. This serial native
model is distinct from the newer Electron stop/drain queue, not a claim that its
background queue has been ported.

Source reads are limited to 16 MiB, from one open regular file. Windows opens
with FILE_SHARE_READ only and retains the file through parsing/publication.
Hashing and parsing consume those same owned bytes. Length/mtime are compared
before/after reading, including the actual bytes read. These are not an atomic
filesystem-wide rename/ancestor-security guarantee, and the non-Windows metadata
check is not proof against every same-size/same-timestamp concurrent write.
No original file is modified by a document action.

Modification times are rounded to nearest signed milliseconds, with exact half
ties toward positive infinity (including pre-epoch negative timestamps), matching
the rounding rule of the original `Math.round(stat.mtimeMs)` calls. Conversion uses
integer nanoseconds rather than truncating `Duration.as_millis()` or discarding
pre-epoch timestamps. Out-of-i64 results reject before mutation. This preserves
the rounding rule without introducing JavaScript Number precision loss at extreme
dates; it is not a claim of bitwise reproduction of every floating-point mtime
intermediate. Two passing pure test groups cover .499/.500 boundaries, negative
half ties, second carry, exact i64 edges and overflow. Exact Duration arithmetic
is tested separately from OS timestamps representable in Windows 100 ns ticks.

Refresh hashes the actual source bytes instead of taking an mtime shortcut, so
same-mtime changed-length content cannot be missed. If the hash is unchanged,
it skips parsing and asks the core to update only mtime/clear missing markers.
This deliberately does more I/O than Electron's mtime-and-size fast path.
Only NotFound is treated as missing; permission/read/parser errors remain errors.
Missing Refresh uses the separate metadata CAS and preserves stored passages.
Reindex always parses and retires old chunks even when bytes match. Replace
checks target-path ownership before reading, and core checks collision again
inside the transaction; cancel does not mutate anything.

Generated detection exactly uses `loklm-generated:`. Refresh is a no-op;
Reindex uses bounded stored generated text and its existing plain/Markdown MIME;
absence/unsupported MIME rejects before retirement. Replace selects a real file
and the core clears generated text only on successful commit. This does not add
generated-document creation or invent a generated filesystem path.

After a committed revision the response refreshes documents, selected
conversation/citation bindings, reader page and revision digest. UI clears old
search hits, transient answers and source highlighting; it does not rewrite
historical message text or remap an old citation marker to a new ordinal.
Document-view generation retires reader/operation publication on close, document
switch, navigation, workspace change, lock and cancel. A reply arriving after
reader close may update the still-current workspace's durable list, but cannot
reopen that reader. Error reconciliation reads current durable state; no failure
message promises that a postcommit cancellation rolled the transaction back.

Snapshot admission may fail for a large or incompatible legacy document. Normal
paged reading remains available with `document_revision.unavailable=true` and
disabled reader revision controls. Explicit mutation/preview still reports the
real admission failure; unavailable capability is not silently manufactured.

## Indexing and other remaining parity

These actions rebuild stored passages and retire old vectors. They do not load
models or schedule automatic embeddings. Success text explicitly requests the
existing workspace Index action to update semantic search; Reindex has the same
explanation in its accessible button title. Unsupported fresh embedding inputs
also expose the existing lexical-only limitation. Original background indexing,
whole-library missing banners/dismissal, folder-source controls and all other
library menu actions remain separate parity work.

Native acceptance covers menu keyboard focus, stale-reader rejection and late
committed-response retirement after close. Actual OS picker cancellation,
generated-source UI and all concurrent cancellation boundaries remain separate
manual gates. Menu styling reuses the original imported CSS; the captured
replacement reader was inspected and its controls/text were readable.

## Verification

New pure desktop tests cover request shapes, required workspace/document/digest,
distinct ordinary Import, original generated marker, stored Markdown parsing and
cancelled preparation. Existing core tests separately cover changed/same-byte
replacement, citation/message/organization preservation, FTS/vector retirement,
stale snapshot publication, encrypted reopen and rollback. All 13 desktop tests passed, including these four caller/request tests and
the existing answer/GPU-selection policy tests. This is not live model proof.

After coordinator-owned compile/WASM validation, prepare a new manifest with
`normal` and `uiTest` objects containing exact `path` and `sha256`, plus nonempty
`sources` entries for the accepted source paths/hashes. The test refuses missing
manifest identities and verifies them before/after the run. Example invocation:

```powershell
$env:LOKLM_REVISION_BUILD_MANIFEST = '<new absolute reviewed manifest>'
node native/scripts/native-document-revisions.mjs
```

Use a coordinator-owned kill-on-close Windows Job with a 300-second outer bound,
no competing build/model/browser job, and independently verify owned-process
cleanup. CDP startup waits are each bounded at 45 seconds and graceful close at
10 seconds; these cooperative waits are not a substitute for that outer bound.
Output is a uniquely created `native/artifacts/native-ui-revisions-*` directory;
existing evidence is never overwritten. Original encrypted fixture files are
copied and hashed, never opened for writes. Picker paths/cancel are explicitly
`ui-test` adapters scoped to the copied vault; normal encrypted reopen and
Refresh/Reindex use actual backend paths. No model/GPU query is requested.

The prepared harness covers unchanged/forced/changed Refresh and Reindex,
missing/restore, stale reader and wrong workspace, a held response after a real
commit followed by reader close, replacement collision, keyboard action-menu
selection, successful same-ID replacement, adapter picker cancellation, normal
reopen and lock denial. It does not fabricate citations/vector/model evidence;
those are separate core/model gates. It saves success/failure screenshots inside
its own directory for human inspection. Actual OS picker success remains manual.

## Manual testing (automated subset executed; remaining OS checks explicit)

1. Build the normal and `ui-test` executables plus WASM from reviewed sources.
   Use only a disposable synthetic vault and the new build manifest. Run the
   bounded harness; inspect its report and replacement screenshot. Expect the
   original fixtures/source files untouched and all owned processes closed.
2. In the normal app, import a disposable Markdown file. From its row's original
   action menu choose Refresh unchanged, edit its bytes, then Refresh again.
   Expect same document ID, unchanged evidence for equal bytes and new passages
   for changed bytes, followed by an explicit semantic-index reminder.
3. Open the reader, use Reindex with identical bytes, then Replace file…. Cancel
   the real picker, select an already-imported source, then choose a new source.
   Only the valid replacement should retire old chunks and change path/title.
   Keyboard Arrow/Home/End/Escape/Tab navigation must retain visible focus.
4. Delete/restore the disposable source, Refresh each time, then reopen the app.
   Missing metadata must preserve the indexed reader; successful reachable
   Refresh clears it. Close the reader or lock/cancel during work and verify no
   late dialog/error resurrection or inaccurate rollback statement.
5. Use a synthetic generated plain/Markdown document with stored source. Refresh
   must be absent from its row menu, Reindex must use stored text, missing stored
   source must fail without retirement, and Replace must clear generated text.
   Actual generated creation, embedding/model results and background queue parity
   require their separate acceptance and are not implied by these controls.
