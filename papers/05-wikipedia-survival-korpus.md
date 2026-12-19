<a id="agent-generierte-verifizierte-rag-evaluierungsdaten-der-wikipedia-survival-korpus"></a>

# Agent-generated, verified RAG evaluation data — the Wikipedia survival corpus

**Abstract.** We describe how to construct a grounded, verified RAG evaluation dataset from Wikipedia plain-text extracts. Applying `fixed-512-64` to 50 English Wikipedia articles across 5 survival/reference topics yields **2939 chunks**. Generator agents and independent adversarial verifiers produce **1255 focused factual questions** from 1322 candidates (~5% rejected). The dataset follows the committed `xquad-de` and `focused-260q` schemas and works directly with the existing evaluation framework. Real GPU retrieval runs (dense bge-m3 + bge-reranker-v2-m3) achieve recall@1 = 0.552 (dense) and 0.844 (dense + reranking) across all 2939 chunks. Against a random baseline of ≈ 0.0003, these results indicate precise targets that distinguish retrieval methods. The contribution is the construction method. Recall figures validate the corpus’s discriminatory power without benchmarking models.

<a id="1-einleitung--motivation"></a>

## 1 Introduction and motivation

LokLM evaluations measure probabilistic retrieval quality beyond pass/fail correctness. How well does a combination of embedding, reranking and chunking locate the right passage for a question (`tests/evals/README.md` lines 3–6)? Grounded datasets must supply a ground-truth `chunkId` for each question to compute recall@k, MRR and nDCG@k.

Existing committed datasets follow two conventions, `xquad-de` (300 questions / 240 chunks, CC BY-SA 4.0, XQuAD-DE subset) and `focused-260q` (260 questions / 52 chunks recovered from an agent batch, all `intent=focused` with `requiredChunkIds=[chunkId]`). Neither 52 nor 240 chunks provide realistic competition between the gold target and many distractors.

The Wikipedia survival corpus (`papers/_evidence/wikipedia-survival.md` lines 10–12) represents the target audience’s #1 Tier 1 dataset (Kiwix Wikipedia ZIM) as a small plain-text slice of a 110 GB ZIM. It shares the committed `xquad-de` license (CC BY-SA 4.0) and provides the first haystack large enough at 2939 chunks to reveal differences in retrieval. We contribute a construction method (extraction → chunking → multi-agent generation and adversarial verification). Section 4 validates the corpus’s discriminatory power.

<a id="2-aufbau--methodik"></a>

## 2 Setup and methods

<a id="21-hardware-dev-mess-box"></a>

### 2.1 Hardware (development and measurement machine)

All runs used one machine. `tests/evals/runDir.ts` `hardwareInfo()` automatically records CPU/RAM/OS/architecture in `env.json`.

- **Intel(R) Core(TM) i9-9900K CPU @ 3.60 GHz × 16, 31.9 GB RAM** (`report/runs/2026-05-20T19-46-39_45bf322_dirty/env.json`, `cpuCount: 16`, `totalRamGB: 31.9`).
- **RTX 5090 (32 GB VRAM)** (`papers/_evidence/wikipedia-survival.md` line 4).
- OS `win32`, release `10.0.26200`, architecture `x64`, Node `v22.15.1` (`env.json` lines 9–14).

Standard placement mirrors production defaults with CPU embedding and GPU reranking/generation. The Wikipedia retrieval runs in section 4 explicitly use **GPU placement** for correctness and quality checks. Production CPU timing requires separate measurement (`wikipedia-survival.md` lines 90–92). See section 6.

### 2.2 Harness

Datasets are **generated once and committed**. Regenerate only when sample documents or generator prompts change (`README.md` lines 16–17 and 285–286). Each sweep writes an immutable run directory with provenance (`runDir.ts` lines 10–22).

```
report/runs/<stamp>_<git-sha>[_dirty]/
  env.json            CPU / RAM / OS / git / node / masked environment flags
  dataset.json        path + dataset SHA-256 (first 16 hex digits)
  summary.md / .json  comparison of all configurations
  ranking.md          configurations sorted by composite
  configs/<name>/result.json , per-question.jsonl , resource-samples.jsonl
```

Directories are never overwritten. The Git SHA and `_dirty` flag prevent mistaking a dirty run for a clean baseline (`README.md` lines 141–142, `runDir.ts` lines 22 and 136–138). A SHA-256 hash in `dataset.json` supports comparison over time.

### 2.3 Chunker — `fixed-512-64`

`FixedSizeChunker` (`tests/evals/pipeline/Chunker.ts` lines 20–38) uses fixed-size overlapping windows, `step = size − overlap`, throws when `size <= overlap`, skips empty or whitespace-only slices and assigns IDs in the format `${docId}::${i}`. All production configurations use the canonical **`fixed-512-64`** (512-character windows, overlap 64) (`configs.ts` lines 73, 141, 193, 259, 308). The description of `size` translates as “approximate tokens per chunk (simplified here as a character window)” (`Chunker.ts` line 9). The window spans 512 **characters**. Wikipedia uses the same `fixed-512-64` chunker as `focused-260q` and `handcrafted-adaptive-topk` (`methodology.md` lines 143–144).

<a id="24-metrik-definitionen"></a>

### 2.4 Metric definitions

From `tests/evals/metrics.ts` (two relevance settings, lines 1–18).

| Metric           | Definition from `metrics.ts`                                                                                                   | Formula in code                                                                                     |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------- |
| **recall@k**     | Fraction of queries with the correct answer among the first k results (single relevant, lines 13–14)                           | `hits / results.length`, hit if `chunkIds.slice(0,k).includes(expected)` (lines 30–37)              |
| **recall_req@k** | Mean fraction of required chunks in the first k (multi-relevant, lines 15–16). Equals recall@k when `\|required\|=1` (line 72) | `Σ (\|required ∩ topK\| / \|required\|) / N` (lines 68–82)                                          |
| **MRR**          | Mean reciprocal rank, averaging 1/rank over queries (line 17)                                                                  | `Σ (1/rank) / N`, `rank = indexOf(expected)+1` (lines 39–47)                                        |
| **nDCG@k**       | Normalized discounted cumulative gain at k (line 18)                                                                           | `Σ (1/log2(rank+1)) / N`, ideal DCG for one relevant result is always `1/log2(2) = 1` (lines 49–58) |

Wikipedia has **one relevant result per question** (`requiredChunkIds=[chunkId]`), so recall_req@k equals recall@k. Section 4 reports single-relevant recall@k / MRR / nDCG@10 (`wikipedia-survival.md` line 57).

<a id="25-llm-as-judge-nur-für-end-to-end-läufe"></a>

### 2.5 LLM-as-Judge (end-to-end runs only)

The judge protocol (`tests/evals/judge/Judge.ts`) was **disabled**. These runs measure retrieval alone (recall/MRR/nDCG), leaving answer quality unassessed. For completeness, a stronger model (default **Nemotron 3 Nano 30B-A3B**, pinned XL profile, ~18 GB VRAM) scores question, gold chunk and answer for correctness, groundedness and helpfulness (each 0..1), `score = (c + g + h) / 3` (`Judge.ts` lines 199–206, `README.md` lines 189–201). The composite score follows `README.md` lines 199–201.

```
composite = 2 × judge.score + 1 × recall@5 − 0.5 × (TTFT_p50_ms / 1000)
```

Pinning the tested LLM to `'full'` = Qwen3-8B separates it from the judge to avoid self-bias (`configs.ts` lines 77–82 and 183–191).

<a id="3-datensatz"></a>

## 3 Dataset

<a id="31-korpus-konstruktion"></a>

### 3.1 Corpus construction

See `wikipedia-survival.md` lines 6–20.

- **Extraction.** English Wikipedia via `prop=extracts&explaintext=1` (MediaWiki action API) provides clean plain text without OCR or PDF/HTML parsing. License CC BY-SA 4.0.
- **Selection.** 50 articles in 5 survival/reference topics, 10 each for `first-aid`, `water-food`, `disease-sanitation`, `wilderness-navigation` and `rebuild-tech`.
- **Cleaning.** Remove trailing sections (References / External links / See also / …) and normalize whitespace.
- **Chunking.** `fixed-512-64` → **2939 chunks** (haystack).
- **Scripts.** `tests/evals/synth/fetch-wikipedia-corpus.ts`, `prep-gen-batches.ts`, `assemble-wiki-dataset.ts`, `inspect-dataset.ts`. Provenance in `tests/evals/data/corpora/wikipedia-survival/manifest.json`.

<a id="32-fragen-generierung-multi-agent"></a>

### 3.2 Multi-agent question generation

See `wikipedia-survival.md` lines 22–36.

- **Pipeline.** For each batch (≈ 15 chunks), 1 generator agent (Opus) writes candidate questions with exact `answerSpan`. Then 1 **independent** adversarial verifier checks each question against its source chunk for grounding, self-containment, clarity and substance beyond title trivia, rejecting doubtful cases.
- **Yield.** 1322 candidates → **1255 retained** (~5% rejected). In total 112 verifier/generator agents covered all topics.
- **Retained per topic.** first-aid 192, water-food 258, disease-sanitation 267, wilderness-navigation 251, rebuild-tech 287 (sum = 1255).
- **Schema.** Matches `xquad-de` / `focused-260q` with `{chunkId, question, intent:'focused', requiredChunkIds:[chunkId], meta:{theme}}`. The judge scores directly against chunk text, so no gold answer string is required.
- **File.** `tests/evals/data/datasets/wikipedia-survival-1255q-2026-06-13T11-42-44.json` (generator `wikipedia-survival:agent-verified`, chunker `fixed-512-64`, `methodology.md` line 236).

<a id="33-korpus-statistik--integrität"></a>

### 3.3 Corpus statistics and integrity

See `wikipedia-survival.md` lines 38–43.

- 2939 chunks total with **869 referenced** by questions and **2070 distractors** retained in the haystack as in `xquad-de`.
- Assembly validation found 0 bad lines, **0 unknown IDs** and 0 duplicates.
- Integrity checks found 0 dangling required references and 0 missing chunkId values.

<a id="34-einordnung-in-die-datensatz-familie"></a>

### 3.4 Comparison with related datasets

| Dataset (file)                       | Questions |   Chunks | Generator                                                      | License / source                                                                                             |
| ------------------------------------ | --------: | -------: | -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `xquad-de-300q-…json`                |       300 |      240 | `xquad-de-subset` (chunker `xquad-passage`)                    | CC BY-SA 4.0, XQuAD-DE subset, subsample limit 300, seed 42, from 1190 available (`methodology.md` line 232) |
| `focused-260q-…json`                 |       260 |       52 | `salvage-focused:agent-batch:claude-opus-4-7` (`fixed-512-64`) | Recovered, all 260 `intent=focused`, `requiredChunkIds=[chunkId]` (`methodology.md` line 233)                |
| `agent-batch-claude-opus-4-7-…json`  |       260 |       52 | `agent-batch:claude-opus-4-7`                                  | Source batch for focused-260q, hash `43207410dc46debe` (`methodology.md` line 234)                           |
| `handcrafted-adaptive-topk-…json`    |        25 |      109 | `manual-handcrafted:adaptive-topk-eval` (`fixed-512-64`)       | Handwritten, intent and requiredChunkIds for broad/summary (`methodology.md` line 235)                       |
| **`wikipedia-survival-1255q-…json`** |  **1255** | **2939** | `wikipedia-survival:agent-verified` (`fixed-512-64`)           | **CC BY-SA 4.0**, English Wikipedia `prop=extracts`, fetched 2026-06-13 (`methodology.md` line 236)          |

With 1255 questions / 2939 chunks, Wikipedia is by far the largest (≈ 4.8× as many questions as `focused-260q`, ≈ 56× the haystack size at 2939 vs. 52 chunks). It follows the `focused-260q` convention (all `intent=focused`, `requiredChunkIds=[chunkId]`).

<a id="4-ergebnisse"></a>

## 4 Results

> Figures come directly from evidence files. We skipped `per-question.jsonl` because of its size.

<a id="41-diskriminierungs-validierung--fake-stub-baseline"></a>

### 4.1 Validating discrimination — fake-stub baseline

See `tests/evals/report/2026-06-13T11-43-42.md` (generator `wikipedia-survival:agent-verified`, dataset stamp `2026-06-13T11:42:44.742Z`, chunker `fixed-512-64`, n=1255, no library).

| Config        |    n | recall@1 | recall@5 | recall@10 |   MRR | nDCG@10 | query p50 ms | query p95 ms | build ms | mem MiB |
| ------------- | ---: | -------: | -------: | --------: | ----: | ------: | -----------: | -----------: | -------: | ------: |
| fake-256-noop | 1255 |    0.049 |    0.127 |     0.180 | 0.084 |   0.107 |          0.8 |          1.2 |       21 |     108 |
| fake-512-noop | 1255 |    0.049 |    0.127 |     0.180 | 0.084 |   0.107 |          0.8 |          1.1 |        7 |     110 |

Fake-stub embedders (`FakeEmbedder(64)` and `NoopReranker`, CI smoke test without loading an LLM) reach recall@1 = 0.049 on the same 2939 chunks. They confirm that the real `evalRunner` loads and scores the dataset successfully and provide a lower reference point for discrimination (see section 4.3).

<a id="42-wikipedia-survival-retrieval-real--gpu-placement"></a>

### 4.2 Wikipedia survival retrieval (real models, GPU placement)

See `papers/_evidence/wikipedia-survival.md` lines 59–69. The full GPU run covers all 1255 questions and 2939 chunks using bge-m3 (Q4_K_M) and bge-reranker-v2-m3 (Q4_K_M, pool=50 dense candidates), single-relevant (gold = 1 chunk).

| Metric    | dense (bge-m3, no reranking) | dense + rerank (bge-reranker-v2-m3) |
| --------- | ---------------------------: | ----------------------------------: |
| recall@1  |                        0.552 |                           **0.844** |
| recall@5  |                        0.714 |                           **0.894** |
| recall@10 |                        0.758 |                           **0.894** |
| MRR       |                        0.623 |                           **0.867** |
| nDCG@10   |                        0.656 |                           **0.874** |

Preliminary validation (250 stride-sampled questions, dense without reranking, `wikipedia-survival.md` lines 67–69) agrees with the full run at recall@1 0.544, recall@5 0.688, recall@10 0.744, MRR 0.615 and nDCG@10 0.646.

### 4.3 Timing (GPU)

See `wikipedia-survival.md` lines 85–88.

| Phase                                |                       Time |
| ------------------------------------ | -------------------------: |
| embedder warm                        |                      3.6 s |
| Corpus embedding (2939 chunks)       |                     48.7 s |
| query + rerank-loop (1255 questions) | 1052 s (~17.5 min, serial) |

`EmbedderBridge.embedBatch` embeds serially because node-llama-cpp lacks a batch API. CPU bge-m3 takes ≈ 1.5 s/chunk, exceeding 70 min for 2939 chunks with thermal throttling under sustained load (i9-9900K). This matters for CPU users with large libraries.

<a id="5-diskussion--befunde"></a>

## 5 Discussion and findings

1. **The corpus clearly distinguishes retrieval methods.** Random recall@1 ≈ 1/2939 ≈ 0.0003, fake-stub embedders reach 0.049 (4.1) and dense bge-m3 reaches 0.552 (4.2). The progression 0.0003 → 0.049 → 0.552 indicates precise, grounded questions that reward real embeddings (`wikipedia-survival.md` line 73).

2. **Reranking raises recall@1 from 0.552 → 0.844 (+0.292)** on the large realistic haystack (`wikipedia-survival.md` line 75). The gain far exceeds that on small well-ordered evaluation pools (`focused-260q`, 52 chunks), where reranking tends to hurt at k≥3 (`methodology.md` finding 3). The larger haystack reveals the benefit.

3. **Recall@5 = recall@10 = 0.894 marks the dense top-50 ceiling.** Reranking only reorders the dense top 50. Dense retrieval includes the gold chunk in 89.4% of cases and reranking promotes it to first for 84.4% of all questions (`wikipedia-survival.md` lines 76–78). A larger pool (> 50) should raise the ceiling (`wikipedia-survival.md` line 98).

4. **Most of the ~11% misses are genuinely difficult.** Overlapping 512-character chunks share answer text. The gold chunk competes with neighbors, exposing a single-relevant scoring artifact rather than a corpus defect (`wikipedia-survival.md` lines 79–81).

5. **Manual cross-topic sample.** All sampled questions were grounded, specific and self-contained (e.g. typhoid vaccine strain Ty21a, severe sepsis definition, net metering, triple bowline, CO₂ leavening) (`wikipedia-survival.md` lines 49–51). This qualitatively supports the verifier’s effectiveness at filtering out title trivia and questions requiring outside context.

<a id="6-limitationen--threats-to-validity"></a>

## 6 Limitations and threats to validity

- **GPU timing.** Section 4.2 uses GPU placement to check correctness and quality. Production defaults to CPU embedding. Representative CPU timings need a separate `evals:sweep --no-llm` run (`wikipedia-survival.md` lines 90–92). **TODO: run needed** for Wikipedia CPU timings.

- **Recall ceiling at pool=50.** The top 50 dense results cap recall@5/@10 at 0.894. A larger pool should raise the ceiling (`wikipedia-survival.md` lines 76 and 98). Reported reranking scores depend on pool size.

- **Single-relevant artifact.** Adjacent overlapping 512-character chunks share answer text, so scoring accounts for some of the ~11% misses (`wikipedia-survival.md` lines 79–81, `methodology.md` caveat lines 374–376). A multi-relevant variant (`requiredChunkIds` including neighbors) would help but remains unbuilt.

- **Only `intent=focused`.** All questions target focused facts. The schema and judge support broad/summary intents (see `handcrafted-adaptive-topk`), but none were generated here (`wikipedia-survival.md` line 97). The corpus cannot establish broad/summary retrieval performance. **TODO: run needed** for these questions.

- **Production RAG bypassed.** Evaluation isolates embedding and reranking on prepared chunks, skipping BM25+dense fusion, multi-query expansion, title boost, short-chunk penalty, recency, document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC (`methodology.md` caveat lines 354–357). Production recall could be higher (fusion, neighbor expansion) or lower (noisier pool).

- **Generator = Anthropic Opus.** One vendor supplied both generation and verification models (Opus). Independent adversarial verification reduces but cannot eliminate systematic preferences for particular question forms. The ~5% rejection rate (1322 → 1255) is the only quantitative measure of verification strictness.

- **Only the single-relevant validation sample was cross-checked.** The 250-question sample (4.2) agrees with the full run, but both use the same pipeline. No external ground truth from human relevance annotations exists.

- **Git state of comparison runs.** The grid/three-model runs referenced by `methodology.md` used dirty working trees (e.g. `45bf322_dirty`) with n=30/configuration. Narrow margins (~0.01–0.03) barely exceed statistical noise (`methodology.md` caveat lines 349–351). This concerns `focused-260q` directly and matters when comparing datasets with Wikipedia.

<a id="7-reproduzierbarkeit"></a>

## 7 Reproducibility

Scripts are registered as `tsx` entry points in `package.json`. The committed corpus and dataset (`tests/evals/data/corpora/wikipedia-survival/`, `tests/evals/data/datasets/wikipedia-survival-1255q-2026-06-13T11-42-44.json`) need regeneration only when sample documents or generator prompts change (`README.md` lines 16–17).

Corpus construction (regenerate only if needed, `wikipedia-survival.md` lines 18–20)

```bash
# 1. Fetch extracts (MediaWiki prop=extracts) → corpora/wikipedia-survival/*.txt + chunks.json
pnpm tsx tests/evals/synth/fetch-wikipedia-corpus.ts

# 2. Prepare generation batches (≈15 chunks/batch)
pnpm tsx tests/evals/synth/prep-gen-batches.ts

# 3. Assemble verified candidates into the dataset (schema and integrity checks)
pnpm tsx tests/evals/synth/assemble-wiki-dataset.ts

# 4. Inspect dataset (counts, theme-split, dangling-refs)
pnpm tsx tests/evals/synth/inspect-dataset.ts
```

Reproduce retrieval evaluation on the committed dataset.

```bash
# fake-stub smoke (Table 4.1) — n=1255, no LLM load
pnpm evals:run        # tsx tests/evals/run.ts

# Full sweep / matrix (real bridges, GPU placement → Table 4.2)
pnpm evals:sweep      # tsx tests/evals/sweep.ts
pnpm evals:matrix     # tsx tests/evals/sweep.ts --configs matrix

# Aggregate run directories into a paper table (provenance includes git-sha, dirty, CPU, RAM, dataset-sha256)
pnpm evals:paper      # tsx tests/evals/aggregate-paper.ts   (--clean-only filters out dirty runs)
```

Each sweep writes an immutable run directory `report/runs/<stamp>_<git-sha>[_dirty]/` with `env.json` (hardware) and `dataset.json` (SHA-256), preserving hardware and exact dataset provenance (`runDir.ts` lines 10–22).

<a id="referenzen"></a>

## References

**Internal sources (evidence and code)**

- `papers/_evidence/methodology.md` — shared methods, metric definitions, dataset overview and caveats.
- `papers/_evidence/wikipedia-survival.md` — corpus construction, multi-agent generation, retrieval table and GPU timing.
- `tests/evals/report/2026-06-13T11-43-42.md` — fake-stub baseline (table 4.1).
- `tests/evals/README.md` — evaluation principles, workflow, composite formula and TTFT phases.
- `tests/evals/metrics.ts` — recall@k / recall_req@k / MRR / nDCG@k definitions and code.
- `tests/evals/judge/Judge.ts` — three-dimensional judge, prompts, parsing and compositeScore.
- `tests/evals/pipeline/configs.ts` — configuration sources, LLM pinning and cache pitfall.
- `tests/evals/pipeline/Chunker.ts` — `FixedSizeChunker` (512/64).
- `tests/evals/runDir.ts` — run directory layout, environment/git/dataset provenance and SHA-256.
- `tests/evals/synth/{fetch-wikipedia-corpus,prep-gen-batches,assemble-wiki-dataset,inspect-dataset}.ts` — corpus/dataset pipeline.
- `tests/evals/data/corpora/wikipedia-survival/manifest.json` — corpus provenance.
- `tests/evals/data/datasets/wikipedia-survival-1255q-2026-06-13T11-42-44.json` — dataset.

**External datasets, models and licenses**

- English Wikipedia (`prop=extracts&explaintext=1`), fetched 2026-06-13 — **CC BY-SA 4.0**.
- XQuAD (comparison dataset, `google-deepmind/xquad`) — **CC BY-SA 4.0**, cite Artetxe et al. 2020, arXiv:1910.11856.
- Embedder **bge-m3** (Q4_K_M) — corpus/query embeddings.
- Reranker **bge-reranker-v2-m3** (Q4_K_M) — cross-encoder reranking, pool=50.
- LLM under test **Qwen3-8B** (`'full'` profile) — pinned for end-to-end runs (inactive here).
- Judge **Nemotron 3 Nano 30B-A3B** (XL profile, ~18 GB VRAM) — pinned for pass 2 only (inactive here).
- Question generator and adversarial verifier **Anthropic Opus** (agent-based).
