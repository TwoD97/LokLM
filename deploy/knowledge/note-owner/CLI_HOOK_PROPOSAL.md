# Exact next CLI integration boundary — review before applying

The runtime/controller and exact isolated hook candidate now exist; neither has been applied to the CLI or an image. See [RUNTIME_INTEGRATION.md](RUNTIME_INTEGRATION.md) and [the hook candidate](../note-owner-cli-patch/README.md). Dockerfile/Compose/defaults remain untouched. The private operator channel and actual encrypted fixture remain pending. The authentication patch directory is separate.

## Startup and retirement anchors

Pinned upstream is `5b57324bc72a6c7a330c280b876ae9c6f8e83221`. In `src/apps/cli/commands/runCommand.ts`, the `daemon` branch awaits `core.services.control.activated`, performs initial `replicateUnattended`, checks completion, and calls `replicationScheduling.markInitialOneShotSatisfied()`. Only then does it restore sync settings via `restoreSyncSettings()`, which invokes the control lifecycle. [Exact daemon source](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/commands/runCommand.ts).

The proposed hook opens the reviewed policy/state after that successful initial replication, before admitting enrollment. Starting recurring queue work should occur only after `restoreSyncSettings()` has completed and the same physical database owner is still active. If the lifecycle swaps/retires it, discard this binding and reopen against the new owner under the same authority/state checks. Review actual owner lifecycle dispatch ordering before coding this rebind; do not capture a stale raw handle and assume settings restoration leaves it valid.

`CLIServiceModules.ts` already installs loaded/before-unload/unload handlers for filename delivery and watchers. `main.ts` routes SIGINT/SIGTERM through control unload. Register enrollment retirement before database closure: stop admissions/timer, cancel only the current finite changes feed, drain the one already-dispatched write/state acknowledgement, then close the owner-state lease. Never race a started write against shutdown and report it cancelled without effect. [Composition](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/serviceModules/CLIServiceModules.ts), [main](https://raw.githubusercontent.com/vrtmrz/obsidian-livesync/5b57324bc72a6c7a330c280b876ae9c6f8e83221/src/apps/cli/main.ts).

## Runtime loading and reviewed file ownership

The upstream CLI bundles to `dist/index.cjs`. Do not blindly bundle the isolated `.mjs` files: their verified parser loader uses `import.meta.url` and adjacent provenance files. Copy `note-owner/` and `note-identity/` as runtime ESM directories under `/app/`, preserving their relative imports and manifests. A small CLI shim should dynamically import a fixed deployment-owned module path computed relative to the actual CLI installation, never an arbitrary path supplied by a request. It passes existing services, the upstream `parseFilePath` function and explicit owner lifetime hooks. Runtime YAML root is the existing `/app/node_modules/yaml`, hash-checked before parsing. No new package/version/network dependency is needed.

Implemented for review are `runtime.mjs`, `inventory.mjs`, `mirror.mjs`, `control.mjs`, `settings-boundary.mjs`, `daemon.mjs`, durable mirror state, and the isolated `note-owner-cli-patch` shim/applicator. Proposed COPY/apply edges and the private same-owner socket remain unimplemented. Avoid a second process opening the database merely to preview/review work.

Policy must explicitly identify the configured authority, selected owned vault and “newly arriving document IDs after activation baseline.” Disabled is the default. First initialization is a distinct operator-approved action invoking `previewActivation`/`activate`, not an automatic fallback when restart cannot open state. Historical mutation uses separate exact-revision/hash approval batches. Subsequent daemon starts use `open` only. A missing state file/document or copied/mismatched owner is a repair/reapproval condition, not permission to adopt today's notes as a new baseline.

## Mirror publication gate

The cached `ServiceDatabaseFileAccessBase` emits `EVENT_FILE_SAVED` without path/revision after storage; that event is not proof of local reflection. `ServiceFileHandlerBase.dbToStorageWithSpecificRev` calls protected application with `allowExistingConflicts=true`, so it must not be treated as the safe automatic enrollment route simply because `force=false` was supplied.

The candidate is the existing generic protected `fileHandler.dbToStorage(path, path, false)`, after verifying the expected head is current and unconflicted. Assert the configured `writeDocumentsIfConflicted` setting is false. This route selects the current revision under the upstream document lock and preserves its unsynced-storage protections, but it can return true for a policy skip. Therefore, afterwards read the actual mirrored bytes through the owning storage service, compare the planned hash/UUID exactly, and recheck the clean expected database head. A newer edit, unresolved conflict, skip, deletion or mismatched bytes remains reflection-pending/unconfirmed; no force retry. The future controller must persist this additional publication state before it reports ready.

The source-reviewed implementation binds the actual owning `FileAccessCLI` and calls its inherited `vaultReadBinary` rather than Markdown's text-decoding `readFileAuto`. Synthetic tests cover exact bytes, changing stat/head, skipped reflection and durable pending state. The actual pinned services/filesystem and encrypted fixture remain necessary; source inspection and doubles do not prove local reflection or peer delivery.

## Initial identity inventory and readiness

Before declaring full readiness, perform read-only existing-ID inventory without mutating historical notes, and/or require successful Rust reconciliation of the mirrored vault. The current state baseline is not such an inventory. A newly arriving copy of a historical UUID must remain unchanged and be surfaced as duplicate, not assigned a second source identity or treated as unique by an incomplete ledger.

The readiness result should combine current database confirmation, verified local mirror, pending/blocked/review diagnostics, conflict/duplicate validation and the existing sync-health status. These checks do not claim remote peer delivery from a local read alone; actual peer interoperability is an acceptance gate, not an inferred per-request receipt.

## Required actual fixture

1. Create a normal human-named note on peer A without `loklm_id` and with ordinary tags/block properties. With enrollment disabled, both peers must preserve its bytes and report the unmet identity condition.
2. Enable the selected authority once through the reviewed setup path; historical enrollment is a separate exact approval. Create another ordinary note. Verify one canonical ID, unchanged old bytes outside the insertion, exact returned revision, local mirror, encrypted peer-B readback and Rust index admission.
3. Edit, rename and delete, then restart. Confirm UUID stability, positive old tombstone transfer without note rewrite, no new baseline on restart, and deletion retirement. Test a historical UUID copy and same-path recreation explicitly.
4. Inject current-note edit/delete, old-path resurrection, incoming offline conflict, queue saturation and lost acknowledgement. Preserve original branches, stop uncertain automatic retries, retain visible review diagnostics and ensure unrelated admissible arrivals continue.
5. Verify only one configured deployment authority is enabled. An independent offline actor cannot be excluded by `_local` state; conflicts are preserved instead of claiming a global lease.

The owner helper tests and root's cached-service contract tests are prerequisites. They do not satisfy these actual PouchDB, filesystem, encryption, two-peer or Rust-index gates.
