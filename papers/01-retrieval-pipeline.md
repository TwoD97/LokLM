<a id="evaluierung-der-retrieval-pipeline-embedder-reranker-und-top-k"></a>

# Evaluating the retrieval pipeline — embedder, reranker and top-k

**Abstract.** We evaluate retrieval quality in LokLM with the `bge-m3` embedder and `bge-reranker-v2-m3` cross-encoder along two axes, `topK` (chunks passed to the LLM) and `rerank-pool` (candidates retrieved before reranking). In a grid sweep on the small, well-ordered `agent-batch` pool (52 chunks), `k=3` maximizes quality and reranking helps inconsistently. The winner with the judge has reranking off (`grid_k3_rr0`, composite 2.243). Cross-dataset validation at scale on `wikipedia-survival` (2939 chunks, 1255 questions) reverses this finding. Reranking raises recall@1 from 0.552 to 0.844 (+0.292) and MRR from 0.623 to 0.867. Here recall@5 = recall@10 = 0.894 marks the ceiling of the dense top-50 pool. We analyze this ceiling, how pool noise affects the value of reranking, and timing caveats (GPU reranking ~80–160 ms vs. CPU 1–2 s, CPU corpus embedding > 70 min). All figures come from committed run reports or evidence files. “TODO: run needed” marks outstanding measurements.

---

<a id="1-einleitung--motivation"></a>

## 1 Introduction and motivation

LokLM runs RAG locally. Retrieval determines whether the LLM under test sees the right passage at all. It uses a dense embedder (`bge-m3`, CPU by default in production) and an optional cross-encoder (`bge-reranker-v2-m3`, opt-in in production). Two parameters directly affect quality and latency, `topK` (prompt chunk count) and `rerank-pool` (how far down the dense candidate list the reranker reorders results). **Does cross-encoder reranking help on a clean pool ranked by cosine similarity, and which `topK` maximizes quality at the lowest TTFT?**

Reranking adds latency (1–2 s on CPU), so enabling it by default requires a corresponding quality gain. To test whether findings from 52 chunks generalize to realistic collections with thousands of distractors, we validated on `wikipedia-survival` (2939 chunks). LokLM treats evaluations as **separate from the test pyramid** (`unit/`, `integration/`, `tx/`, `e2e/`). Tests check correctness with pass/fail assertions. Evaluations compare **probabilistic pipeline quality** using recall@k, MRR and nDCG. An evaluation can score better or worse without “failing.”

<a id="2-aufbau--methodik"></a>

## 2 Setup and methods

<a id="21-hardware-dev-mess-box"></a>

### 2.1 Hardware (development and measurement machine)

All runs used the same **Intel(R) Core(TM) i9-9900K CPU @ 3.60GHz × 16, 31.9 GB RAM** and **RTX 5090 (32 GB VRAM)**. OS `win32`, release `10.0.26200`, architecture `x64`, Node `v22.15.1`. In `runDir.ts`, `hardwareInfo()` automatically records hardware in `env.json`. The caller supplies VRAM and GPU backend details.

**Placement convention** (mirroring production defaults) puts the **embedder on CPU** and the reranker and LLM on GPU. GPU runs **check correctness and quality**. Representative production CPU timings require separate `evals:sweep --no-llm` runs. This distinction matters for section 5.

<a id="22-harness-und-provenienz"></a>

### 2.2 Harness and provenance

Each sweep writes an immutable `report/runs/<stamp>_<git-sha>[_dirty]/` containing `env.json` (CPU/RAM/OS/git/node), `dataset.json` (path and SHA-256 hash), `summary.md`/`.json` (configuration comparison), `ranking.md` (sorted by composite) and a directory per configuration with `result.json`, `per-question.jsonl` and `resource-samples.jsonl`. **Directories are never overwritten**. The Git SHA and `_dirty` flag prevent mistaking a dirty run for a clean baseline. The SHA-256 prefix in `dataset.json` (first 16 hex digits) supports comparison over time.

All production configurations use the canonical `fixed-512-64` chunker (512-character windows, overlap 64, `step = size − overlap`). When estimating tokens, remember that `size` counts **characters**.

<a id="23-metrik-definitionen"></a>

### 2.3 Metric definitions

From `tests/evals/metrics.ts`, for one relevant result per query (exactly one ground-truth `chunkId`).

| Metric       | Definition (`metrics.ts`)                                             | Formula in code                                                                            |
| ------------ | --------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| **recall@k** | Fraction of queries with the correct answer among the first k results | `hits / results.length`, hit if `chunkIds.slice(0,k).includes(expected)`                   |
| **MRR**      | Mean reciprocal rank, averaging 1/rank over all queries               | `Σ (1/rank) / N`, `rank = indexOf(expected)+1`                                             |
| **nDCG@k**   | Normalized discounted cumulative gain at k                            | `Σ (1/log2(rank+1)) / N`, ideal DCG for a single relevant result is always `1/log2(2) = 1` |

Broad and summary questions also use `recall_req@k` (multiple relevant results, mean fraction of required chunks in the top k). It reduces exactly to recall@k when `|required|=1`. Both datasets evaluated here have one relevant result (`requiredChunkIds=[chunkId]`), so the metrics coincide.

<a id="24-composite-score-und-judge"></a>

### 2.4 Composite score and judge

For the LLM runs (run B), a **composite score** ranks configurations.

```
composite = 2 × judge.score + 1 × recall@5 − 0.5 × (TTFT_p50_ms / 1000)
```

The chosen weights prioritize quality (judge ×2), use recall@5 ×1 as fallback when the judge is absent and penalize TTFT linearly in seconds (×0.5, maximum penalty of −1 at 2 s TTFT). Higher is better, with NaN handling. The **judge** is **Nemotron 3 Nano 30B-A3B** (local XL profile, ~18 GB VRAM, deterministically pinned, loaded only on pass 2). It scores correctness, groundedness and helpfulness on 0–10 scales normalized to 0..1, with `score = (c + g + h) / 3`. Pinning the LLM under test separately (`'full'` = Qwen3-8B) avoids self-bias.

In retrieval-only run A (`llmEnabled` off), the judge column is empty (`-`) and the composite effectively becomes `recall@5 − ttft_sec × 0.5`. **Composite scores cannot be compared directly across runs** (A ~0.19–0.51 without a judge term, B ~2.0–2.24 with `2·judge`).

<a id="25-pipeline-configs-und-namensschema"></a>

### 2.5 Pipeline configurations and naming

In `grid_k<topK>_rr<pool>`, `k` counts chunks passed to the LLM and `rr` gives reranking depth (`rr0` disables reranking). Only these vary. The embedder (`bge-m3`) and reranker (`bge-reranker-v2-m3`) are fixed. Run B tests Qwen3-8B Instruct (GPU/CUDA, Q4_K_M, ~5 GB VRAM). Pinning to `'full'` and avoiding `'auto'` prevents `resolveLlmPath` from loading the XL judge as the model under test.

TTFT comprises six phases (`ttftMs = sum(queryEmbed, retrieve, rerank, promptAssemble, prefill, firstDecode)`). The `rerank` phase captures cross-encoder cost (0 when `topKToRerank=0`).

<a id="3-datensatz"></a>

## 3 Datasets

All three datasets use `fixed-512-64`.

| Dataset (file)                                         | Questions | Chunks | Generator                                     | License / source                                                                                               |
| ------------------------------------------------------ | --------: | -----: | --------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| `agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json` |       260 |     52 | `agent-batch:claude-opus-4-7`                 | source batch for grid sweep, sha256 `43207410dc46debe`, `generatedAt 2026-05-17T20:43:09.742Z`, `library null` |
| `focused-260q-2026-05-24T16-59-04.json`                |       260 |     52 | `salvage-focused:agent-batch:claude-opus-4-7` | recovered from agent-batch, all 260 `intent=focused`, `requiredChunkIds=[chunkId]`, single-relevant            |
| `wikipedia-survival-1255q-2026-06-13T11-42-44.json`    |      1255 |   2939 | `wikipedia-survival:agent-verified`           | **CC BY-SA 4.0**, English Wikipedia `prop=extracts`, fetched 2026-06-13                                        |

**Grid sweep.** Runs A and B share `agent-batch` (260 questions, 52 chunks). Each configuration used a sample of the 260 questions, **n=10** for A and **n=30** for B.

**Wikipedia survival haystack.** English Wikipedia plain text via `prop=extracts` (no OCR or PDF/HTML parsing) covers 50 articles in 5 survival/reference topics (10 each for `first-aid`, `water-food`, `disease-sanitation`, `wilderness-navigation`, `rebuild-tech`). Removing trailing sections (References/External links/…), normalizing whitespace and applying `fixed-512-64` yielded **2939 chunks**, including **869 referenced** by questions and **2070 distractors** retained in the haystack. Opus agents generated questions and independent verifier agents checked them adversarially. Across 112 generators and verifiers, **1322 candidates yielded 1255 retained questions** (~5% rejected). Counts by topic were first-aid 192, water-food 258, disease-sanitation 267, wilderness-navigation 251 and rebuild-tech 287. Assembly validation found 0 bad lines, 0 unknown IDs, 0 duplicates and 0 dangling required references.

For reproducibility, datasets are **generated once and committed**. Regenerate only when sample documents or generator prompts change.

<a id="4-ergebnisse"></a>

## 4 Results

> All figures come directly from committed run reports or evidence files. We read only summary/ranking/result because `per-question.jsonl` was too large.

<a id="41-lauf-a--reines-retrieval-kein-llmjudge--n10"></a>

### 4.1 Run A — retrieval only (no LLM or judge), n=10

Wider pool range (rr0/10/20/40), higher k (k3/5/8). `judge` = `-`. Composite without judge = `recall@5 − ttft_sec × 0.5`. Sources include `report/runs/2026-05-20T18-31-49_9498853_dirty/summary.md`, `summary.json` and `ranking.md` (git `9498853`, dirty, branch `feat/settings-ollama-connector`).

| Config       |   n | r@1 |   r@5 |  r@10 |    MRR | nDCG@10 | TTFT p50 (ms) | rerank (ms) | composite |
| ------------ | --: | --: | ----: | ----: | -----: | ------: | ------------: | ----------: | --------: |
| grid_k3_rr0  |  10 | 0.5 | 0.800 | 0.800 | 0.6333 |  0.6762 |           667 |         0.0 |     0.467 |
| grid_k5_rr0  |  10 | 0.5 | 0.800 | 0.800 | 0.6333 |  0.6762 |           634 |         0.0 |     0.483 |
| grid_k8_rr0  |  10 | 0.5 | 0.800 | 0.800 | 0.6333 |  0.6762 |           735 |         0.0 |     0.432 |
| grid_k3_rr10 |  10 | 0.7 | 0.900 | 0.900 | 0.8000 |  0.8262 |           792 |       211.9 |     0.504 |
| grid_k5_rr10 |  10 | 0.7 | 0.900 | 0.900 | 0.8000 |  0.8262 |           790 |       158.0 | **0.505** |
| grid_k8_rr10 |  10 | 0.7 | 0.900 | 0.900 | 0.8000 |  0.8262 |           869 |       156.8 |     0.465 |
| grid_k3_rr20 |  10 | 0.6 | 0.800 | 0.800 | 0.7000 |  0.7262 |           963 |       330.4 |     0.318 |
| grid_k5_rr20 |  10 | 0.6 | 0.900 | 0.900 | 0.7250 |  0.7693 |           950 |       311.8 |     0.425 |
| grid_k8_rr20 |  10 | 0.6 | 0.900 | 0.900 | 0.7250 |  0.7693 |          1033 |       312.9 |     0.384 |
| grid_k3_rr40 |  10 | 0.6 | 0.800 | 0.800 | 0.7000 |  0.7262 |          1216 |       628.1 |     0.192 |

Reranking moderately improves recall and MRR. At rr10, r@5/r@10 rise from 0.800 to 0.900, MRR from 0.633 to 0.800 and nDCG@10 from 0.6762 to 0.8262. At rr20/rr40, MRR falls to 0.700–0.725 and rr40 returns r@5 to 0.800. **The optimum is rr10.** Composite winner `grid_k5_rr10` (0.505) narrowly beats `grid_k3_rr10` (0.504). Reranking time within TTFT increases monotonically with depth at k=3, from 0.0 → 211.9 → 330.4 → 628.1 ms (rr0 → rr10 → rr20 → rr40).

<a id="42-lauf-b--retrieval--llm-qwen3-8b--judge--n30"></a>

### 4.2 Run B — retrieval + LLM (Qwen3-8B) + judge, n=30

Narrower pool range (rr0/3/5/10), lower k (k2/3/5). This run supplies the Qwen3-8B results for the three-model comparison. Sources include `report/runs/2026-05-20T19-46-39_45bf322_dirty/summary.md`, `summary.json` and `ranking.md` (git `45bf322`, dirty). Composite = 2·judge + recall@5 − 0.5·TTFT_sec.

| Config       |   n |    r@1 |   r@5 |  r@10 |   MRR | nDCG@10 |  judge |  corr | ground |  help | TTFT p50 (ms) | rerank (ms) | composite |
| ------------ | --: | -----: | ----: | ----: | ----: | ------: | -----: | ----: | -----: | ----: | ------------: | ----------: | --------: |
| grid_k3_rr0  |  30 |    0.5 | 0.700 | 0.700 | 0.589 |  0.6175 | 0.9233 | 0.950 |  0.963 | 0.857 |           606 |         0.0 | **2.243** |
| grid_k5_rr0  |  30 |    0.5 | 0.700 | 0.700 | 0.589 |  0.6175 | 0.9233 | 0.953 |  0.967 | 0.850 |           640 |         0.0 |     2.227 |
| grid_k2_rr5  |  30 |    0.7 | 0.700 | 0.700 | 0.700 |  0.7000 | 0.9222 | 0.950 |  0.967 | 0.850 |           648 |        79.1 |     2.221 |
| grid_k2_rr3  |  30 |    0.7 | 0.700 | 0.700 | 0.700 |  0.7000 | 0.8933 | 0.923 |  0.933 | 0.823 |           610 |       109.7 |     2.182 |
| grid_k3_rr10 |  30 | 0.6333 | 0.733 | 0.733 | 0.683 |  0.6964 | 0.9056 | 0.937 |  0.940 | 0.840 |           743 |       158.9 |     2.173 |
| grid_k5_rr5  |  30 |    0.7 | 0.700 | 0.700 | 0.700 |  0.7000 | 0.9122 | 0.937 |  0.957 | 0.843 |           722 |        79.2 |     2.163 |
| grid_k2_rr10 |  30 | 0.6333 | 0.733 | 0.733 | 0.683 |  0.6964 | 0.8922 | 0.920 |  0.933 | 0.823 |           709 |       159.8 |     2.163 |
| grid_k3_rr3  |  30 |    0.7 | 0.700 | 0.700 | 0.700 |  0.7000 | 0.8878 | 0.913 |  0.930 | 0.820 |           628 |        47.7 |     2.162 |
| grid_k5_rr3  |  30 |    0.7 | 0.700 | 0.700 | 0.700 |  0.7000 | 0.8878 | 0.913 |  0.930 | 0.820 |           645 |        48.6 |     2.153 |
| grid_k5_rr10 |  30 | 0.6333 | 0.733 | 0.733 | 0.683 |  0.6964 | 0.8867 | 0.917 |  0.933 | 0.810 |           787 |       157.9 |     2.113 |
| grid_k3_rr5  |  30 |    0.7 | 0.700 | 0.700 | 0.700 |  0.7000 | 0.8600 | 0.887 |  0.900 | 0.793 |           679 |        81.5 |     2.081 |
| grid_k2_rr0  |  30 |    0.5 | 0.633 | 0.633 | 0.567 |  0.5841 | 0.8311 | 0.860 |  0.867 | 0.767 |           581 |         0.0 |     2.005 |

Both leaders have **reranking off** (`grid_k3_rr0` 2.243, `grid_k5_rr0` 2.227, both judge 0.923). The first reranked configuration ranks third (`grid_k2_rr5` 2.221, judge 0.922). The effect on judge scores **depends on k**. At k=2, rr5 raises the score from 0.831 (rr0) to 0.922, averting a recall collapse (`grid_k2_rr0` ranks last at composite 2.005 / r@5 0.633). At k=3, rr5 lowers it from 0.923 to 0.860 and at k=5 from 0.923 to 0.912. Higher recall@1 with reranking (0.7 vs. 0.5 for `grid_k3_rr0`) does not translate into better judged answer quality.

<a id="43-per-phase-latenz-und-cross-model-kontext-lauf-b"></a>

### 4.3 Latency by phase across models (run B)

The three-model comparison uses the same run B figures and adds latency by phase across three models. We extract only retrieval, reranking and latency data from `report/3-model-comparison-2026-05-20.md` (Per-Phase Latency, Composite Ranking).

| Model        | Config      | qEmb (CPU, ms) | retrieve (ms) | rerank (GPU, ms) | prefill (GPU, ms) | fullResp p50 (ms) |
| ------------ | ----------- | -------------: | ------------: | ---------------: | ----------------: | ----------------: |
| Qwen3-8B     | grid_k3_rr0 |            503 |           0.3 |                0 |               190 |               809 |
| Qwen3-8B     | grid_k5_rr0 |            514 |           0.3 |                0 |               138 |               920 |
| Qwen3-8B     | grid_k2_rr5 |            513 |           0.3 |               79 |                54 |               786 |
| Granite      | grid_k3_rr0 |            505 |           0.3 |                0 |               123 |               800 |
| Granite      | grid_k2_rr5 |            511 |           0.3 |               84 |                61 |               691 |
| Mistral-Nemo | grid_k3_rr0 |            518 |           0.4 |                0 |               112 |               613 |
| Mistral-Nemo | grid_k2_rr5 |            523 |           0.3 |               84 |                64 |               578 |

CPU embedding (`qEmb`) dominates early TTFT (~500 ms). `retrieve` (BM25+dense+sort) takes <0.5 ms and GPU `rerank` costs ~79–84 ms for k2_rr5. GPU TTFT spans a narrow range across all three models (606–693 ms, see three-model comparison).

<a id="44-tabelle-c--wikipedia-survival-retrieval-n1255--voller-2939-chunk-haystack"></a>

### 4.4 Table C — Wikipedia survival retrieval (n=1255, full 2939-chunk haystack)

The full run covers all 1255 questions and 2939 chunks with **GPU placement**, `bge-m3` (Q4_K_M) and `bge-reranker-v2-m3` (Q4_K_M, **pool=50 dense candidates**), one relevant result each. See `papers/_evidence/wikipedia-survival.md` (retrieval results).

| Metric    | dense (bge-m3, no reranking) | dense + rerank (bge-reranker-v2-m3) |
| --------- | ---------------------------: | ----------------------------------: |
| recall@1  |                        0.552 |                           **0.844** |
| recall@5  |                        0.714 |                           **0.894** |
| recall@10 |                        0.758 |                           **0.894** |
| MRR       |                        0.623 |                           **0.867** |
| nDCG@10   |                        0.656 |                           **0.874** |

Preliminary validation (250 stride-sampled questions, dense only, no reranking) agreed with the full run at recall@1 0.544, recall@5 0.688, recall@10 0.744, MRR 0.615 and nDCG@10 0.646.

**GPU timing.** Embedder warm-up took 3.6 s, corpus embedding (2939 chunks) **48.7 s** and the query and reranking loop (1255 questions) **1052 s (~17.5 min, serial)** for 1255 query embeddings and 1255 reranking calls. `EmbedderBridge.embedBatch` embeds serially (node-llama-cpp lacks a batch API). By comparison, CPU `bge-m3` takes ≈ 1.5 s/chunk, exceeding 70 min for 2939 chunks with thermal throttling under sustained load (i9-9900K).

<a id="5-diskussion--befunde"></a>

## 5 Discussion and findings

**1) Reranking helps inconsistently on the clean cosine pool and substantially on a realistic haystack.** This central finding depends on the dataset. Dense retrieval already orders the 52-chunk `agent-batch` pool well, leaving little for the cross-encoder to correct. Configurations without reranking win judged run B. Even in retrieval-only run A, gains peak at rr10 and reverse at rr20/rr40. **On the realistic 2939-chunk haystack**, reranking raises recall@1 from 0.552 to 0.844 (+0.292) and MRR from 0.623 to 0.867. Noise explains the difference. With 2070 distractors, dense retrieval ranks enough false positives highly for cross-encoder reordering to matter.

**2) Recall ceiling.** Reranked Wikipedia recall@5 and recall@10 are **identical** at 0.894. The reranker can only reorder the dense top 50 (pool=50). We interpret 0.894 as the **dense top-50 ceiling**. Dense retrieval places the gold chunk in the top 50 for 89.4% of questions and reranking brings it to first place for 84.4% of all questions. Most remaining misses (~11%) are genuinely difficult. Overlapping 512-character chunks share answer text, so the gold chunk competes with neighbors, an artifact of single-relevant scoring. Increasing the pool beyond 50 should raise this ceiling further (open extension).

**3) k=3 maximizes quality and became the default.** Across the grid and all three models in the comparison, `k=3` maximizes judged quality with a smaller prompt and faster TTFT. Production adopted the recommended `QAService.DEFAULT_TOP_K` change from 8 to 3.

**4) GPU TTFT varies little** (606–693 ms across models/configurations). On CPU, embedding (qEmb currently ~500 ms) and LLM prefill would vary much more. Random recall@1 ≈ 1/2939 ≈ 0.0003 compared with 0.552 for dense bge-m3. The questions provide precise, grounded retrieval targets with meaningful difficulty.

**5) Reranking remains opt-in in production.** It helps little and inconsistently on a clean pool. Wikipedia validation suggests likely gains on the noisier production fusion pool (BM25+dense). CPU-only users would pay 1–2 s, so `cpuOptimized` disables it.

<a id="6-limitationen--threats-to-validity"></a>

## 6 Limitations and threats to validity

- **Small grid samples.** Run A used n=10/configuration and B n=30 of 260 questions. Composite margins (~0.01–0.03) barely exceed statistical noise. Repeat close rankings at n=100 before final decisions. Wikipedia (n=1255) is considerably more robust.
- **Production RAG bypassed.** The evaluation skips BM25+dense fusion, multi-query expansion, heuristics (title boost, short-chunk penalty, recency), document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC. It isolates embedder, reranker and LLM on prepared chunks. The reranking finding applies to the clean cosine ordering. The noisier production fusion pool remains unmeasured. Production TTFT of ~60 s needs separate debugging (likely automatic XL selection, cold load and multi-query).
- **GPU versus CPU timing.** All timings above come from GPU runs for **correctness and quality checks**. Production defaults to CPU embedding. Representative CPU timings require separate `evals:sweep --no-llm` runs. **TODO: run needed** for end-to-end CPU retrieval TTFT.
- **CPU reranking untested.** GPU reranking takes ~80–160 ms. An estimated 1–2 s on CPU makes the quality tradeoff less favorable. Keep rerank=off on CPU only. Measured means are consistent at 47–159 ms (B) and 156–628 ms (A, deeper pools).
- **Dirty Git state.** Both grid runs used `dirty` working trees with uncommitted changes (A `9498853`, B `45bf322`, both on `feat/settings-ollama-connector`). Neither qualifies as a clean baseline.
- **Divergent grid results.** Retrieval alone favors rr10 (A), while judged results favor rr0 (B). Recall/MRR gains do not carry over to judged answer quality. Different grids and samples preclude direct comparison (A k3/5/8 × rr0/10/20/40 @ n=10, B k2/3/5 × rr0/3/5/10 @ n=30).
- **Incomparable composite scores.** A has an empty judge column (~0.19–0.51 composite), B includes `2·judge` (~2.0–2.24).
- **Free VRAM differs** (A ~21.3–21.6 GB, B ~19.2–25.2 GB). Measurements include judge/LLM occupancy and cannot isolate retrieval memory.
- **Mostly German grid dataset and Nemotron 30B-A3B judge.** German nuances may be hard to distinguish or the dataset too small. Wikipedia uses English.
- **Single-relevant artifact.** Some of the ~11% Wikipedia misses reflect shared answer text in adjacent overlapping 512-character chunks, obscuring retrieval quality.
- **Chunk `size` counts characters** in the evaluation chunker. Account for this when discussing tokens.

<a id="7-reproduzierbarkeit"></a>

## 7 Reproducibility

Download models (embedder, reranker, judge and LLM under test).

```bash
pnpm models:evals          # node scripts/download-models.mjs evals
```

**Run A — retrieval grid only (no LLM or judge), n=10**

```bash
pnpm evals:sweep \
  --dataset tests/evals/data/datasets/agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json \
  --configs grid \
  --no-llm \
  --limit 10
# = tsx tests/evals/sweep.ts --dataset <…> --configs grid --no-llm --limit 10
```

`--configs grid` builds the Cartesian product of reranking depth and k. `--no-llm` sets every `config.llm` to `null` (skip TTFT/judge). `--limit 10` caps each configuration at 10 questions.

**Run B — retrieval + LLM (Qwen3-8B) + judge, n=30**

```bash
pnpm evals:sweep \
  --dataset tests/evals/data/datasets/agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json \
  --configs grid \
  --judge \
  --limit 30
# judge model via --judge-path <gguf> or LOKLM_JUDGE_PATH (otherwise profile='xl' = Nemotron 30B-A3B)
```

`--judge` enables two-pass judging (requires LLM configurations). The model under test is pinned to `'full'` (Qwen3-8B), the judge separately to XL.

**Wikipedia survival — full retrieval run (n=1255, GPU)**

```bash
pnpm evals:run \
  --dataset tests/evals/data/datasets/wikipedia-survival-1255q-2026-06-13T11-42-44.json
# = tsx tests/evals/run.ts --dataset <…>  (single-config retrieval scoring over the full haystack)
```

Rebuild the corpus only when sample documents or prompts change. Run `tsx tests/evals/synth/fetch-wikipedia-corpus.ts` → `prep-gen-batches.ts` → `assemble-wiki-dataset.ts` → `inspect-dataset.ts` (provenance in `tests/evals/data/corpora/wikipedia-survival/manifest.json`).

**Aggregate all run directories for the paper**

```bash
pnpm evals:paper --clean-only   # tsx tests/evals/aggregate-paper.ts ; --clean-only filters out dirty runs
```

Both committed grid runs are `dirty` and `--clean-only` would exclude them. **TODO: run needed** for a clean baseline suitable for citation.

<a id="referenzen"></a>

## References

**Source runs and reports (LokLM repository)**

- `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/` — Run A (retrieval-only,
  n=10): `summary.md`, `summary.json`, `ranking.md`, `dataset.json`, `env.json`,
  `configs/<name>/result.json`.
- `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/` — Run B (Qwen3-8B +
  judge, n=30): `summary.md`, `summary.json`, `ranking.md`, `dataset.json`,
  `env.json`, `configs/<name>/result.json`.
- `tests/evals/report/3-model-comparison-2026-05-20.md` — per-phase latency,
  cross-model cells, findings, production recommendations, caveats.
- `papers/_evidence/methodology.md` — shared methods (hardware, metrics, judge,
  chunker, provenance).
- `papers/_evidence/retrieval-grid.md` — Tables A/B and cross-model latency.
- `papers/_evidence/wikipedia-survival.md` — Table C, GPU timings and corpus construction.

**Harness code**

- `tests/evals/metrics.ts` — recall@k / recall_req@k / MRR / nDCG@k.
- `tests/evals/judge/Judge.ts` — three-dimensional judge, composite score.
- `tests/evals/pipeline/configs.ts` — configuration sources, grid, LLM pinning.
- `tests/evals/pipeline/Chunker.ts` — `FixedSizeChunker` (512/64).
- `tests/evals/runDir.ts` — run directory layout, environment/git/dataset provenance, sha256.
- `tests/evals/sweep.ts`, `tests/evals/run.ts`, `tests/evals/aggregate-paper.ts` —
  CLI entry points.

**External datasets and models (license)**

- EN-Wikipedia (`prop=extracts`) — **CC BY-SA 4.0**, corpus for the
  `wikipedia-survival` haystack.
- `bge-m3` — dense embedder (CPU by default in production).
- `bge-reranker-v2-m3` — cross-encoder reranker (opt-in in production).
- Qwen3-8B Instruct (Q4_K_M) — LLM under test in run B.
- Nemotron 3 Nano 30B-A3B — LLM-as-judge (XL profile, pinned).
- IBM Granite 3.3-8B Instruct, Mistral-Nemo-Instruct-2407 (12B) — comparison models
  (per-phase latency context, section 4.3).
