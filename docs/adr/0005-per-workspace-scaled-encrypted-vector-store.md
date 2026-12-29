<a id="adr-0005--per-workspace-skalierter-verschlüsselter-vektor-store-lancedb--block-crypto"></a>

# ADR-0005 — Encrypted vector storage scaled per workspace (LanceDB + block encryption)

**Status:** accepted (2026-06-16 revision: Node SDK lacks ObjectStore hook → decrypt on open, see §3)
**Date:** 2026-06-16
**Owner:** Denys
**Related work:** [ADR-0002](0002-envelope-encryption-aes-gcm.md) (envelope encryption), [ADR-0003](0003-query-routing-und-summary-index.md) (retrieval), [PH] §3.1.1 (encryption), §3.2 (retrieval/scaling)
**Scaffold:** [src/main/services/storage/](../../src/main/services/storage/), [src/main/services/auth/workspaceKeys.ts](../../src/main/services/auth/workspaceKeys.ts), [src/shared/workspaceStorage.ts](../../src/shared/workspaceStorage.ts)

## Libraries

| Package                | Role in this decision                                                                                                                                                          |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `@lancedb/lancedb`     | **New.** Embedded vector DB (in-process, no sidecar). Rust core, native Node bindings. On-disk IVF-PQ / RaBitQ, ~1–5 ms at billion scale. One dataset directory per workspace. |
| `node:crypto`          | Block encryption (`aes-256-gcm`) for workspace files at rest (decrypt on open, §3) and WDEK wrapping. Reuses ADR-0002 primitives without expanding cryptographic scope.        |
| `@electric-sql/pglite` | **Existing, reduced role.** Initially remains the relational/FTS store per workspace (documents, chunk text, conversations, BM25). Removes vectors from the WASM heap.         |
| `argon2`               | Unchanged, now derives only the master KEK (ADR-0001). The master DEK wraps WDEKs, insulating them from Argon2.                                                                |

**Excluded** (see “Rejected alternatives”): Qdrant (sidecar), usearch, sqlite-vec, pgvectorscale, gocryptfs/Cryptomator-FUSE, whole-file index encryption.

---

## Context

<a id="das-skalierungsziel-bricht-das-aktuelle-modell"></a>

### The current model cannot meet the scaling target

Target: 100–500 million vectors. Today the **entire DB resides in memory**. PGlite runs Postgres in WASM. Unlock decrypts the entire vault body into the WASM heap via `loadDataDir` ([AuthService.login](../../src/main/services/auth/AuthService.ts)). No tuning can bridge this gap:

| Vectors     | float32 (raw) | int8 (scalar) | 1-bit (binary/RaBitQ) |
| ----------- | ------------- | ------------- | --------------------- |
| 100 million | ~410 GB       | ~102 GB       | ~13 GB                |
| 500 million | ~2 TB         | ~512 GB       | ~64 GB                |

(BGE-M3, 1024 dimensions: 4096 B/vector raw.) WASM has a hard memory limit. PGlite cannot run a disk-resident, memory-mapped ANN index. Even the _binary_ column exceeds process capacity. HNSW graph overhead (~128 B/vector at M=16) adds ~64 GB for edges alone at 500 million vectors.

<a id="was-der-nutzer-will-und-warum-es-zusammenfällt"></a>

### How user requirements fit together

1. **Load individual workspaces.** Resident memory should track the _largest single_ workspace independently of total vault size.
2. **Multiple encrypted files.** Rewriting the entire single-file vault (ADR-0002) on every lock is untenable at this scale. This resolves ADR-0002's “snapshot splitting > 1 GB” question.
3. **Encryption level per workspace.**
4. Automatically load the **default workspace**.
5. **Maximize performance.**

All five requirements lead to **one** architecture: _a disk-resident, block-encrypted index and metadata set per workspace, opening only the active one._

<a id="die-eigentliche-spannung-verschlüsselung-vs-disk-ann-performance"></a>

### Encryption versus disk ANN performance

Disk ANN is fast _because_ queries touch only a few pages of a mapped index. Whole-file encryption forces full decryption again. **Block/page encryption** preserves performance by decrypting only blocks a query reads, as SQLCipher does with per-page AES for SQLite.

---

## Decision

<a id="1-storage-topologie-ein-verzeichnis-pro-workspace"></a>

### 1. Storage topology: one directory per workspace

```
userData/
  loklm.vault                 ← small: auth header + encrypted VaultManifest (defaultWorkspaceId, wrapped WDEKs)
  workspaces/
    ws-1/
      vectors.lance/          ← LanceDB dataset (block-encrypted)
      meta.db                 ← relations + chunk text + BM25 (per workspace)
    ws-2/
      …
```

Only the **active** workspace is open (`WorkspaceStore.open(id)`). Switching closes the previous one. Resident footprint ∝ largest workspace.

<a id="2-vektor-engine-lancedb-embedded-quantisiert-platten-resident"></a>

### 2. Vector engine: LanceDB (embedded), quantized, disk-resident

- The only _truly_ embedded vector DB in the Node ecosystem (in-process, no sidecar to manage), fitting Electron. AnythingLLM uses it this way as a zero-configuration backend.
- IVF-PQ / RaBitQ keeps coarse quantizers (IVF centroids) and PQ codes resident with full vectors on disk for rescoring. This DiskANN pattern enables billions of vectors on one node.
- One columnar dataset directory per workspace maps directly to storage topology and per-workspace loading.
- Index parameters by workspace size ([`suggestIndexConfig`](../../src/shared/workspaceStorage.ts)): below 50k vectors, flat search (brute force beats index maintenance). Above that, IVF with `numPartitions ≈ √rows` and PQ ~1 byte / 8 dimensions.

<a id="3-verschlüsselung-block-verschlüsselt-at-rest-decrypt-on-open-pro-workspace"></a>

### 3. Encryption: block encryption at rest, decrypt on open per workspace

> **Revision 2026-06-16.** Checking the actual API led us to
> **reject** having LanceDB write through an **encrypted ObjectStore**.
> `ObjectStoreRegistry` / `WrappingObjectStore`
> exist only in the **Rust core**. Neither Node nor Python exposes them
> (Python's `Session` binding accepts only cache sizes). LanceDB
> OSS lacks local file encryption at rest (only cloud KMS on S3).
> In-process block encryption hooks require forking native bindings,
> too large and fragile a change. Q3 choice: **decrypt on open per workspace.**

The block encryption primitives from [`blockCipher.ts`](../../src/main/services/storage/blockCipher.ts)
remain unchanged. They now encrypt files **at rest**,
outside engine runtime:

- **At rest:** Each workspace file (Lance fragments, manifests, `meta.db`) resides
  as AES-256-GCM blocks in the workspace's `enc/` directory.
  Block layout `nonce(12) ‖ tag(16) ‖ ciphertext`, 64 KiB plaintext/block, fresh
  random nonce per write, **AAD = relPath ‖ blockIndex** (binds blocks to
  file and position, so reordering or relocation fails tag verification).
  The GCM tag alone detects incorrect keys (ADR-0002).
- **Open:** Decrypt _only this workspace's_ `enc/` tree into a
  0600 working directory. LanceDB runs normally there. Decrypting
  **one** workspace (typically a few GB) avoids processing the entire
  100–500 GB corpus. The former single-vault cost is now bounded
  by active workspace size.
- **Close/lock:** Encrypt changed/new working files back into `enc/`
  incrementally. Lance writes immutable new fragments, naturally
  supporting delta persistence. Delete removed files, then
  wipe the working directory.

**Accepted trade-off (Q3):** While a workspace is _open_, its files
remain in plaintext in the 0600 working directory. At rest (locked),
everything is encrypted. This decrypts more than the blocks accessed,
but works in-process without FUSE/WinFsp drivers or a LanceDB fork.
Transparent block encryption (FUSE/WinFsp or a Rust fork)
remains a documented upgrade path.

**Q2 decision: full block-level encryption for every workspace.** `EncryptionLevel`
remains in the manifest for forward compatibility, currently only `'full'`.

<a id="4-schlüssel-hierarchisches-envelope-master-dek--wdek-pro-workspace"></a>

### 4. Keys: hierarchical envelope, master DEK → WDEK per workspace

Extends ADR-0002 with a second level ([`workspaceKeys.ts`](../../src/main/services/auth/workspaceKeys.ts)):

```
master DEK (32 B, installation lifetime, wrapped under password and recovery KEKs)
   │ wraps (AES-256-GCM)
   ▼
WDEK[workspace_i] (32 B)  ──► key for EncryptedBlockFile for vectors.lance + meta.db
```

- **Independent loading:** Opening a workspace unwraps only its WDEK.
- **Per-workspace lifecycle:** Delete by forgetting the WDEK and dropping the directory. Nothing else needs re-encryption.
- **Recovery included:** The 18-word passphrase recovers the master DEK and thus every WDEK it wraps. No new recovery channel.

Standard hierarchy as in 1Password (“Account Unlock Key” → vault keys) and AWS KMS (CMK → per-object data keys).

<a id="5-vault-manifest--default-workspace"></a>

### 5. Vault manifest and default workspace

The `loklm.vault` shrinks to a **manifest** ([`VaultManifest`](../../src/shared/workspaceStorage.ts)) containing `defaultWorkspaceId` and per-workspace `{ id, name, dir, encryptionLevel, wrappedKey, vectorCount, indexConfig }`. Small enough to load fully at unlock, it inherits confidentiality from the encrypted vault body. [`resolveDefaultWorkspace`](../../src/shared/workspaceStorage.ts) chooses the configured default at unlock, then the most recent workspace, then the picker.

---

## Prior Art

| System                         | Pattern adopted                                                                                                          |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------ |
| **LanceDB / AnythingLLM**      | Embedded disk ANN, one dataset directory per scope, IVF-PQ/RaBitQ.                                                       |
| **SQLCipher / Signal Desktop** | Per-page AES keeps random access affordable with encryption at rest.                                                     |
| **1Password / AWS KMS**        | Hierarchical keys. A root key wraps per-scope data keys (our master DEK → WDEK).                                         |
| **Qdrant**                     | Quantization levels (binary + rescoring) trade recall against RAM. We adopt the technique in LanceDB without the server. |

---

<a id="verworfene-alternativen"></a>

## Rejected alternatives

- **Qdrant sidecar.** Strong scaling and quantization with existing sidecar infrastructure (`sidecars/`). But a second process needs lifecycle, ports and crash recovery and lacks native at-rest encryption. Building the block layer in-process is preferable. Revisit if LanceDB bindings fall short.
- **usearch.** Lightweight, mmap and quantization, but index only. Separate metadata/text management increases custom work for fewer DB features.
- **sqlite-vec / sqlite-vss.** Easy encryption via SQLCipher but brute force/limited ANN cannot sustain 100–500 million vectors. The best encryption option scales worst, driving engine choice.
- **pgvectorscale (StreamingDiskANN on pgvector).** Excellent but requires full Postgres beyond PGlite WASM. A Postgres sidecar conflicts with the offline single-file desktop model.
- **Whole-file Lance dataset encryption.** Forces complete decryption and defeats disk ANN, motivating block encryption.
- **Decrypt on unlock into a plaintext working directory.** At 100–500 GB, minutes per unlock plus plaintext on disk, exactly what the user rejects.
- **gocryptfs / Cryptomator-FUSE.** Cross-platform drivers in a Windows-first Electron app are impractical.

---

## Consequences

**Benefits**

- Scales to 100–500 million vectors with disk capacity as the limiting resource.
- Per-workspace locking enables fast switching, active-workspace footprint and no monolithic rewrite on lock (resolves ADR-0002 snapshot splitting).
- Creating, deleting and backing up individual workspaces becomes cheap and granular.
- Block encryption preserves at-rest protection and disk ANN.

**Costs**

- **Major architectural change.** New engine dependency (native Rust build per platform), new I/O layer and retrieval migration from `searchChunksByVector` to `VectorStore`.
- **Migration required** from v4 single vaults to manifest and per-workspace stores (see spec).
- **Block encryption costs** AES-NI cycles per accessed block compared with zero-copy mmap. Small but nonzero because queries touch few blocks and AES-NI delivers GB/s.
- **Two stores per workspace** (Lance + meta.db) require extra consistency checks. Document deletion must reach both.

---

<a id="empirische-validierung-2026-06-23"></a>

## Empirical validation (2026-06-23)

Stress-tested the **actual** stack (`LanceWorkspaceStore` + `EncryptedWorkspaceDir`, synthetic 1024-dimensional vectors, separate bge-m3 throughput probe on real Wikipedia text) to **5 million vectors** on i9-9900K / 32 GB / RTX 5090. Harness and full report: [tests/evals/scale/run-storage-scale.ts](../../tests/evals/scale/run-storage-scale.ts), [report/storage-2026-06-23T12-53-46.md](../../tests/evals/scale/report/storage-2026-06-23T12-53-46.md).

**Confirms disk-bound scaling (Consequences):** Query p95 stays ~43 ms through 5 million (sublinear IVF-PQ kicks in at 50k, already beating flat scan there: 34 → 8 ms), RSS ~1.6 GiB (disk-resident/mmap), zero VRAM (CPU search). Measured ~4.4 KB/vector → 22 GB at 5 million.

**Quantifies §3 trade-off:** Decryption on open reached **~163 MB/s** → 22 GB takes **2.3 min**, and plaintext `work/` doubles disk footprint while open. The rejected alternative's _minutes per unlock_ return once **one workspace** exceeds §3's “typically a few GB” assumption. The practical threshold is a few tens of GB (≈ 1–2 million chunks). Extrapolating production chunking (~2000 characters), 100 GB text ≈ 50 million vectors ≈ **~222 GB** at rest / **~444 GB** open / **~23 min decryption per unlock** / ~9.5 days of one-time sequential embedding.

**Ingest:** Production (`mergeInsert`, batch of 32 = `EMBED_BATCH`) scans the whole table. Batch latency grows linearly from 14 → 176 ms (10k → 5 million). IVF-PQ rebuilds plateau at ~3–4 min. **SQLite/FTS5 (meta.db) still untested** because `better-sqlite3-multiple-ciphers` targets Electron's ABI and cannot load in the headless Node harness. Requires running inside Electron.

<a id="folgearbeiten--open-questions"></a>

## Follow-up work / open questions

- **mmap fast path:** `EncryptedBlockFile` currently uses positional `fs` (correct and tested). Next is decryption on page fault via LanceDB ObjectStore. **High priority after validation:** For large individual workspaces, decryption on open (~163 MB/s, minutes from roughly ten GB) sets the practical limit ahead of RAM or query latency. Assume a few GB per workspace until then.
- **LanceDB ObjectStore hook:** Verify Node bindings allow custom stores with our read/write hooks. Otherwise use a block-encrypted dataset directory at file granularity.
- **meta.db engine:** Benchmark SQLCipher against block-encrypted PGlite dumps per workspace.
- **WDEK rotation** for export/sharing (currently fixed like master DEK).
- **Backfill/embedding pipeline** must batch per workspace instead of globally (EmbeddingBackfillService).
