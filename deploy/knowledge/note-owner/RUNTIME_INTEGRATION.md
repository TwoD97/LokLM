# Owner runtime candidate — source and synthetic acceptance

This slice adds actual-service bindings, a serial controller and an isolated pinned CLI hook. It has not been installed in a daemon/image. The private operator socket is still a reviewed proposal, and the actual ordinary-note encrypted two-peer/Rust-index gate remains open.

## Preserved authority and startup

The controller receives the already-owned `services.database.localDatabase` and its `localDatabase` PouchDB handle. It never constructs a database. It binds the configured canonical authority, physical `raw.id()` and selected absolute vault root; an old primitive-only state lacking that deployment binding is refused rather than silently adopted. State initialization requires a separately obtained exact preview digest; historical proposals at initial setup require their separate revision/hash digest. Normal resume never constructs a fresh baseline.

Lifecycle generation is captured when a serial operation is queued. Suspension invalidates old preview/resume/tick work before it can bind again. Already-dispatched effects are awaited; uncertain intent survives, and no optimistic cancellation receipt is substituted. The enabled shim installs a per-instance settings wrapper before registering owner lifecycle handlers or starting recurring work. Independent hold tokens cover overlapping/nested settings operations, suppress intermediate `onResumed`, and retain a paused failure if the original call throws. The original receiver/arguments/result/error and another owner's replacement method are preserved.

This wrapper is necessary because cached commonlib `ControlService.applySettings` ignores a false return from its bail-on-failure suspension aggregate. A late handler alone can be skipped. Before-unload uses the sequential settled aggregate; database close follows the unload aggregate. The owner drains when its handler is reached, not before all earlier registered handlers. Source hashes are recorded in `runtime-validation.json`. These are source-reviewed contracts plus synthetic barriers, not a real CLI lifecycle execution claim.

## Inventory and publication

`inventory.mjs` takes one metadata-only bounded `allDocs` snapshot, reads selected current note revisions, and checks the final physical DB/sequence again. Bounds are 100,000 metadata rows, 64 MiB total source and 4 MiB per admitted note. Existing UUIDs, including historical notes excluded from mutation, enter a transient readonly inventory. Duplicate UUIDs block admission. Durable owner identities remain authoritative during positive-tombstone rename transfer. No historical body is rewritten by inventory.

A review row is not blindly excluded. For an existing-policy refusal, the runtime obtains exact id/revision/type metadata, validates the actual parser path, and excludes only positively established non-Markdown attachments or an explicit target-policy false result. Unsafe/unknown target paths and uncertain note headers/conflicts fail closed. Operator review exposes at most one bounded id/revision/path/reason diagnostic; count-only status contains no paths or contents. This conservative unknown-target gate can pause new mutations until that note is reviewed. It does not claim missing identity information is absent.

Every normal enrollment result becomes a durable `mirror` receipt before generic protected reflection. Reflection requires `writeDocumentsIfConflicted === false`, calls `fileHandler.dbToStorage(path, path, false)` and never uses the specific-revision route. True can mean a policy skip, so completion additionally reads exact binary bytes through the existing `FileAccessCLI`, checks UUID/hash/stat and rechecks the current clean database head. Any mismatch retains pending work. Restart recovery checks only; another reflection requires an explicit current-work digest. A waiting mirror does not prevent unrelated arrivals being processed. Changes to protected pending work produce durable metadata reviews rather than replacing its intent.

The mirror's pre-read stat bound does **not** impose a hard maximum on a racing native `vaultReadBinary` allocation: a file could grow after the stat. Oversized/mismatched results are rejected after the owning reader returns, but this slice does not replace the reader with a limited streaming API. Exact hash/stat/head checks are a point-in-time observation, not a filesystem transaction or global freeze. Rename transfer rechecks both old and new heads after reflection, but a later independent resurrection remains possible and is surfaced through the retained owner/change records.

The runtime does not declare full readiness from an empty queue or a local acknowledgement. Current Rust reconciliation, sync health and real peer confirmation are separate. Existing default helper diagnostics still truthfully describe only database enrollment; runtime status adds explicit unproved filesystem/replication/vault-wide readiness fields.

## Bounded operator surface

`control.mjs` is a pure 64-KiB request dispatcher with fixed actions and no force/arbitrary-path execution fields. Review is paged at at most 16 pending and 16 review entries. [PRIVATE_CONTROL_PLAN.md](../note-owner-cli-patch/PRIVATE_CONTROL_PLAN.md) specifies a private owned Unix socket, permissions, limits and cleanup for review before implementation. No listener has been started or implemented here. Initial historical approvals are supported; a later historical batch-preview/approval API for an already initialized owner remains a separate required usability slice.

## Validation and limits

Run `node --test --test-concurrency=1 deploy/knowledge/note-owner/owner.test.mjs deploy/knowledge/note-owner/runtime.test.mjs`. Tests use synthetic documents and injected storage/services only. They cover the prior 28 owner cases plus inventory, ordinary new-note acknowledgement ordering, reflection failure/recovery, attachment interoperability, historical duplicates, control validation, stale queued work, skipped suspension, nested/overlapping settings, original errors and unload while settings is pending. The mapper itself remains byte-identical to the earlier six actual-service contract tests; those tests do not validate the new reflector/controller.

The initial new tests exposed a self-write revision that blocked pending reflection; queue handling was corrected without replacing durable work. Exact pinned hook tests exposed a blank-line mismatch in the proposed source anchor; the anchor was corrected and all three source tests passed. No source mismatch was ignored. The TS shim/real CLI build, real PouchDB/local filesystem reflection, private socket, duplicate deployment-owner fixture, encrypted two-peer transfer and Rust indexing are unrun.

## Manual testing

1. Run the synthetic Node command above in the repository and the hook's three source tests using the approved pinned source cache. Expect no services, sockets, vaults, models or Docker activity.
2. In the eventual disposable image fixture, start with enrollment disabled and an ordinary note without an ID. Verify bytes remain untouched. Enable a configured authority, request preview, then explicitly approve initialization; restart must reuse that exact baseline.
3. Create a human-named new Markdown note with normal YAML plus a binary attachment. Confirm exactly one UUID insertion and byte preservation, successful local binary readback, encrypted peer readback and Rust source admission. This is the required live gate, not yet executed.
4. Introduce a historical UUID copy, malformed target header, unsynced local edit, incoming conflict or reflection skip. Expect no forced overwrite and a bounded operator review. A binary non-Markdown attachment must not block new Markdown enrollment.
5. Pause/reconfigure with an earlier failed suspension callback; queue preview/resume before suspension, overlap settings calls, throw from the original method, and unload while it is pending. Confirm no stale rebind/write or restart after close.
6. Restart after a database write but before mirror confirmation. Expect read-only recovery. Explicitly approve a matching reflection retry, then rename/delete and race old-path resurrection; preserve branches and report uncertainty rather than claiming global atomicity.
