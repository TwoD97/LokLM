<a id="adaptive-top-k-nach-query-intent-coverage-gewinn-für-broad--und-summary-anfragen"></a>

# Adaptive top-k by query intent — coverage gains for broad and summary queries

**Abstract.** We test whether the `classifyQueryBreadth` heuristic in `QAService`, which maps query intent to retrieval depth (`focused → topK=3`, `broad → topK=8`, `summary → topK=12`), delivers more relevant chunks to the LLM than the previous fixed `topK=3` on a dataset dominated by broad and summary questions. We measure multi-relevant recall (`recall_req@K`) on 25 hand-curated questions (6 focused, 13 broad, 6 summary) against 109 chunks from 5 sample documents. Raising `topK=3` to `topK=12` increases aggregate coverage from `0.427` to `0.592` (+39%). The breakdown by intent reveals the main effect. Summary coverage rises from `0.236` to `0.468` (+98%), broad from `0.481` to `0.615` (+28%), and focused plateaus at k=8 (`0.500 → 0.667`). Even `topK=12` reaches only ~47% of required summary chunks, the observed limit of increasing top-k alone. This small, dirty run (LLM/judge disabled, small `n`) measures retrieval recall only. It establishes coverage gains without measuring answer quality.

<a id="1-einleitung--motivation"></a>

## 1 Introduction and motivation

Fixed-depth retrieval-augmented generation puts the same number of chunks (`topK`) into the prompt for “Was ist Flash-Attention?” (“What is Flash Attention?”, one fact) and “Fasse die wichtigsten Chunking-Strategien für RAG zusammen” (“Summarize the main chunking strategies for RAG”, a whole document). A small `topK` suits single-chunk facts because only one correct chunk needs to rank in the top k. Broad and summary answers span multiple chunks, so too small a `topK` systematically excludes evidence before the LLM can see it.

The `classifyQueryBreadth` heuristic in `src/main/services/qa/QAService.ts` classifies intent and adjusts depth accordingly (`focused → topK=3`, `broad → topK=8`, `summary → topK=12`). Our question is narrow and falsifiable. Does intent-dependent depth retrieve more relevant chunks than the previous fixed `topK=3` on a dataset heavy in broad and summary questions, and how large can that gain be?

Whether extra chunks improve final answers **remains open**. Coverage ≠ answer quality. Judging did not run (section 6).

The question comes from `tests/evals/report/adaptive-topk-2026-05-21.md` (introduction) and `papers/_evidence/adaptive-topk.md` (“What was tested”).

<a id="2-aufbau--methodik"></a>

## 2 Setup and methods

<a id="21-hardware-dev-mess-box"></a>

### 2.1 Hardware (development and measurement machine)

`tests/evals/runDir.ts` (`hardwareInfo()`) automatically records hardware in `env.json` and the report header.

| Field        | Value                                         | Source                                      |
| ------------ | --------------------------------------------- | ------------------------------------------- |
| CPU          | Intel(R) Core(TM) i9-9900K CPU @ 3.60GHz × 16 | env.json / summary.md                       |
| RAM          | 31.9 GB                                       | env.json / summary.md                       |
| GPU          | RTX 5090 (32 GB VRAM)                         | `papers/_evidence/methodology.md` section 2 |
| OS / release | win32 / 10.0.26200                            | env.json                                    |
| node         | v22.15.1                                      | env.json                                    |

Placement mirrors production defaults with **BGE-M3 embedding on CPU** and **bge-reranker-v2-m3 reranking on GPU**. See `papers/_evidence/adaptive-topk.md` (run environment and configuration) and `papers/_evidence/methodology.md` section 2.

### 2.2 Harness

- **Evaluation and testing.** Evaluations complement the test pyramid by comparing configurations on recall@k, MRR and nDCG. An evaluation scores better or worse without “failing.” See `tests/evals/README.md` lines 10–13 via `papers/_evidence/methodology.md` section 1.
- **Run directory and provenance.** A sweep writes `report/runs/<stamp>_<git-sha>[_dirty]/` containing `env.json` (CPU/RAM/OS/git/node), `dataset.json` (path and SHA-256), `summary.md`/`.json` (comparison table) and `ranking.md` (sorted by composite), plus `result.json` and `per-question.jsonl` per configuration. Directories are never overwritten. The `_dirty` flag prevents mistaking a dirty run for a clean baseline. See `tests/evals/runDir.ts` and `tests/evals/README.md` lines 127–142 via `papers/_evidence/methodology.md` section 7.
- **Chunker.** `fixed-512-64` uses 512-character windows with overlap 64 (`step = size − overlap`). `size` counts characters rather than tokens. See `tests/evals/pipeline/Chunker.ts` via `papers/_evidence/methodology.md` section 5.
- **Configuration set.** `adaptiveTopKConfigs()` provides 3 settings k3/k8/k12, all with `topKToRerank=20` and differing only in `topKToLLM`. See `tests/evals/pipeline/configs.ts` via `papers/_evidence/methodology.md` section 6.

<a id="23-metrik-definitionen"></a>

### 2.3 Metric definitions

Taken directly from `tests/evals/metrics.ts` via `papers/_evidence/methodology.md` section 3.

| Metric           | Definition                                                                                                  | Formula in code                                                                       |
| ---------------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| **recall@k**     | Fraction of queries with the correct answer among the first k results (single relevant)                     | `hits / results.length`, hit if `chunkIds.slice(0,k).includes(expected)`              |
| **recall_req@k** | Mean fraction of required chunks in the first k (multi-relevant). If `required` is absent, use `[expected]` | `Σ (\|required ∩ topK\| / \|required\|) / N`                                          |
| **MRR**          | Mean reciprocal rank, `1/rank` averaged over queries                                                        | `Σ (1/rank) / N`, `rank = indexOf(expected)+1`                                        |
| **nDCG@k**       | Normalized discounted cumulative gain at k                                                                  | `Σ (1/log2(rank+1)) / N`, ideal DCG for one relevant result is always `1/log2(2) = 1` |

Our primary metric is **`recall_req@K`** (multi-relevant recall).

```
recall_req@K = mean_q( |required(q) ∩ retrieved_top-K(q)| / |required(q)| )
```

`recall_req@K` reduces exactly to classical `recall@K` when `|required| = 1`. The example in `metrics.ts` gives `required=[A,B,C,D] , top-K=[A,X,C,Y,B] → |{A,C,B}|/4 = 0.75`. See `tests/evals/metrics.ts` lines 15–16 and 67–82 and `papers/_evidence/adaptive-topk.md` (methods, metric).

**Ranking composite** (sort key in `ranking.md`)

```
composite = 2 × judge.score + 1 × recall@5 − 0.5 × (TTFT_p50_ms / 1000)
```

Here `judge` is empty (`llmEnabled:false`, `judgeAvg:null`), effectively reducing the composite to `recall@5 − 0.5 × ttft_sec`. See `tests/evals/judge/Judge.ts` lines 226–255 via `papers/_evidence/methodology.md` section 4 and `papers/_evidence/adaptive-topk.md` (methods, ranking composite).

<a id="3-datensatz"></a>

## 3 Dataset

We use the hand-curated multi-relevant dataset `handcrafted-adaptive-topk-2026-05-21T18-46-35.json`.

| Field                        | Value                                   | Source                                    |
| ---------------------------- | --------------------------------------- | ----------------------------------------- |
| generator                    | `manual-handcrafted:adaptive-topk-eval` | dataset JSON header (line 2)              |
| generatedAt                  | `2026-05-21T18:46:35.814Z`              | dataset JSON header (line 3)              |
| chunker                      | `fixed-512-64`                          | dataset JSON header (line 4)              |
| numQuestions                 | 25                                      | run dataset.json / summary.json `dataset` |
| numChunks                    | 109                                     | run dataset.json / summary.json `dataset` |
| sha256 (first 16 hex digits) | `7309d51bec624f6d`                      | run dataset.json / summary.json `dataset` |
| library                      | null                                    | run dataset.json                          |

See `tests/evals/data/datasets/handcrafted-adaptive-topk-2026-05-21T18-46-35.json` (header lines 1–4), `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/dataset.json` and `papers/_evidence/adaptive-topk.md` (dataset and provenance).

**Corpus.** The 5 sample documents yield 109 chunks (fixed-512-64). Two were new for this evaluation.

- `chunking-strategien.txt` — 29 chunks, ~1600 words
- `llm-inferenz-optimierung.txt` — 27 chunks, ~1590 words

The 3 existing documents (eval-metriken, loklm-architektur, rag-grundlagen) remain as distractors.

**Questions by intent.** We manually curated 25 questions about the 2 new documents.

| Intent  |   n | Type                               |
| ------- | --: | ---------------------------------- |
| focused |   6 | Single-chunk facts (control group) |
| broad   |  13 | Lists / comparisons                |
| summary |   6 | Whole-document summaries           |

Each question has a manually curated `requiredChunkIds` set listing all chunks needed for a complete answer. See `tests/evals/report/adaptive-topk-2026-05-21.md` (setup, corpus and questions) and `papers/_evidence/adaptive-topk.md` (corpus and question distribution).

<a id="4-ergebnisse"></a>

## 4 Results

Figures come from `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/` (git `2208911`, dirty, branch `feat/settings-ollama-connector`) and the narrative report `tests/evals/report/adaptive-topk-2026-05-21.md`. Each table identifies its source.

<a id="41-tabelle-a--headline"></a>

### 4.1 Table A — Headline

See `tests/evals/report/adaptive-topk-2026-05-21.md` (## Headline).

| Config            |   n |   r@5 | r_req@5 |  r_req@12 |
| ----------------- | --: | ----: | ------: | --------: |
| adaptive_k3_rr20  |  25 | 0.480 |   0.427 |     0.427 |
| adaptive_k8_rr20  |  25 | 0.520 |   0.507 |     0.527 |
| adaptive_k12_rr20 |  25 | 0.520 |   0.507 | **0.592** |

Aggregate finding (translated from the report) “Increasing topK=3 → topK=12 raises multi-relevant coverage from 0.427 to 0.592 (+39%).”

<a id="42-tabelle-b--per-intent-breakdown-das-eigentliche-signal"></a>

### 4.2 Table B — breakdown by intent (the main signal)

See `tests/evals/report/adaptive-topk-2026-05-21.md` (## Per-Intent-Breakdown).

| Intent  |   n | k=3 r_req@12 | k=8 r_req@12 | k=12 r_req@12 | Δ (k=3→k=12) |
| ------- | --: | -----------: | -----------: | ------------: | -----------: |
| focused |   6 |        0.500 |        0.667 |         0.667 |        +33 % |
| broad   |  13 |        0.481 |        0.558 |         0.615 |        +28 % |
| summary |   6 |        0.236 |        0.319 |     **0.468** |    **+98 %** |

<a id="43-tabelle-c--quality--ttft-per-config"></a>

### 4.3 Table C — quality and TTFT by configuration

See `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.md` (## Quality + TTFT). `judge`, `TTFT` and `FullResp` show `-` because generation and judging were disabled (`llmEnabled:false`). `qEmb`/`retr`/`rerank` are phase means in ms and `rss-max` is in MiB.

| Config            |   n |   r@5 |  r@10 | r_req@5 | r_req@12 |   MRR | judge |  qEmb | retr | rerank | prefill | rss-max | cpu % | composite |
| ----------------- | --: | ----: | ----: | ------: | -------: | ----: | ----: | ----: | ---: | -----: | ------: | ------: | ----: | --------: |
| adaptive_k3_rr20  |  25 | 0.480 | 0.480 |   0.427 |    0.427 | 0.380 |     - | 406.5 |  0.7 |  342.0 |       0 |    1625 |   100 |     0.114 |
| adaptive_k8_rr20  |  25 | 0.520 | 0.520 |   0.507 |    0.527 | 0.388 |     - | 408.0 |  0.5 |  323.8 |       0 |    1352 |    95 |     0.156 |
| adaptive_k12_rr20 |  25 | 0.520 | 0.600 |   0.507 |    0.592 | 0.400 |     - | 405.0 |  0.5 |  323.4 |       0 |    1479 |    96 |     0.159 |

<a id="44-tabelle-d--ranking-nach-composite"></a>

### 4.4 Table D — ranking by composite

See `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/ranking.md`. `judge` and `TTFT`/`FullResp` show `-` as above.

| Rank | Config            | Composite | recall@5 |
| ---: | ----------------- | --------: | -------: |
|    1 | adaptive_k12_rr20 |     0.159 |    0.520 |
|    2 | adaptive_k8_rr20  |     0.156 |    0.520 |
|    3 | adaptive_k3_rr20  |     0.114 |    0.480 |

<a id="45-tabelle-e--full-precision-per-config-metriken"></a>

### 4.5 Table E — full-precision metrics by configuration

These unrounded figures underlie tables A, C and D. See `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.json` (`results[]`).

| Config            |  nQ | recall@1 | recall@5 | recall@10 |             r_req@5 |            r_req@10 |            r_req@12 |                 MRR |             nDCG@10 |           composite | llmEnabled |
| ----------------- | --: | -------: | -------: | --------: | ------------------: | ------------------: | ------------------: | ------------------: | ------------------: | ------------------: | ---------- |
| adaptive_k3_rr20  |  25 |     0.28 |     0.48 |      0.48 | 0.42666666666666664 | 0.42666666666666664 | 0.42666666666666664 |                0.38 | 0.40618595071429153 | 0.11394560000003545 | false      |
| adaptive_k8_rr20  |  25 |     0.28 |     0.52 |      0.52 |  0.5066666666666666 |  0.5266666666666666 |  0.5266666666666666 | 0.38799999999999996 |  0.4216600630036732 | 0.15636754999999541 | false      |
| adaptive_k12_rr20 |  25 |     0.28 |     0.52 |       0.6 |  0.5066666666666666 |                0.56 |  0.5923809523809525 | 0.39977777777777773 |  0.4452638558829479 |   0.158799399999989 | false      |

<a id="46-tabelle-f--phase-timings--ressourcen"></a>

### 4.6 Table F — phase timings and resources

See `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.json` (`results[].phased`, `results[].resourcePeak`, `results[].buildMs`). Units are ms and MiB. `freeVramGBMin = null` because VRAM was not sampled. `prefill`/`firstDecode`/`fullResponse` are 0 throughout (LLM disabled). TTFT stubs exist despite `llmEnabled:false` and appear as `-` in the headline and summary.md.

| Config            | qEmbed p50 | qEmbed p95 | retrieve p50 | rerank p50 | rerank p95 | ttft p50 (stub) | ttft p95 (stub) | rssMiBMax | rssMiBMean | cpuLoadMean |
| ----------------- | ---------: | ---------: | -----------: | ---------: | ---------: | --------------: | --------------: | --------: | ---------: | ----------: |
| adaptive_k3_rr20  |    392.889 |    681.384 |        0.559 |    328.380 |    435.782 |         732.109 |        1026.527 |      1625 |       1043 |       0.997 |
| adaptive_k8_rr20  |    406.069 |    673.115 |        0.467 |    323.511 |    333.071 |         727.265 |        1005.419 |      1352 |       1299 |       0.953 |
| adaptive_k12_rr20 |    401.202 |    689.638 |        0.459 |    323.119 |    337.620 |         722.401 |        1018.732 |      1479 |       1329 |       0.963 |

Only the first configuration incurs corpus embedding cost in `buildMs` (`adaptive_k3_rr20` took 271597.5674 ms ≈ 4.5 min). Both subsequent configurations hit the embedding cache (`adaptive_k8` took 0.0041 ms and `adaptive_k12` took 0.0027 ms). See `summary.json` (`results[].buildMs`).

<a id="5-diskussion--befunde"></a>

## 5 Discussion and findings

1. **Summary coverage nearly doubles** from `topK=3` (`0.236`) to `topK=12` (`0.468`), Δ +98%. With 3 prompt chunks the model sees less than a quarter of the evidence needed for a complete summary on average (24%). With 12 it sees nearly half (47%). This strongest effect rests on 6 summary questions. See `papers/_evidence/adaptive-topk.md` (finding 1).

2. **Broad questions gain substantially from k=8 → k=12** (+10% from `0.558` to `0.615`, overall `0.481 → 0.558 → 0.615`). Comparisons and lists work best at k=8 or higher. See `papers/_evidence/adaptive-topk.md` (finding 2).

3. **Focused coverage plateaus at k=8** (`0.500 → 0.667 → 0.667`). Raising k to 12 neither helps nor hurts. This is the desired pattern, allocating extra chunks where useful (summary/broad) while keeping focused queries small. See `papers/_evidence/adaptive-topk.md` (finding 3).

4. **Aggregate gain.** `r_req` rises from `0.427` (k3) to `0.592` (k12), +39%. Composite ranking puts `adaptive_k12_rr20` (`0.159`) ahead of `adaptive_k8_rr20` (`0.156`) and `adaptive_k3_rr20` (`0.114`), driven solely by recall@5 in the reported interpretation because `judge`/TTFT are absent. See `papers/_evidence/adaptive-topk.md` (findings 4–5).

5. **Summary coverage ceiling.** Even `topK=12` reaches only ~47% of required summary chunks. This appears to limit depth scaling on this corpus. Further increasing `topK` would increasingly collect distractors in place of missing required chunks. Higher coverage calls for another mechanism such as whole-document MapReduce. See `papers/_evidence/adaptive-topk.md` (summary ceiling caveat).

6. **`FOCUSED_TOP_K=3` may be too conservative.** A +33% focused gain from k=3 → k=8 is surprising for a supposed single-chunk control. Some facts likely rank 4–7 after reranking, outside positions 1–3, so `topK=3` misses them. If confirmed, `FOCUSED_TOP_K=3` may be too conservative and a wider baseline (k=5) could help all three intents. This needs a dedicated focused evaluation. See `papers/_evidence/adaptive-topk.md` (FOCUSED_TOP_K=3 caveat).

<a id="6-limitationen--threats-to-validity"></a>

## 6 Limitations and threats to validity

- **Coverage ≠ answer quality.** This run measures retrieval recall alone. The planned parallel judge pass (Nemotron 30B-A3B XL) failed for lack of VRAM. Only ~19 GB of the RTX 5090’s 32 GB was free at runtime and Nemotron Q4 plus KV cache needs ~20–22 GB. The 75 generated answers in `2026-05-21T18-55-39_2208911_dirty/configs/*/per-question.jsonl` can be judged after freeing VRAM. **TODO: judge run needed** to establish whether coverage improves quality. See `papers/_evidence/adaptive-topk.md` (coverage caveat), confirmed by `llmEnabled:false`/`judgeAvg:null` in summary.json.

- **Small samples per intent.** Of 25 questions, focused n=6, broad n=13 and summary n=6. With only 6 questions behind the +98% headline, individual hits and misses move percentages substantially. Margins indicate direction with limited precision. **TODO: larger run needed** for reliable effect sizes by intent. See `papers/_evidence/adaptive-topk.md` (sample size caveat).

- **Run marked `dirty`.** The working tree contained uncommitted changes (git `2208911`, branch `feat/settings-ollama-connector`). The `_dirty` directory suffix disqualifies this as a clean baseline. See env.json / summary.md via `papers/_evidence/adaptive-topk.md` (run environment).

- **Mixed placement limits timing comparisons.** CPU embedding mirrors production defaults, with GPU reranking. Table F therefore cannot represent CPU-only user timing. LLM prefill, usually dominant in TTFT, is 0 because the LLM was disabled. Tables C/F contain TTFT stubs in place of real time-to-first-token measurements. See `papers/_evidence/methodology.md` sections 2 and 11 and `papers/_evidence/adaptive-topk.md` (table 6 note).

- **VRAM was not sampled** (`freeVramGBMin = null` for all configurations). See summary.json (`resourcePeak.freeVramGBMin`).

- **Evaluation bypasses production RAG.** It isolates embedding and reranking on prepared chunks, skipping BM25+dense fusion, multi-query expansion, title boost, short-chunk penalty, recency heuristics, document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC. These can change production coverage. See `papers/_evidence/methodology.md` section 11.

- **`chunk-size` counts characters** in the evaluation chunker (`fixed-512-64` = 512 characters). Account for this when estimating tokens. See `tests/evals/pipeline/Chunker.ts` line 9 via `papers/_evidence/methodology.md` section 5.

<a id="7-reproduzierbarkeit"></a>

## 7 Reproducibility

Run a `--configs adaptive --no-llm` sweep against the committed dataset. Commands come from `package.json` (`scripts`) and the CLI header in `tests/evals/sweep.ts`.

```bash
# 1) Prepare evaluation models (Embedder bge-m3, Reranker bge-reranker-v2-m3)
node scripts/download-models.mjs evals

# 2) Adaptive top-k sweep on the committed dataset, retrieval-only (no LLM/Judge)
pnpm evals:sweep -- \
  --dataset tests/evals/data/datasets/handcrafted-adaptive-topk-2026-05-21T18-46-35.json \
  --configs adaptive \
  --no-llm

# Direct equivalent
tsx tests/evals/sweep.ts \
  --dataset tests/evals/data/datasets/handcrafted-adaptive-topk-2026-05-21T18-46-35.json \
  --configs adaptive \
  --no-llm
```

Notes

- `--configs adaptive` selects `adaptiveTopKConfigs()` with 3 points k3/k8/k12, all `topKToRerank=20`. See `tests/evals/sweep.ts` lines 178–179 and `tests/evals/pipeline/configs.ts`.
- `--no-llm` sets every `config.llm` to `null` (skip TTFT/judge), matching this run. See `tests/evals/sweep.ts` lines 22 and 838.
- Without `--dataset` the sweep selects the newest file in `tests/evals/data/datasets/`. See `tests/evals/sweep.ts` line 19.
- Each sweep creates a new `report/runs/<stamp>_<git-sha>[_dirty]/` directory without overwriting existing ones. See `tests/evals/runDir.ts`.
- **Test whether coverage improves quality** after freeing VRAM. Repeat with `--judge` and a pinned XL judge, e.g. `pnpm evals:sweep -- --dataset <…> --configs adaptive --judge --judge-context 8192`. See `tests/evals/sweep.ts` lines 17, 26–27 and 840.

To check dataset integrity, compare the SHA-256 prefix (first 16 hex digits) in `dataset.json` against `7309d51bec624f6d`. A different hash on rerun indicates a dataset change. See `tests/evals/runDir.ts` and `papers/_evidence/adaptive-topk.md` (dataset provenance).

<a id="referenzen"></a>

## References

**Source files relative to the workspace**

- `tests/evals/report/adaptive-topk-2026-05-21.md` — narrative report (headline, breakdown by intent, interpretation and conclusion), tables A and B.
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.md` — quality and TTFT, table C.
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.json` — full-precision metrics, phases and resources, tables E and F.
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/ranking.md` — composite ranking, table D.
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/dataset.json` — dataset provenance (SHA-256 `7309d51bec624f6d`).
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/env.json` — run environment (CPU/RAM/git/node).
- `tests/evals/data/datasets/handcrafted-adaptive-topk-2026-05-21T18-46-35.json` — dataset (header lines 1–4, generator/generatedAt/chunker).
- `src/main/services/qa/QAService.ts` — `classifyQueryBreadth` heuristic (focused→3 / broad→8 / summary→12).
- `tests/evals/metrics.ts` — `recall@k` / `recall_req@k` / `MRR` / `nDCG@k` definitions.
- `tests/evals/pipeline/configs.ts` — `adaptiveTopKConfigs()` and LLM pinning.
- `tests/evals/pipeline/Chunker.ts` — `FixedSizeChunker` (512/64).
- `tests/evals/runDir.ts` — run directory layout, environment/git/dataset provenance, SHA-256.
- `tests/evals/judge/Judge.ts` — three-dimensional judge and composite formula.
- `papers/_evidence/adaptive-topk.md` — domain evidence (all figures verbatim).
- `papers/_evidence/methodology.md` — shared methodology.

**External datasets and models with licenses**

- **BGE-M3** (CPU embedder) — BAAI, MIT license.
- **bge-reranker-v2-m3** (GPU reranker) — BAAI, Apache-2.0 license.
- **Nemotron 3 Nano 30B-A3B** (XL judge, **not** loaded for this run) — NVIDIA, NVIDIA Open Model License.
- The `handcrafted-adaptive-topk` dataset was manually curated (`manual-handcrafted:adaptive-topk-eval`) and belongs to this repository. No external dataset license applies.
