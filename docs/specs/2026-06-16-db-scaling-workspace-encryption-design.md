<a id="design-db-skalierung--per-workspace-verschlüsselung"></a>

# Design: database scaling and per-workspace encryption

**Date:** 2026-06-16
**Status:** Fully implemented and integrated (engine, vault v5, LanceDB-only retrieval/ingestion, default workspace UI, v4→v5 migration, pgvector decoupled). Only packaging (Electron native rebuild) and live UI walkthrough remain, unavailable in this Node environment.
**Decision:** [ADR-0005](../adr/0005-per-workspace-scaled-encrypted-vector-store.md)

This implementation plan for ADR-0005 moves from a single
in-memory PGlite vault to disk-resident vector storage with
per-workspace block encryption supporting 100–500 million vectors.

<a id="ziel-in-einem-satz"></a>

## Goal in one sentence

Each workspace has an independently unlockable, block-encrypted
directory (LanceDB vectors + metadata DB). Only the active (or default)
workspace opens, so resident memory tracks the largest _individual_
workspace independently of total corpus size.

<a id="was-bereits-im-repo-liegt-dieser-branch"></a>

## Existing repository contents (this branch)

| File                                                         | Contents                                                                                                                           | Maturity                                      |
| ------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| `src/shared/workspaceStorage.ts`                             | `VaultManifest`, `WorkspaceManifestEntry`, `EncryptionLevel`, `VectorIndexConfig`, `resolveDefaultWorkspace`, `suggestIndexConfig` | Complete, typed                               |
| `src/main/services/storage/blockCipher.ts`                   | `encryptBlock`/`decryptBlock` (pure, tested) + `EncryptedBlockFile` (positional fs)                                                | Crypto complete and tested, mmap path pending |
| `src/main/services/auth/workspaceKeys.ts`                    | Master DEK → WDEK wrap/unwrap (hierarchical envelope)                                                                              | Complete and tested                           |
| `src/main/services/storage/VectorStore.ts`                   | Backend-independent interface (the seam)                                                                                           | Complete                                      |
| `src/main/services/storage/encryptedWorkspaceDir.ts`         | Decrypt on open / encrypt on close per workspace (block encryption at rest, incremental delta persistence)                         | Implemented                                   |
| `src/main/services/storage/LanceWorkspaceStore.ts`           | LanceDB implementation of the interface (connect/createTable/mergeInsert/search cosine/ivfPq+ivfFlat/delete)                       | Implemented                                   |
| `src/main/services/storage/WorkspaceStore.ts`                | Orchestrator: manifest, WDEK unwrap, open/close/create/delete, default workspace, index build                                      | Implemented                                   |
| `tests/unit/*` + `tests/integration/workspace-store.test.ts` | 17 passing tests (crypto round trip, AAD, tampering, WDEK, end-to-end encryption + search + wrong key + default + deletion)        | Complete                                      |

`@lancedb/lancedb@0.30` is installed as a dependency and runs
in Node tests. The storage stack has standalone integration coverage.
PGlite remains the **active** app path until integration below. `tsc -b`
passes.

<a id="phasenplan"></a>

## Implementation phases

<a id="phase-0--seams--krypto-erledigt"></a>

### Phase 0 — Interfaces and cryptography (complete)

Interfaces and verifiable cryptographic primitives.

<a id="phase-1--engine-integration-erledigt"></a>

### Phase 1 — Engine integration (complete)

1. ✅ `@lancedb/lancedb` dependency runs in Node tests. Native rebuild for
   Electron's ABI in the `pnpm install` pipeline and license inclusion in
   `THIRD_PARTY_NOTICES.md` remain packaging tasks.
2. ✅ Verified ObjectStore hook **unavailable** in Node SDK (Rust only).
   Chose **decrypt on open** (`EncryptedWorkspaceDir`) over in-engine encryption.
3. ✅ Real `LanceWorkspaceStore` implementation (`open/upsert/remove/search/count/buildIndex/close`).
4. ✅ `WorkspaceStore` orchestrator and end-to-end integration test.

<a id="phase-2--per-workspace-lifecycle-erledigt"></a>

### Phase 2 — Per-workspace lifecycle (complete)

1. ✅ `WorkspaceStore` orchestrator (`open/close/create/delete/ensure`, default).
2. ✅ `AuthService`: v5 vault body carries the `VaultManifest`. `getWorkspaceStore()`
   binds master DEK and manifest. Lock closes the active workspace and wipes its WDEK.
3. ✅ `WorkspaceService.create/delete` creates/removes the manifest entry (WDEK) and Lance directory.
4. ✅ `setDefault`/`getDefault` + IPC (`workspaces:get/setDefault`) + preload +
   sidebar star button and automatic loading of the default workspace at unlock (AppShell).

<a id="phase-3--retrieval-umzug-erledigt-dual-write"></a>

### Phase 3 — Retrieval migration (complete, dual writes)

1. ✅ `RetrievalService` receives an injected `VectorSearchFn`. Dense search reads
   from per-workspace LanceDB (`WorkspaceVectorService`) and hydrates hits via
   `Database.hydrateChunkHits` from PGlite (text/title/page). BM25 and RRF
   remain unchanged. Without injection (isolated tests), pgvector remains available.
2. ✅ Ingestion (`DocumentService`) and `EmbeddingBackfillService` write embeddings
   to **both** PGlite (unchanged bookkeeping/identity) **and** LanceDB (search index).
3. ✅ First open migrates existing workspace pgvector embeddings to
   LanceDB (`WorkspaceVectorService.migrateIfNeeded` ← `Database.listChunkVectors`).

<a id="phase-4--vault-migration-v4v5-erledigt"></a>

### Phase 4 — Vault migration v4→v5 (complete)

✅ Read v4 vaults transparently (empty manifest) and write v5 on next persist
(framed body, magic `LOKLM05\0`). Transaction tests include
recovery reset. No data loss. Workspace vectors migrate lazily (phase 3.3).

<a id="phase-5--pgvector-spalte-entkoppelt-erledigt-kein-dual-write-mehr"></a>

### Phase 5 — Decouple pgvector column (complete, dual writes removed)

The app stores vectors **only in LanceDB**. The `chunks.embedding` column
stays NULL. Missing embedding tracking is now independent of the column:

1. ✅ Migration 0011: `chunks.embedded boolean` column, backfill from the
   legacy column and partial index `idx_chunks_unembedded`.
2. ✅ `countChunksMissingEmbedding` / `listChunksMissingEmbedding` /
   `distinctEmbedderIdentities` use `embedded` as their key.
3. ✅ `markChunksEmbedded` (marker without vector) for sink-only operation.
   `set/setBatch` also set the marker.
4. ✅ Model swap purges (`purgeEmbeddings*`) reset markers and return IDs.
   `EmbeddingBackfillService` removes them from LanceDB (`vectorPurge`).
5. ✅ `DocumentService`/`Backfill` write vectors **only** to LanceDB and
   `markChunksEmbedded` (no pgvector writes). Reindex/deletion remove
   vectors from LanceDB (`purgeDocumentVectors`, `documents:delete` IPC).
6. ✅ `migrateIfNeeded` copies legacy vectors into LanceDB **and** clears
   the pgvector column (`clearLegacyVectors`) to reclaim memory for existing users.

Verified in `tests/tx/vault/workspace-vector-lifecycle.test.ts` (sink-only,
model swap purge including Lance removal, legacy migration and column reclamation)
and the unchanged model swap integration test (`embedder-identity`).

<a id="tatsächlich-verbleibend-packaging-nicht-code-logik"></a>

### Remaining work (packaging, implementation complete)

- Rebuild `@lancedb/lancedb` for Electron's ABI in the `pnpm install`/
  `electron-builder` pipeline, plus `extraResources` and a `THIRD_PARTY_NOTICES` entry.
- Exercise the new sidebar controls in the live app (only unit and type checks here).
- Eventually remove the `chunks.embedding` column/HNSW index (used only by
  legacy/test paths). Harmless while NULL in the app.

<a id="bedrohungsmodell-delta-vs-adr-0002"></a>

## Threat model changes since ADR-0002

- **Unchanged:** DEK never on disk in plaintext, master secret required, mlock'd
  keys, GCM tag detects incorrect secrets.
- **New:** Per-workspace WDEK wrapped under the master DEK. Compromising a WDEK
  exposes only _one_ workspace.
- **New:** Block AAD (`fileId ‖ blockIndex`) prevents block reordering/relocation.
- **Accepted:** File/directory _structure_ (block counts, workspace size)
  is inferable from plaintext file sizes. This leaks size metadata without
  exposing contents. Acceptable for a local single-user tool.

<a id="crash-sicherheit--durability-power-loss"></a>

## Crash safety and durability (power loss)

The **vault** (`loklm.vault`) is authoritative for chunk text, `embedded`
markers and manifest. LanceDB vectors are **derived** (can be
regenerated from text). Guarantee: _later crashes cannot tear
persisted data, and lost or corrupted vectors regenerate from
text without permanent data loss._

- **Vault:** Unchanged tmp → fsync → atomic rename + `.bak` (ADR-0002).
- **Per-workspace enc/:** Each file follows tmp → fsync → atomic rename, then
  `fsync` on affected directories. A crash leaves either the
  old or new version of each file intact. Lance fragments are immutable.
  Committing the manifest/version last keeps the dataset crash-consistent.
- **Lock persistence order:** Write enc/ (vectors) first, then vault (markers).
  The vault never gets _ahead_ of vectors. A crash between writes may leave
  the vault behind. Backfill re-embeds the difference.
- **Corruption recovery:** If an enc/ file fails to open despite a valid
  WDEK (bit rot, antivirus truncation), quarantine the enc/ tree under
  `enc.corrupt-<ts>`, start the workspace empty and let
  `resetEmbeddedMarkers` schedule re-embedding from text.
- **Remaining exposure (preexisting):** PGlite runs in memory. Sudden
  power loss discards unpersisted session work (imports since the last
  lock/quit/idle lock). This follows ADR-0002's existing single-file
  snapshot model. Tests:
  `tests/integration/workspace-crash-safety.test.ts`,
  `tests/tx/vault/workspace-vector-lifecycle.test.ts` (corruption recovery
  without content loss), `tests/tx/vault/crash-resilience.test.ts` (vault).

<a id="noch-offen-für-echte-100500-mio-text-seite"></a>

### Remaining work for 100–500 million vectors (text storage)

Vectors now reside on disk per workspace. **Chunk text** remains
in the global in-memory PGlite vault, re-encrypted as one blob
on every persist. Meeting the 100–500 million target also requires
splitting the relational layer by workspace (per-workspace `meta.db`,
encrypted via `EncryptedWorkspaceDir`). This is the next major step
and cannot be fully verified in this Node environment.

<a id="performance-erwartung-aus-adr-0005-recherche"></a>

## Expected performance (ADR-0005 research)

- LanceDB IVF-PQ: ~1–5 ms at billion scale, high recall with rescoring.
- Block encryption overhead: a few 64 KiB blocks per query × AES-NI (GB/s) → sub-ms.
- Quantization (PQ ~1 B/8 dimensions or RaBitQ 1-bit) keeps the resident codebook
  small. Full vectors remain on disk for rescoring.

<a id="teststrategie"></a>

## Test strategy

- **Unit (existing):** Block encryption round trip, AAD binding, tamper detection,
  WDEK wrap/unwrap.
- **Phase 1:** Compare `PGliteVectorStore` ↔ `LanceWorkspaceStore` on the same
  embedding set (Recall@k).
- **Phases 2/4 (tests/tx):** Vault round trip with manifest, v4→v5 migration
  (data preservation, recovery passphrase opens migrated vault).
- **Bench (tests/bench):** Query latency and recall for 1M / 10M synthetic
  vectors per workspace, unlock/switch time.

<a id="offene-punkte"></a>

## Open items

See ADR-0005 §Follow-up work (mmap fast path, ObjectStore hook verification,
meta.db engine selection, WDEK rotation for export/sharing).
