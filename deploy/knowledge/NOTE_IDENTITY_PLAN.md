# Ordinary Obsidian notes: identity enrollment proposal

Source-only audit, 2026-11-21. This document does not enable enrollment, change a vault, or establish runtime acceptance. No Docker, browser, model, build, or user-note access was used. Existing deployment and synthetic fixtures remain unchanged.

## Confirmed gap

`native/crates/knowledge/src/files.rs::Vault::scan` requires a valid unique frontmatter `loklm_id` on every Markdown file. A single ordinary new note without that field fails the whole scan. `index.rs::reconcile` completes the scan before mutations/deletions, so this failure preserves the old index; `service.rs::record_reconcile` marks readiness unsuccessful. It does not index the new note.

`Vault::import` assigns an ID only when explicitly creating a new file. `prepare_vault.py` prepares a separate copy while editors/sync are stopped; it is not an ongoing creation path. For missing IDs its UTF-8-sig decoding removes the BOM, so its transformation should not be reused as the lossless online writer. Existing valid-ID files retain their original bytes.

`deploy/knowledge/test_livesync.py:108` manually seeds the ID before exercising the real upstream CLI. That fixture proves enrolled-note sync, not ordinary Obsidian creation. Other Compose/gateway/model fixtures use the same assumption.

## A supported upstream write boundary exists

The Dockerfile pins LiveSync revision `5b57324bc72a6c7a330c280b876ae9c6f8e83221`. Its CLI composes `ServiceDatabaseFileAccessCLI`, a subclass of the common database-file service. The pinned root lock selects `@vrtmrz/livesync-commonlib` **0.6.0**. [CLI composition](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/serviceModules/CLIServiceModules.ts), [subclass](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/serviceModules/DatabaseFileAccess.ts), [package lock](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/package-lock.json).

The published package exposes `storeWithLiveBaseRevision(file, baseRevision, skipCheck)`, returning the resulting revision or `false`. It accepts a body-bearing file object, so enrollment need not rewrite the mirrored filesystem first. The service also exposes revision-specific `fetch` and conflict-revision reads. This is an appropriate integration point inside the existing daemon owner. [Published service implementation](https://unpkg.com/@vrtmrz/livesync-commonlib@0.6.0/dist/serviceModules/ServiceDatabaseFileAccessBase.js).

The underlying live-base implementation copies the caller's base into `_rev`, uses ordinary `localDatabase.put(newDoc)`, and converts HTTP-style status 409 to `false`. By contrast, its ordinary/force-base path can use `{force: true}`. Use the live-base operation; never substitute force-base, independent-root, or a read-latest retry. MVCC prevents advancing an already advanced local base; it cannot prevent an unseen offline peer from creating a later conflict. [Published entry implementation](https://unpkg.com/@vrtmrz/livesync-commonlib@0.6.0/dist/managers/EntryManager/EntryManagerImpls.js).

The public CLI `push` writes a local file then calls `storeFileToDB`; it has no caller-supplied expected revision. The documented CLI also requires one process per database directory. Therefore, neither a shell loop around `push` nor a second PouchDB-opening daemon is the enrollment solution. [Pinned commands](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/commands/runCommand.ts), [CLI documentation](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/README.md).

The package JavaScript above was inspected through a version-specific package mirror. Before applying an upstream integration patch, verify the actual installed package against the lock's integrity and inspect its matching declarations; this audit did not download/build a package archive.

## Recommended bounded implementation

Implement an **opt-in identity enrollment module in the existing LiveSync owner process**, alongside a separate narrowly scoped CLI integration patch. Do not put it in the CouchDB authentication patch directory. Keep Rust's vault access read-only and retain normal human-readable filenames.

First deliver a pure bytes transformer and an injected database-service operation, for example `enrollMissingId({path, expectedRevision, expectedSha256})`. The proposed request shape is new; it is not an existing public endpoint. An authenticated local management command can submit batches to that same owner. No second process may open its database.

1. Enrollment is disabled by default. An operator explicitly selects an owned vault and approves a preview of existing missing-ID notes, plus whether future ordinary creations should enroll automatically. Show counts and outcomes without exposing contents in logs. Startup or merely opening the vault must not silently enroll historical notes.
2. Read one live, undeleted, non-conflicted revision and its exact reconstructed bytes. Bind path/document ID, revision, and input SHA-256 for this operation only; these locate a version, not permanent note identity. Apply path/size/UTF-8 limits and reject attachments, malformed frontmatter, duplicate/invalid ID fields, and unsupported encodings.
3. If a valid ID already exists, preserve the entire input unchanged. Otherwise generate a random UUID once for this admitted operation. Splice only the new ASCII field/header at byte offsets. Preserve the original BOM, every existing byte, newline style, body, whitespace, and YAML formatting; do not parse and reserialize the document. Require exact opening/closing delimiter lines and a bounded supported frontmatter shape. Existing frontmatter gets one field; a plain note gets one new frontmatter block. Keep original and enrolled byte hashes and the insertion range.
4. Preserve original bytes through the existing encrypted revision history, and record only provenance metadata in the enrollment ledger. Do not claim indefinite raw-byte retention: history compaction can remove ancestors. If durable original bytes are required beyond upstream retention, a separately reviewed encrypted provenance store is a prerequisite; no plaintext body sidecar or logs.
5. Construct the upstream file object with the new byte-backed Blob, correct byte size, preserved creation time and an explicit edit timestamp. Invoke `storeWithLiveBaseRevision` with the exact observed revision and ordinary target checks enabled. Return the new revision on success. False/409 retires the proposal and reports changed-before-enrollment; it must not retry the same payload against a newer winner.
6. Let upstream reflection/replication publish that revision. Read back the returned revision and verify exact bytes/hash/ID before marking it enrolled. Use bounded retry scheduling with fresh reads; already enrolled notes are no-ops. A failed attempt may leave unused upstream chunks; do not invent deletion/garbage-collection behavior.

Only after the operation and conflict tests pass, connect it to the owner's accepted database-change lifecycle for future notes. A new change is queued once per revision, coalesced under bounded backpressure, and cancelled on owner shutdown. This requires reviewing the exact lifecycle hook and its file/reflection locking before edits; the inspected sources establish the service method, not a ready-made enrollment callback.

## Concurrency and identity rules

- Configure one enrollment authority per vault. A local mutex alone is not a distributed authority lease. Two independently configured enrollers must be detected/blocked during setup; otherwise two offline branches can receive different UUIDs.
- A concurrent local edit/delete advances the base and must prevent stale enrollment. An incoming offline conflict is retained and exposed, never auto-merged or force-resolved by this module. Recheck conflicts before/after publication and exclude unresolved identities from new index publication. A local clean snapshot is not proof that no offline branch exists.
- Ordinary edit and rename after enrollment preserve the embedded UUID. Delete retires that source through existing reconciliation. Never infer identity from content similarity, path, mtime, or filename. Renaming an unenrolled note can appear upstream as unrelated create/delete records: its lineage is unprovable without an upstream rename identifier. Retire the deleted-path proposal, enroll the surviving current note, and make no stable-ID claim for the pre-enrollment interval. A delayed branch that later reappears is a conflict/review case, not permission to resurrect it.
- Copying an enrolled note duplicates an ID; do not silently regenerate either copy. An explicit “copy as new note” action can assign a fresh UUID after confirmation. Invalid or manually removed existing IDs also require review; enrollment must not quietly sever an already indexed identity.
- Initially retain the existing fail-closed full-scan behavior while enrollment is pending. Add a bounded pending/blocked enrollment status to readiness so the operator sees why indexing is waiting. Do not change scan to silently skip missing/duplicate IDs: that could delete an existing indexed source. Partial indexing, if desired later, needs explicit per-source tombstone/pending semantics.

## Acceptance fixture and manual testing

These are proposed tests, not passed results. Use the existing isolated encrypted two-peer fixture with synthetic notes only.

1. Start with enrollment disabled. Create `Research/Ordinary new note.md` on peer A with ordinary content and **no ID**, then sync to B. Confirm both raw copies unchanged, a visible enrollment-required status, no successful new index claim, and old indexed notes preserved.
2. Enable owned-vault enrollment once, approve the existing-note preview, then let the owner enroll. Confirm one UUID, unchanged human filename, exactly one allowed byte insertion, the returned revision/hash, and identical enrolled bytes on both peers. Reconcile Rust and find the note by that UUID. No fixture helper may pre-seed its frontmatter.
3. Create a second ordinary note after opt-in without any manual enrollment command. Verify the same flow automatically. Repeat with BOM + CRLF, frontmatter comments/quotes, Unicode, empty body, and LF. Assert old bytes can be reconstructed exactly by removing the recorded inserted range.
4. Edit, rename, restart both peers, and delete the enrolled note. Confirm ID stability through edit/rename/restart, updated path/citations, and retirement after deletion; no UUID filename or repeated preprocessing.
5. Put a timing barrier between read and live-base write. Edit or delete the source, then release it. Confirm false/409, no overwritten content, no stale success, no resurrection, and a fresh retry only from newly read state. Also exercise rename before enrollment without claiming nonexistent lineage.
6. Create an offline concurrent branch, reconnect, and inspect all revision bodies. Confirm conflict preservation and enrollment/index publication blocked until explicit resolution. Test duplicate IDs, two attempted authorities, malformed frontmatter, ID removal, and existing valid IDs byte-for-byte unchanged.
7. Interrupt after successful upstream write but before ledger acknowledgement, restart, and replay. Confirm exactly one retained ID, no second annotation, and provenance recovered from the confirmed revision. Run real upstream chunk/encryption/reflection code, not just a mocked CAS.

The smallest first implementation is the transformer plus live-base operation and synthetic concurrency tests. Automatic lifecycle wiring and actual new-note encrypted interop are required before calling everyday Obsidian creation supported.
