# Single-owner enrollment state and queue

This directory binds the existing LiveSync service API and implements bounded local ownership state. The opt-in daemon hook and Docker target now exist as source; the compiled owner image and complete actual owner workflow are still unaccepted. No user vault, actual PouchDB write, encrypted replication or filesystem reflection was exercised by the synthetic owner tests. Default deployment remains disabled; see [NOTE_OWNER_DEPLOYMENT.md](../NOTE_OWNER_DEPLOYMENT.md).

The next code-only controller, inventory, protected mirror verifier, lifecycle/settings boundary and isolated CLI hook now exist; see [RUNTIME_INTEGRATION.md](RUNTIME_INTEGRATION.md). The sections below retain the primitive's database-only evidence separately from those new synthetic runtime tests. The private operator transport has separate actual Linux socket evidence; actual composed CLI and encrypted owner integration remain pending.

## Implemented boundary

`mapper.mjs` accepts already-open `databaseFileAccess`, `LiveSyncLocalDB`, `PathService`, upstream `parseFilePath`, a read-only identity-state interface and an active-lifetime predicate. It never constructs a database. Every path is checked explicitly against the upstream target filter; the unusual upstream read `skipCheck` conditions are not trusted as the sole guard. Raw metadata binds document ID, stored path, revision, type, size and times before exact-revision Blob reconstruction. Both deletion flags and current conflicts are retained. A missing current raw document is accepted as a tombstone only through the upstream include-deleted lookup returning positive deleted metadata; an ordinary 404 is not proof of deletion.

Writes bind the actual `storeWithLiveBaseRevision` method and preserve `this`, require target checks, recheck the current head and conflicts, and await the dispatched write without racing it against caller retirement. The primitive then verifies the exact returned revision and bytes. Started writes are not reclassified as no-effect merely because the owner retires.

`state.mjs` uses only the existing raw owner's `id()`, metadata-only `allDocs`, and standard `_local/loklm-note-owner-v1` get/put with ordinary revision CAS. Its state is bound to an explicitly configured lowercase authority UUID and the physical database ID. Upstream cached `replication/couchdb/fastForward.js` itself uses `local.id()` to bind database identity. A same-handle lease prevents duplicate local controllers; state CAS rejects competing stale writers. There is **no distributed lease** and no claim to detect an independent offline/noncooperating enroller. One configured server sidecar is the deployment constraint.

Activation is an explicit operation, distinct from restart. `previewActivation` takes one bounded metadata-only `allDocs` result with `update_seq`; all rows must fit and match `total_rows`, with no moving pagination. It returns a digest binding the authority/database, future-arrival policy, baseline IDs/revisions and sequence. The activation call requires this consent digest. Historical mutation approvals during initial activation have a separate digest over exact ID/path/revision/SHA-256 proposals and must match the baseline revision. Later explicit selections retain baseline membership but bind freshly reviewed current revisions; see [HISTORICAL_ENROLLMENT.md](HISTORICAL_ENROLLMENT.md). Merely enabling future arrivals does not approve historical notes. Restart uses `OwnerState.open`; missing, corrupt, mismatched or noncanonical state fails rather than rebuilding a baseline. Digests detect inconsistent consent/state, not malicious tampering by a storage administrator.

The policy means **newly arriving document IDs after the activation baseline**. It does not prove when a note was originally authored on an offline peer. Old baseline IDs edited later remain historical. A newly arriving offline document is covered only by the explicit future-arrivals policy. Finite pages use the existing raw `changes` feed with `live:false`, 32 rows maximum and numeric local sequences. The queue itself installs no timer; the new explicitly started daemon candidate schedules bounded ticks and has not been run. Metadata inspection, admitted proposals/review exclusions and the checkpoint are persisted together in one local CAS. Inspection errors that may be transient hold the page; safely inspected policy refusals become durable review rows so unrelated arrivals can continue.

PouchDB documents `allDocs` metadata/update sequences and cancellable changes feeds. The actual local-adapter snapshot and race behavior still need the planned real PouchDB tests; synthetic API-shape tests are not a substitute. [Official API](https://pouchdb.com/api.html#batch_fetch), [changes feed](https://pouchdb.com/api.html#changes).

## Mutation, restart and review

`queue.mjs` serializes admission/execution. It persists a bounded intent containing the exact proposal, chosen UUID and planned output hash before calling enrollment. Success is acknowledged only after database readback. A write or acknowledgement uncertainty leaves durable intent; recovery reads only, requires matching current bytes/UUID and clean heads, and never repeats the old write. Matching bytes establish the currently observed result, not a causal proof about which lost response created it. Unmatched recovery requires review.

Queued future arrivals can coalesce a fresh inspected revision before intent. Historical approvals, durable intents and uncertain work cannot silently change revision. `reviewRetry` requires the exact current work digest, a separately consented fresh proposal digest, and a new exact-revision/hash read before queuing. `dismissPending` requires the reviewed work digest, moves the record to the durable dismissed list and frees pending capacity; future automatic processing of that document ID stays suppressed. `clearReview` is a separate explicit digest-bound acknowledgement/removal. Clearing a dismissed record re-exposes later arrivals to the configured policy and must be stated in the future operator UI. Neither dismiss nor retry claims an uncertain earlier effect did not happen.

Bounds are 100,000 baseline metadata rows (including chunks), 64 pending jobs, 256 review rows, 100,000 active/retired ownership records and 16 MiB total state. Capacity failures retain the old checkpoint and require explicit review; nothing is silently evicted. `diagnostics` exposes bounded counts/reasons, checkpoint and capacities without note bodies/paths. It labels its scope `database_enrollment_only` and keeps filesystem, replication and whole-vault uniqueness verification false.

An enrolled rename can transfer ledger ownership without rewriting note bytes only when the embedded UUID matches the exact prior owner, the old path is positively tombstoned without conflicts, and the new path/revision/hash is exact. Transfer remains durably pending across its state CAS, then both heads and bytes are rechecked. Resurrection during transfer creates a blocked review record; subsequent changes to the retired old owner create a durable diagnostic even when that ID is historical. Reads cannot prevent a peer changing a document after the last check; later reflection/index conflict checks remain required. No path/content similarity or plain 404 is accepted as identity proof.

## Important remaining readiness gates

The initial baseline contains IDs/revisions, **not all historical embedded UUIDs**. The ledger therefore cannot by itself detect a new copy bearing a UUID already present in an unregistered historical note. The new runtime adds bounded read-only inventory and synthetic historical-copy rejection without writing. Actual service/replication inventory and Rust's duplicate-validating mirror reconciliation remain required before readiness. Do not call the bare `identityOwner` ledger a whole-vault uniqueness proof. Ordinary same-path deletion/recreation and duplicate-copy resolution also need explicit lifecycle acceptance rather than inferred identity resets.

Database acknowledgement is not filesystem visibility or encrypted peer acceptance. `EVENT_FILE_SAVED` carries no path/revision. The exact-revision reflection method permits existing conflicts internally, while the generic protected method may return a successful policy skip. The CLI proposal therefore requires explicit safe reflection and exact mirrored-byte/clean-head readback before readiness. See `CLI_HOOK_PROPOSAL.md`.

## Manual testing

Run from the release repository root:

```text
node --test --test-concurrency=1 deploy/knowledge/note-owner/owner.test.mjs
```

1. Verify ordinary no-ID input reaches exactly one live-base write with target checks and exact readback; denied targets, wrong paths/revisions, reconstructed-size mismatches and retired owners must stop before mutation.
2. Exercise initial preview/consent and restart tests. Historical edits must not become future arrivals; corrupt/missing state must not be regenerated; authority/database mismatches must fail without forced writes.
3. Exercise pending/review capacity, transient inspection failure, safe exclusion and explicit dismiss/retry. The checkpoint must not move past unpersisted or overflowing work; restart must preserve visible bounded diagnostics.
4. Exercise durable intent, lost acknowledgement and uncertain recovery. Verify no second mutation is sent. Rename must transfer an existing UUID with zero note writes, reject missing-old-path evidence, and surface resurrection.
5. Inspect the historical UUID-copy case: the additional inventory guard rejects the copy, while bare ledger diagnostics explicitly remain unverified for whole-vault uniqueness.

These are lightweight synthetic storage/service-double tests. Root separately owns the actual cached commonlib service-contract fixture under `../note-identity`; it is still not actual PouchDB/encryption/reflection acceptance. The later integration fixture must create an ordinary note without a seeded ID, replicate both ways, verify exact bytes, edit/rename/delete, restart, and reconcile Rust before any complete-feature claim.
