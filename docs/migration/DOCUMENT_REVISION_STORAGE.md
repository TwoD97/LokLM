# Explicit document revision storage — source only

This slice implements the missing storage primitive in the isolated `TwoD97/loklm-document-refresh` checkout based on `476ca8cd1c435b3198539d82d266e7553562fba8`. The new integration binary compiled and **11 tests passed**, but consolidated validation remains incomplete: the runner stopped on a retained child after command exit0. No desktop command, file picker, filesystem reader, parser, model call or UI action is accepted by this storage evidence. Ordinary import and its changed-source refusal remain unchanged; this primitive is not full import/update parity by itself.

Owned production file: `native/crates/core/src/store.rs`. New synthetic tests: `native/crates/core/tests/document_revisions.rs`. No module exports, manifest, lock, dependencies, vendor files, compiled release checkout or original fixtures changed. `DOCUMENT_REVISION_UI_PLAN.md` is owned separately by the UI audit agent.

## Public caller contract

```rust
Store::document_revision(document_id, &ticket) -> Result<DocumentRevision>
Store::revise_document(&expected, mode, input, &ticket) -> Result<RevisionOutcome>
```

`DocumentRevision` has private fields and no deserialization/constructor. It belongs to one open `Store`; reopening the same database invalidates old ownership. Getters expose `document_id`, `digest`, `source_path`, `title`, `mime_type`, `content_hash`, `source_mtime`, and bounded `generated_text`. Desktop code retains the snapshot server-side while reading/parsing; a client-supplied digest is an optimistic comparison, not a replacement for the owned object. Existing per-operation Ticket/workspace/generation publication rules remain necessary.

`RevisionMode` explicitly distinguishes:

- `Refresh`: equal raw SHA256 updates `source_mtime` and clears missing/dismissal markers without parsing, chunk replacement or summary/vector/citation changes. A different hash requires prepared chunks.
- `Reindex`: always retires/replaces chunks, even with identical bytes/hash; preserves document path/title/MIME/generated text.
- `ReplaceSource { source_path, title, mime_type }`: checks target collision inside the write transaction, updates these fields and clears `generated_text`, then replaces chunks. Same document ID and organizational associations remain.

`RevisionInput { source_bytes, chunks: Option<&[DocumentChunk]>, source_mtime }` receives one caller-owned raw source read plus its prepared parser result. Hashing is performed here over the original bytes, not over decoded/stored chunks. The caller must ensure chunks describe those same bytes; this method is not a parser or a filesystem immutability proof. `None` chunks is accepted only for same-hash Refresh; every changed/forced/replacement operation requires nonempty validated chunks. Supplied mtime is stored exactly, including `None` for an unknown timestamp. Missing files must use a later explicit metadata operation; do not manufacture empty bytes/hash to represent absence.

Outcomes are `Unchanged { document_id }` and `Reindexed { document_id, chunk_count, retired_chunks, retired_citations }`. This is storage publication, not successful embedding. The existing pending Index/preflight/input-snapshot workflow still owns model admission and vector publication.

## Snapshot and transaction semantics

Snapshot reads are one read transaction. A domain-separated, type-tagged, length-delimited SHA256 covers source metadata/status/counts/missing fields/generated text and ordered chunk IDs, ordinals, stored text/context/page/heading/language/token metadata plus native chunker version/lossless UTF16/digest/storage-change provenance. Including fresh chunk IDs makes identical-byte rechunking invalidate earlier snapshots. No public serialized payload can construct the private store owner.

Derived vectors, embedded flags, summaries and organizational tags/folders/pinning are excluded from the digest. Background Index should not invalidate an unchanged source; organizational changes survive replacement. Generated source content is included so an edit during preparation invalidates the old request.

Revision validates prepared chunks before mutation, then opens an immediate transaction and compares the complete current snapshot. Target collision and existing native cascade schemas are checked before retirement. Successful replacement deletes old chunks (FTS/native vector/input/provenance/citation cascades), inserts fresh AUTOINCREMENT chunk IDs and provenance, resets summary/summary embedding/summary identity and document token count to0, updates chunk count/size/hash/mtime, clears missing markers and publishes ready lexical/source data. It preserves the document row, added time, tags, folder assignment, pin and conversation document selection. Saved message text remains; old citation rows are retired, never redirected to new chunk text. A stale vector input for a retired chunk cannot publish through existing `put_vector_for_input`.

Unselected legacy documents/legacy vector files are not rewritten or backfilled. An explicitly selected legacy row can be replaced and its new chunks gain current provenance. No Lance cleanup adapter is added; only the native SQLite derived tables participate atomically. Unsupported NUL/unpaired UTF16 still allow lexical/source reading and retain the existing explicit embedding limitation.

Bounds: source bytes16MiB (original50MiB remains a gap), prepared output32MiB /50000 chunks /2000 UTF16 units per chunk /4096 UTF16 heading units, expected snapshot50000 rows /64MiB encoded values, non-generated source metadata64KiB, generated text16MiB, replacement path/title4096 UTF16 each and MIME256bytes, citation retirement1000000 rows. SQLite still owns its internal page/value buffering; these are admission/copy/hash bounds, not a claim to cap the entire SQLCipher process memory. Cancellation is checked before/through chunk work and before commit; SQLite statement cancellation/kernel preemption is not introduced.

Pre-commit error/cancellation rolls back source metadata, chunk retirement, cascades and new rows. Revocation after a successful commit can suppress the result without undoing that commit; caller must reread current state rather than promise rollback. There is deliberately no public test callback or unsafe pointer hook.

## Two original baselines, not interchangeable

Older fixture baseline, `E:/Projects/4Ie/LokLM`:

- `src/main/services/documents/DocumentService.ts`, SHA256 `adb767404ab2b85bd9058ccd804b2855784264833024135b104eedff2ccb3285`, Replace/Refresh/Reindex at182–310.
- `src/main/db/sqlite/WorkspaceDb.ts`, SHA256 `0acb3818e28c861c79a88a30dc1c27c7dedad49aece71cc829849c2c4079fac1`, reset transaction277–287 and persist517–554.
- `src/main/db/sqlite/schema.sql.ts`, SHA256 `fb657e89dc5c5462708c90e7e9f7b7a67564306012e75b3a572da855484b25a5`, citation cascade89–98 and FTS triggers.

Retained newer Electron parity target, `C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/src/main/services/documents/DocumentService.ts`, SHA256 `4aa82867db9139da92b0892270af902ce05aa9af54111ad8fc3363caa0b8039f`: parent review identifies committed hardening in `b654d50e`, `5012a444`, `40fe5131`, `ef999ebb`. It additionally handles session/workspace ownership, stopping older document indexing, earlier collision checks, generated-source behavior and improved refresh guards. The UI audit documents those exact later call paths. The older audit alone is insufficient to claim full parity. This primitive's store CAS/collision check and successful Replace clearing generated text are compatible with the later direction; it does not implement the remaining caller/session/generated-file logic.

Both baselines preserve document identity while retiring old chunks/citations. The original reset, later metadata, parsing, chunks and external vectors do not form one transaction. Native pre-commit preservation is an intentional improvement; do not describe it as exact reproduction of the original failed/queued-cancelled empty-index interval. Original `persistChunks` updates chunk count; native resets document token count to0 rather than claiming a summed document token count as original behavior.

## Prepared test coverage and validation status

Eleven new synthetic test groups cover:

1. Changed Refresh, same document/organization/message retention, citation/FTS/dense/native-binding retirement, late old-vector rejection and encrypted reopen.
2. Same-hash Refresh without chunks/parser, metadata-only touch/missing clear and preserved summary/vector/citation rows.
3. Same-bytes forced rechunking, fresh chunk IDs, stale snapshot rejection and unchanged ordinary import contract.
4. Replace target collision/malformed chunks with no retirement; successful path/title/MIME update and generated-text clearing.
5. Foreign store ownership and stale stored text/provenance/generated text.
6. Injected failure on the second new chunk restores old chunks/citations/vectors/FTS after retirement was attempted.
7. NUL source remains lexical-only; unselected legacy metadata/provenance stays unchanged.
8. Explicit selected legacy revision adds only its new provenance.
9. Malformed native vector cascade schema and excessive snapshot metadata refuse safely.
10. Pre-cancelled and revoked Tickets preserve existing source.
11. Existing-style SQLite writer-lock observation followed by cancellation; original revision remains after rollback. This observes an admitted write transaction, not a deterministic particular SQL instruction. No post-commit rollback claim is tested or made.

Validation checkpoint: `revision-core-20261121-plan` failed before Cargo because cmd.exe argv0 used forward slashes; exact environment-only probes identified and corrected this without adding PowerShell/download paths. `revision-core-20261121-attempt2` compiled the unchanged source in66seconds, then all11 new tests passed in2.67seconds. Command1 exited0, but its Job retained an unidentified descendant for more than5seconds. The runner stopped, terminated only its owned Job and verified owned0 and unchanged sources. This remains a failed consolidated attempt, not a passing cleanup gate. Its command1 log SHA256 is `6cef40408b760593d7e1ac7c3f309fedff7908a717f2aabf4d0ef3e6c4eb4f77`. The four affected suites and strict Clippy have not run. No model/UI or fixture capture ran, and no commit/staging was performed. A separately reviewed same-cache continuation must retain the failure evidence and identify any repeated retained process.

Proposed scheduled validation, after resource transfer and review (not executed):

```text
cargo test --offline --locked --manifest-path native/Cargo.toml -p loklm-core --test document_revisions -j 2 -- --test-threads=1
cargo test --offline --locked --manifest-path native/Cargo.toml -p loklm-core --test versioned_imports --test parsed_sources --test document_library --test scoped_retrieval -j 2 -- --test-threads=1
cargo clippy --offline --locked --manifest-path native/Cargo.toml -p loklm-core --all-targets -j 2 -- -D warnings
```

Use the coordinator's established bounded SQLCipher/toolchain environment. Do not download dependencies, broaden to engine features, or treat a cache/compile failure as a passing storage check. Caller/UI/native acceptance and actual original reference captures remain separate gates.

## Manual testing

There is no UI action wired by this slice. After caller integration:

1. In a disposable workspace import synthetic Markdown, index it, tag/pin/file it, save an answer with a citation and record IDs.
2. Edit and explicitly Refresh/Reindex. Verify same document identity/selection/organization, fresh readable/searchable text, retired old hits and declared citation removal with saved answer text retained.
3. Touch without changing bytes and Refresh; verify no new chunk IDs. Reindex identical bytes with prepared changed chunking; verify new IDs and pending embedding work.
4. Replace source with another document's path, cancel before commit, inject insertion failure and issue an old snapshot again; verify no mixed revision or silent overwrite. After committed cancellation reread storage and report the committed state honestly.
5. Reopen encrypted storage and check source/FTS/pending vectors. Confirm old vector results cannot attach to new chunks, NUL/unpaired input stays explicitly unsupported for embeddings, and unrelated legacy records are unchanged.
