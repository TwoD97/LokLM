# Proposed next owner integration (not implemented)

The isolated primitive and actual YAML parser tests are ready for review. No production hook, database owner, configuration or readiness route is changed by this directory.

## Concrete port mapping

Use the existing `core.serviceModules.databaseFileAccess` and `services.database.localDatabase` belonging to the CLI daemon. Never instantiate another PouchDB owner. The inspected cached commonlib declarations establish:

- `getDBEntryMeta(path, options?, includeDeleted?)` returns metadata, including `_rev`, through the existing owner.
- `databaseFileAccess.fetch(path, revision, waitForReady, skipCheck)` reconstructs a `UXFileInfo` whose `body` is a Blob, but does not return the revision. The mapper must read/validate the exact metadata revision separately, not invent a revision from the Blob.
- `databaseFileAccess.storeWithLiveBaseRevision(file, expectedRevision, false)` is the bound write used by this primitive. Preserve `this` when passing it.
- `localDatabase.localDatabase` exposes the owner's raw PouchDB handle for replication/change feeds. Its declarations explicitly distinguish retired read waits from started writes that must finish.

Implement an owner-only adapter module that validates the upstream branded path and target filter first. `readRevision` reads metadata with the requested `rev`, rejects absent/mismatched/deleted state, fetches that same revision, converts its Blob to bytes, and attaches current conflict metadata from a separate head read. `readHead` uses no revision override, includes deletions and conflicts, and maps both `_deleted` and `deleted`. The primitive's final head check catches intervening local changes; the write itself retains MVCC protection.

`knownIdentity` and `identityOwner` require persistent enrollment state, not upstream method aliases. Specify its owner, storage protection, transaction/ack recovery and bounded retention before implementation. Record UUID/document locator/revision/hash/insertion metadata only. A document locator helps detect removal at that location; it cannot prove an unenrolled rename's ancestry. A failed/incomplete acknowledgement is recovered by rereading the enrolled revision, never issuing an unconditional rewrite.

## Actual change-delivery boundary to review

`EVENT_FILE_SAVED` has **no payload** in the inspected implementation/declarations; it cannot supply a reliable changed path/revision. Do not wire an automatic rewrite directly to that event.

The smallest candidate is a bounded subscription to the existing owner's PouchDB `changes` feed, installed in the CLI composition/startup lifecycle after explicit owned-vault enrollment consent and stopped before database retirement. It must filter metadata roots from chunk/internal documents using upstream type/path helpers, capture a specific revision, and enqueue only admitted Markdown work. Keep the initial historical-note preview/approval separate from future creations. Persist a reviewed checkpoint and queue state so restart does not silently enroll previously unapproved historical notes or lose opted-in creations. Treat the enrollment write's own change as an idempotent existing-ID observation.

Before editing this hook, review the exact pinned CLI lifecycle and replication/reflection implementation for subscription cancellation, metadata-type helpers, revision-to-path mapping, existing serialization and conflict publication. The inspected declaration establishes access to the handle; it does not establish an already validated subscription implementation. Do not checkpoint past blocked work and then claim it enrolled. Expose pending/blocked counts without note contents. Do not let a pending note cause a successful readiness claim.

The proposed ownership for the next slice is a new integration patch directory distinct from `couchdb-auth-patch`, its owner adapter/lifecycle tests, and a narrowly reviewed LiveSync Dockerfile copy/apply edge. Initial service configuration should stay disabled. A human-readable ordinary filename remains unchanged; no per-note preprocessing command is introduced.

## Required real acceptance

Use the pinned encrypted two-peer fixture. Create an ordinary no-ID note containing tags, quoted unrelated properties and a block string; enable the selected owned-vault policy once and observe automatic enrollment on later creations. Verify returned revision, exact insertion/readback, second-peer bytes, Rust indexing, normal edit/rename/delete and restart. Add barriers for edit/delete between read and write, conflict arrival after a local snapshot, acknowledgement loss, authority duplication and queue saturation. Confirm no raw content in status/logs, no writes before opt-in, no force retry, and preservation of old index/readiness failure while enrollment is unresolved.

These gates remain unrun. Passing the injected CAS and actual YAML parser tests does not prove upstream database-write, encryption, reflection, ordinary Obsidian UI or distributed identity behavior.
