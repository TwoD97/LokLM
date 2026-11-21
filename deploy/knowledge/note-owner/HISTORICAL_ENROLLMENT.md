# Explicit enrollment of selected historical notes

An initialized owner can now preview and approve a bounded selection of notes that existed in its original activation baseline. This is separate from the future-arrivals policy and never creates a new baseline. The production dispatcher, controller and durable-state implementation are covered by synthetic service/storage tests; actual compiled CLI, socket-to-controller and encrypted peer execution remain pending.

## Private control contract

Send `{"action":"historical_preview","paths":["Older note.md"]}` through the existing private control client. One to sixteen distinct valid Markdown paths are accepted. The owner inventories current identities, then reads each selected exact revision and source hash. Each document ID must belong to the original baseline and must not already be pending, managed, retired or held for review. The result contains only selected ID/path/revision/SHA256 metadata, the authority/database/vault activation binding, and its `consentDigest`; it contains no note bodies. It is read-only.

After reviewing that exact result, send `{"action":"historical_approve","consentDigest":"<returned digest>"}`. No paths, proposals, force option or replacement bytes are accepted in this call. The controller consumes its in-memory preview, refreshes identity inventory, rechecks every selected revision/hash, and admits the complete batch in one existing `_local` revision-CAS write. The aggregate pending limit remains 64. The baseline, activation digest, future-arrivals policy and feed checkpoint remain unchanged. The operation also works when future arrivals are disabled. It queues enrollment; it does not claim the note write, mirror, peer replication or Rust reconciliation has finished.

Preview/approval requires an active configured, unsuspended owner. Pause, settings retirement, restart or binding change invalidates the preview. A failed consumed approval requires a fresh preview. An unknown state-write outcome faults the existing owner state and is not automatically retried. A lost successful response is likewise not an instruction to retry a mutating request blindly: inspect current status/review state first.

## Concurrency and preservation

The state batch is atomic; source notes and the state document are not one cross-document transaction. A source edit after the final inspection can leave the exact older proposal queued. The existing queue rechecks current head, revision, hash and conflicts before its write, and the underlying write retains live-base revision CAS. A stale historical proposal is blocked for review and never coalesced into the latest revision. There is no claim of all-or-nothing effects across several notes: each queued note has its own durable intent, write and verified acknowledgement.

The new boundary test injects the source change at the third database identity read: two reads bracket the inventory and the third is the state-CAS admission check. It proves that the old proposal remains exact and that the next processing step blocks it before a note write. A separate test suspends the owner at that same final awaited boundary and verifies no state or note write.

An initial test incorrectly injected this change on the second identity read, before selected-note reinspection. Its failure was retained in the validation report (86 pass, 1 fail); only the test trigger/comment was corrected. The corrected combined suite passes 87 tests. These are injected storage/service tests, not actual CouchDB or CLI acceptance.

## Rust indexing prerequisite

The current Rust `FilesystemVault::scan` rejects the entire scan when any Markdown note lacks a valid `loklm_id`. It does not silently exclude that note. An existing index is preserved on scan failure. Therefore the real integration fixture must first prove that historical bytes stay untouched through activation, new-note enrollment and restart; then explicitly review and approve its historical fixture note before requiring successful indexing of the whole vault. Do not weaken this scanner invariant to make the fixture pass. An operator who leaves older notes unapproved must see that readiness remains incomplete.

## Manual testing

1. In a disposable owner-enabled vault, create two UUID-free Markdown notes before activation. Initialize with no historical approvals. Create a third note afterward; verify only the new note is enrolled and both older notes remain byte-identical.
2. Use the private client to preview one older path. Review its exact path/revision/hash and digest. Confirm no note or state write occurs until approval. Approve that digest; wait for queue settlement and exact mirrored bytes. Only the selected note receives its UUID; the other remains untouched.
3. Preview another old note, edit it, then approve. Expect refusal without partial batch admission. Repeat with pause/resume between preview and approval; expect a fresh preview to be required.
4. Select duplicates, more than sixteen paths, an already managed note or a post-baseline arrival. Expect refusal. With 63 pending jobs, approval of two more must admit neither.
5. Restart with the same authority/database/vault and verify the original baseline and completed identities persist. Run the real peer and Rust checks separately; any remaining UUID-free Markdown keeps full reconciliation unready.

Automated command from repository root:

```text
node --test --test-concurrency=1 --test-timeout=5000 deploy/knowledge/note-owner/owner.test.mjs deploy/knowledge/note-owner/runtime.test.mjs deploy/knowledge/note-owner/socket.test.mjs
```
