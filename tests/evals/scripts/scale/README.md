<a id="scale-evals"></a>

# Scale evaluations

This second branch of evaluation looks for the system's limits. How many documents cause retrieval quality to decline? When does query latency become unacceptable? At what corpus size does the embedding matrix exceed available memory?

<a id="wie-es-funktioniert"></a>

## How it works

The Q→A dataset from [`../../synth/generate-dataset.ts`](../../synth/generate-dataset.ts) stays unchanged. Its target chunks from the sample documents provide the ground truth.

Surround these chunks with a _library_ of synthetic distractor documents. Libraries come in four sizes.

| Size   | Target chunks | Purpose                                      |
| ------ | ------------- | -------------------------------------------- |
| tiny   | ≈50           | Smoke tests and iteration during development |
| small  | ≈500          | First realistic stress test                  |
| medium | ≈5,000        | Typical power-user corpora                   |
| large  | ≈50,000       | Stress test to find the breaking point       |

Build each library _once_ and commit or cache it for reproducible comparisons. Regenerate only when the document generator or the design of the sample documents changes.

<a id="ordner"></a>

## Directory layout

```
tests/evals/scripts/scale/
  README.md
  DocumentGenerator.ts        Provider interface for distractor documents
  OllamaDocGenerator.ts       Ollama implementation (default)
  AnthropicDocGenerator.ts    Claude implementation for higher-quality distractors
  build-library.ts            CLI mapping target size to libraries/<stufe>.json
  run-scale.ts                CLI for in-memory scaling reports across libraries
  run-storage-scale.ts        CLI for file-based stress tests (LanceDB + encryption at rest)
  report/                     Report snapshots (storage-<stamp>.{md,json})
```

Libraries go in [`../../data/libraries/`](../../data/libraries/) as `<stufe>.json` (one file per size). Tiny is small enough to commit. The convention is to ignore small and larger libraries in Git.

<a id="was-gemessen-wird"></a>

## Measurements

Collect the following for each library size and pipeline configuration.

- **Quality** — recall@1, recall@5, recall@10, MRR and nDCG@10 should generally decline as larger libraries introduce more plausible distractors.
- **Latency** — p50, p95 and maximum milliseconds per query, including embedding, brute-force cosine search and reranking.
- **Memory** — Heap RSS in MiB after building the embedding index shows when the in-memory approach reaches its limits.
- **Build time** — Milliseconds to embed the entire corpus once.

The Markdown report has one row per library/configuration pair, sorted by library size to show degradation and breaking points.

## Scripts

| Command                                      | Purpose                                                    |
| -------------------------------------------- | ---------------------------------------------------------- |
| `pnpm evals:build-library -- --size tiny`    | Build tiny (about 50 chunks).                              |
| `pnpm evals:build-library -- --size small`   | Build small (about 500 chunks). Takes minutes with Ollama. |
| `pnpm evals:build-library -- --size medium`  | Build medium (about 5000 chunks). Takes about 30–60 min.   |
| `pnpm evals:scale`                           | Run all available libraries and write a scaling report.    |
| `pnpm evals:scale -- --libraries tiny,small` | Run selected sizes only.                                   |

<a id="was-die-limits-typischerweise-aufzeigen"></a>

## Typical limits

As the library grows, problems usually appear in this order.

1. **Recall@1 drops** as more chunks compete for each question.
2. **Latency grows linearly** with brute-force cosine search, noticeably from about 10k chunks.
3. **Memory use** remains manageable up to about 100k chunks for 384-dimensional float32 vectors (about 150 MiB). Larger vectors lower this limit.
4. **Reranking dominates latency** when retrieving the top 100 candidates before reranking. The p95 can reach tens of seconds.

Brute force suffices until this point. Beyond it, use an ANN index (HNSW, IVF) or a vector database.

<a id="storage-scale--der-echte-file-based-stack-lancedb--at-rest-crypto"></a>

## Storage scaling with file-based LanceDB and encryption at rest

`run-scale.ts` measures **retrieval quality** in memory (brute-force cosine + JS-BM25) without writing to the actual storage layer. Its companion `run-storage-scale.ts` tests workspace limits on disk. It runs the **real** `LanceWorkspaceStore` via `@lancedb/lancedb` with production block encryption at rest (`EncryptedWorkspaceDir` / `blockCipher`, decrypt on open, encrypt on close, ADR-0005).

The test deliberately separates storage from embedding. Synthetic 1024-dimensional unit vectors fill the store quickly because dimensions and row count determine storage limits regardless of content. A separate probe embeds a real Wikipedia sample with bge-m3 to measure chunks/s. The 100 GB projection combines both measurements.

<a id="befehl"></a>

### Command

The recorded command uses the former directory layout. The script now lives at `tests/evals/scripts/scale/run-storage-scale.ts`.

```
tsx tests/evals/scale/run-storage-scale.ts \
  --dims 1024 \
  --steps 10000,50000,100000,250000,500000,1000000,2000000,3500000,5000000 \
  --embed-placement gpu --time-budget-min 35 --target-gb 100
```

Embedding defaults to `cpu` to match production (the `feedback` principle that evaluations mirror production defaults). The size stress test deliberately uses `gpu` because it examines **workspace size alone**, excluding user-facing embedding latency.

<a id="was-gemessen-wird-pro-checkpoint"></a>

### Measurements at each checkpoint

- **Ingest** — Throughput (vec/s) and production ingest latency (LanceDB `mergeInsert`, batches of 32 rows as in `EMBED_BATCH`).
- **Index** — IVF-PQ build time across the switch from flat search to ANN at 50k.
- **Query** — p50/p95 latency (production settings of topK 10 and perDocK 6).
- **Disk** — Bytes/vector (work/), encryption on persist and enc/ size.
- **RSS** plus a final cold-open round trip to decrypt the _whole_ encrypted store on open (the wait when switching workspaces).

<a id="ergebnis-lauf-2026-06-23--i9-9900k--32-gb--rtx-5090--bis-5-mio-vektoren"></a>

### Results (2026-06-23, i9-9900K / 32 GB / RTX 5090, up to 5 million vectors)

This excerpt comes from the [full table in `report/storage-2026-06-23T12-53-46.md`](report/storage-2026-06-23T12-53-46.md).

| Vectors   | Disk    | B/vec | q p95 | Ingest (prod 32) | IVF-PQ build | RSS     |
| --------: | ------: | ----: | ----: | ---------------: | -----------: | ------: |
| 50k       | 214 MB  | 4288  | 8 ms  | 14 ms            | 66 s         | 662 MiB |
| 1 million | 4.38 GB | 4378  | 26 ms | 50 ms            | 157 s        | 1.0 GiB |
| 5 million | 22.2 GB | 4448  | 43 ms | 176 ms           | 264 s        | 1.6 GiB |

**Query latency and RAM stayed within limits throughout the run.** IVF-PQ activates at 50k and keeps query p95 around 43 ms at 5 million vectors (sublinear growth). RSS stays around 1.6 GiB because LanceDB uses memory-mapped disk storage (0 VRAM, CPU vector search). The limits all involve **disk and encryption time**, in order of appearance.

1. **Disk footprint** — About 4.4 GB per million vectors, **doubling while the workspace is open** (enc/ at rest plus plaintext work/).
2. **Decryption on open** — Each unlock or switch decrypts the entire store to plaintext at about 163 MB/s, taking 2.3 min for 22 GB.
3. **Slower ingest** — The production path (`mergeInsert`) scans the whole table, so batch latency grew linearly from 14 to 176 ms (10k to 5 million vectors).

<a id="100-gb-hochrechnung-chunk-größen-abhängig"></a>

### Projection for 100 GB by chunk size

With production chunking (about 2000 characters), 100 GB of text corresponds to **50 million vectors**, about **222 GB at rest**, **444 GB open**, **23 min of decryption per unlock** and **9.5 days** for one sequential GPU embedding pass. RAM stays around 2–4 GB, independent of corpus size. The probe corpus had tiny 508-byte chunks, so the raw projection in the report overestimates vector count by about 4×. Bytes/vector and the encryption and query curves remain valid.

### Caveats

- RSS covers **only the storage layer**. Models (LLM/embedder/reranker) account for the major **size-independent** memory cost.
- The evaluation bridge embeds **sequentially**, one chunk at a time without GPU batching. Treat the time as an upper bound because production worker batching may be faster.
- Measurements extend to 5 million vectors / 22 GB. Larger sizes are unverified projections based on the sublinear index and mmap design.
- **SQLite/FTS5 (meta.db) remains untested.** `better-sqlite3-multiple-ciphers` targets Electron's ABI (NODE_MODULE_VERSION 146), which differs from Node's (137). It cannot load in the headless tsx harness and requires an Electron run.

<a id="zuständigkeit"></a>

## Responsibility

Run a scale evaluation before releasing a new embedder or reranker added to [`../../pipeline/configs.ts`](../../pipeline/configs.ts). Tiny and small suffice for PR checks. Run medium and large once before each release.
