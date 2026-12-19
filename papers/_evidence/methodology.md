# Evidence — Methodology (shared across all LokLM eval papers)

All papers use this shared source for evaluation principles, hardware, metric definitions, judge protocol, chunking, run provenance and datasets. The material comes directly from code and actual run reports. Each figure identifies its source. None are invented.

---

<a id="1-eval-als-säule-philosophie"></a>

## 1. Evaluation alongside testing

See `tests/evals/README.md`.

- Evaluations **complement the test pyramid** (`unit/`, `integration/`, `tx/`, `e2e/`). They measure **probabilistic pipeline quality** by asking how well embedding, reranking and chunking locate the right passage for a question (`README.md` lines 3–6).
- Tests in `unit/integration/tx/e2e` make binary pass/fail assertions. **Evaluations compare configurations numerically (recall@k, MRR, nDCG). They score better or worse without “failing.”** See `README.md` lines 10–13.
- Separation addresses runtime (comparing embedders on 200 questions takes minutes, unsuitable for `pnpm test`) and reproducibility (generate and commit a dataset once for comparisons over weeks). See `README.md` lines 14–17.
- Two paths cover (a) retrieval/quality sweeps over configurations and (b) scaling evaluation (`build-library --size` → distractor documents → degradation curve). See `README.md` lines 37–52.
- **Denys owns testing** and independently manages generator implementation, pipeline bridges, dataset maintenance and pre-release comparisons (`README.md` lines 276–289).

---

<a id="2-hardware-dev-mess-box"></a>

## 2. Hardware (development and measurement machine)

See `tests/evals/runDir.ts` (`hardwareInfo()` automatically records CPU/RAM/OS/architecture in `env.json`) and actual `env.json` / report headers.

- **Intel(R) Core(TM) i9-9900K CPU @ 3.60GHz × 16, 31.9 GB RAM** from `report/runs/2026-05-20T19-46-39_45bf322_dirty/env.json` (`cpuCount: 16`, `totalRamGB: 31.9`) and `summary.md` line 5.
- **RTX 5090 (32 GB VRAM)** from `report/3-model-comparison-2026-05-20.md` line 3 and `papers/_evidence/wikipedia-survival.md` line 4.
- OS `win32`, release `10.0.26200`, architecture `x64`, Node `v22.15.1` (`env.json` lines 9–14).
- The caller supplies VRAM and GPU backend details (`runDir.ts` lines 60–65, `totalVramGB?` / `gpuBackend?`). `hardwareInfo()` itself logs only CPU/RAM/OS.
- Placement mirrors production defaults with **CPU embedding** and GPU reranking/generation (`3-model-comparison` line 16 “bge-m3 … **CPU** (mirrors prod default)”, `configs.ts` `EmbedderBridge({ placement: 'cpu' })`, `RerankerBridge({ placement:
'auto' })`). GPU runs **check correctness and quality**. Production CPU benchmarks require separate timing runs (`wikipedia-survival.md` lines 90–92).

---

<a id="3-metrik-definitionen-wörtlich-aus-testsevalsmetricsts"></a>

## 3. Metric definitions from `tests/evals/metrics.ts`

Two relevance settings appear in `metrics.ts` lines 1–18.

- **Single relevant** (`recallAtK`, `mrr`, `ndcgAtK`). Each query has exactly one ground-truth `chunkId` for classical factual metrics.
- **Multi-relevant** (`recallRequiredAtK`). Each broad/summary query has a set of chunks that should all be covered. **This reduces exactly to recall@K when |required|=1.**

Exact implementations

| Metric           | Definition from `metrics.ts`                                                                                                        | Formula in code                                                                                     |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| **recall@k**     | Fraction of queries with the correct answer among the first k results (single relevant, lines 13–14)                                | `hits / results.length`, hit if `chunkIds.slice(0,k).includes(expected)` (lines 30–37)              |
| **recall_req@k** | Mean fraction of required chunks in the first k (multi-relevant, lines 15–16). If `required` is missing, use `[expected]` (line 72) | `Σ (\|required ∩ topK\| / \|required\|) / N` (lines 68–82)                                          |
| **MRR**          | Mean reciprocal rank, averaging 1/rank over queries (line 17)                                                                       | `Σ (1/rank) / N`, `rank = indexOf(expected)+1` (lines 39–47)                                        |
| **nDCG@k**       | Normalized discounted cumulative gain at k (line 18)                                                                                | `Σ (1/log2(rank+1)) / N`, ideal DCG for one relevant result is always `1/log2(2) = 1` (lines 49–58) |

The recall_req@k example in `metrics.ts` line 67 gives `required=[A,B,C,D] , top-K=[A,X,C,Y,B] → |{A,C,B}|/4 = 0.75`.

The reporting schema (`EvalReport`, `metrics.ts` lines 84–112) lists `recallAt1`, `recallAt5`, `recallAt10`, `recallRequiredAt5`, `recallRequiredAt10`, `recallRequiredAt12`, `mrr`, `ndcgAt10` and `numQueries` per configuration.

---

<a id="4-llm-as-judge-3-dimensionen--composite"></a>

## 4. LLM-as-Judge (3 dimensions and composite)

See `tests/evals/judge/Judge.ts` and `tests/evals/README.md` lines 189–221.

- **Protocol.** A stronger model (local XL profile or Anthropic API) receives question, gold chunk and generated answer and returns a 0..1 score. A strict format (`correctness:`/`groundedness:`/`helpfulness:`/`reason:` on separate lines) enables robust per-line regex parsing in place of JSON (`Judge.ts` lines 1–17, 178–207).
- **Default judge Nemotron 3 Nano 30B-A3B** (local XL profile) is pinned deterministically and loaded only on pass 2 (`README.md` lines 189–191, `3-model-comparison` lines 6 and 18 “~18 GB VRAM”). Pinning the tested LLM separately to `'full'` = Qwen3-8B avoids self-bias (`configs.ts` lines 77–82, 144–146, 183–191).

The prompt uses 0–10 scales normalized to 0..1 for three dimensions (`Judge.ts` lines 9–13, 194–198).

- **Correctness** — Does the answer match the gold reference? Broad/summary questions use **coverage** of required points (`Judge.ts` lines 144–146).
- **Groundedness** — Does it rely on supplied chunks or hallucinate?
- **Helpfulness** — Is it clear, direct and concise?

`score = (c + g + h) / 3` (mean of three, 0..1, `Judge.ts` lines 199–206). Parsing errors return `parsed: false` and skip the record so one formatting error cannot skew the mean (`Judge.ts` lines 47–49, 184–193). Scores are clamped to 0..10 before normalization (`Judge.ts` lines 216–217).

Two prompt modes depend on `intent` (`Judge.ts` lines 73–171), `focused` (single ground truth) and `broad`/`summary` (coverage). Identical output formats keep parsing and composite scoring unchanged.

### Composite score

Directly from `README.md` lines 199–201 and `Judge.ts` lines 226–255

```
composite = 2 × judge.score + 1 × recall@5 − 0.5 × (TTFT_p50_ms / 1000)
```

Default weights (`Judge.ts` lines 226–254) prioritize quality (judge ×2), use recall@5 ×1 as fallback without a judge and penalize TTFT linearly in seconds (×0.5, maximum penalty −1 at 2 s TTFT). Higher is better, with NaN handling (missing values = 0). `ranking.md` sorts configurations by score to favor shortest TTFT at acceptable quality. Override weights via `CompositeWeights` (`Judge.ts` lines 235–239).

---

## 5. Chunker — fixed-512-64

See `tests/evals/pipeline/Chunker.ts` + `configs.ts`.

- `FixedSizeChunker` (`Chunker.ts` lines 20–38) is the simplest implementation, using fixed-size overlapping windows with `step = size − overlap`. It throws when `size <= overlap`, skips blank/whitespace slices and assigns IDs in format `${docId}::${i}`.
- **Canonical default `fixed-512-64`** (512-character windows, overlap 64) appears in every production configuration in `configs.ts`, namely `sweepConfigs`, `gridConfigs`, `adaptiveTopKConfigs`, `answerConfigs` and `matrixConfigs` (lines 73, 141, 193, 259, 308). Real datasets also use this chunker (`focused-260q`, `handcrafted-adaptive-topk` and `wikipedia-survival` specify `"chunker": "fixed-512-64"`).
- The description of `size` translates as “approximate tokens per chunk (simplified here as a character window)” (`Chunker.ts` line 9). The window spans 512 **characters**.
- Additional candidates in `configs.ts` are commented out, `fixed-256-32` and `fixed-1024-128` (lines 234–236, 341–343), available for ablation.

---

<a id="6-pipeline-configs"></a>

## 6. Pipeline configurations

See `tests/evals/pipeline/configs.ts`.

`PipelineConfig` bundles chunker, embedder, reranker, `topKToRerank` (default 20), `topKToLLM` (default 5) and optional LLM bridge (`null` means retrieval only). See `configs.ts` lines 18–32. There are four or more configuration sources.

| Function                | Purpose                                         | Exact defaults                                                                                            |
| ----------------------- | ----------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| `defaultConfigs()`      | Fake stubs, no LLM load, CI smoke test          | `fake-256-noop`, `fake-512-noop`, `FakeEmbedder(64)`, `NoopReranker` (lines 38–53)                        |
| `sweepConfigs()`        | Real bridges and end-to-end TTFT                | CPU embedder, auto reranker, LLM `profile:'full'`, 4 configurations k5/k8 × rerank 0/10/20 (lines 67–122) |
| `adaptiveTopKConfigs()` | Measure heuristic focused=3/broad=8/summary=12  | 3 points k3/k8/k12, all rr20 (lines 135–162)                                                              |
| `gridConfigs()`         | Cartesian rerank × k for `--iterations N`       | rerank {0,3,5,10} × k {2,3,5} = 12 points (lines 174–241)                                                 |
| `answerConfigs()`       | Answer pack with fixed retrieval to isolate LLM | bge-m3 + bge-reranker, rr20→top5, `llm:null` (lines 254–273)                                              |
| `matrixConfigs()`       | Embedder×chunker×reranker with fixed LLM        | Default 2 configurations (skip vs bge-reranker), bge-m3, 512/64 (lines 290–355)                           |

- **Pin the LLM to `'full'` (Qwen3-8B), never `'auto'`**. Otherwise `resolveLlmPath` would load the XL judge (Nemotron 30B-A3B) as the tested model, causing self-bias and VRAM pressure (`configs.ts` lines 77–82, 144–146, 183–191, 286–288).
- **Cache pitfall.** The label/name contributes to embedding cache key `${embedder.name}::${chunker.name}::${corpus.length}`. Two embedders with the same label silently share embeddings (`configs.ts` lines 301–305, 322–324).
- Bridges are expensive (~10–60 s LLM load). Configurations reuse a single `LlmBridge` instance and deduplicate warm() by instance identity (`README.md` lines 175–179).

<a id="ttft-phasen-6-aus-phasedtimerperfts-readmemd-z-144157"></a>

### Six TTFT phases (from `PhasedTimer`/perf.ts, `README.md` lines 144–157)

`ttftMs = sum(queryEmbed, retrieve, rerank, promptAssemble, prefill, firstDecode)` includes `queryEmbed` (CPU embedding ~50–100 ms), `retrieve` (BM25+dense+sort, <5 ms), `rerank` (cross-encoder, 0 when `topKToRerank=0`, CPU 0.5–2 s), `promptAssemble` (trivial), `prefill` (LLM prompt processing until first onChunk, **dominates TTFT and is expensive on CPU**) and `firstDecode` (reserved, currently 0). `fullResponseMs` measures wall time until `ask()` resolves.

---

<a id="7-run-dir--provenienz-konvention"></a>

## 7. Run directory and provenance conventions

See `tests/evals/runDir.ts` and `README.md` lines 127–142.

Layout per sweep (`runDir.ts` lines 10–22, `README.md` lines 129–139)

```
report/runs/<stamp>_<git-sha>[_dirty]/
  env.json            CPU / RAM / OS / git / node / masked environment flags
  dataset.json        path + SHA-256 hash of the dataset used
  summary.md / .json  comparison of all configurations (Markdown and machine-readable)
  ranking.md          configurations sorted by composite
  configs/<name>/
    result.json       aggregate statistics (recall, MRR, phased TTFT)
    per-question.jsonl one line per question (skipped due to size)
    resource-samples.jsonl  rss/vram/cpu/heap, every 250 ms
```

- **Directories are never overwritten.** The Git SHA and `_dirty` flag prevent mistaking a dirty run for a clean baseline (`README.md` lines 141–142, `runDir.ts` lines 22, 136–138).
- `gitInfo()` (`runDir.ts` lines 32–52) records shortSha, branch and dirty (via `git diff --quiet` and `--cached`). Errors yield `'unknown'` (safe for detached repositories).
- Stamp format `2026-05-20T15-30-12` uses ISO without milliseconds, `:`/`.`→`-` (`runDir.ts` lines 130–133).
- `dataset.json` carries **SHA-256** (first 16 hex digits, `hashBytes` `runDir.ts` lines 126–128) for comparison over time, plus generator, generatedAt, numQuestions, numChunks and optional library (`runDir.ts` lines 114–124).
- Environment flags are masked. Only 6-character API key/token prefixes are logged (`runDir.ts` lines 88–104, relevant keys `LLAMA_GPU`, `LOKLM_LLM_CONTEXT_SIZE`, `LOKLM_EMBEDDER_PATH`, `LOKLM_RERANKER_PATH`, `OLLAMA_HOST`, `ANTHROPIC_API_KEY`).
- `aggregate-paper.ts` (`evals:paper`) collects all run directories into one flat row per dataset × configuration with provenance (git-sha, dirty, CPU, RAM, dataset-sha256). `--clean-only` excludes dirty runs (`README.md` lines 253–262).

---

<a id="8-datensatz-übersicht--lizenzen"></a>

## 8. Datasets and licenses

See dataset headers (`tests/evals/data/datasets/*.json`), counts verified by JSON parsing and `wikipedia-survival.md`.

| Dataset (file)                                         | Questions | Chunks | Generator                                                              | License / source                                                                                                                                                                                                                         |
| ------------------------------------------------------ | --------: | -----: | ---------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `xquad-de-300q-2026-05-24T17-05-53.json`               |       300 |    240 | `xquad-de-subset` (chunker `xquad-passage`)                            | **CC BY-SA 4.0**, XQuAD DE subset, raw `google-deepmind/xquad`, cite Artetxe et al. 2020, arXiv:1910.11856 (header lines 2–9). Subsample limit 300, seed 42, from 1190 available (lines 10–14)                                           |
| `focused-260q-2026-05-24T16-59-04.json`                |       260 |     52 | `salvage-focused:agent-batch:claude-opus-4-7` (chunker `fixed-512-64`) | Recovered from `agent-batch-claude-opus-4-7-…`, all 260 tagged `intent=focused`, `requiredChunkIds=[chunkId]`, assuming 5 questions/chunk = single relevant (header lines 2–6)                                                           |
| `agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json` |       260 |     52 | `agent-batch:claude-opus-4-7`                                          | Source batch for focused-260q, hash `43207410dc46debe` (`3-model-comparison` line 5, `summary.md` line 7)                                                                                                                                |
| `handcrafted-adaptive-topk-2026-05-21T18-46-35.json`   |        25 |    109 | `manual-handcrafted:adaptive-topk-eval` (chunker `fixed-512-64`)       | Handwritten with intent and requiredChunkIds for broad/summary test (header lines 2–4)                                                                                                                                                   |
| `wikipedia-survival-1255q-2026-06-13T11-42-44.json`    |      1255 |   2939 | `wikipedia-survival:agent-verified` (chunker `fixed-512-64`)           | **CC BY-SA 4.0**, English Wikipedia `prop=extracts`, fetched 2026-06-13 (header lines 2–11). 5 topics with 10 articles each, 1322 generated → 1255 retained (~5% rejected), adversarially verified (`wikipedia-survival.md` lines 13–35) |

For reproducibility, **generate and commit datasets once**. Regenerate only when sample documents or generator prompts change (`README.md` lines 16–17, 285–286). Synthetic data providers include Ollama (local default) and Anthropic (`ANTHROPIC_API_KEY`, higher-quality gold standards) (`README.md` lines 90–101).

---

<a id="9-ergebnis-tabellen-reale-zahlen"></a>

## 9. Results from actual runs

> All figures come directly from committed run reports. We skipped per-question.jsonl due to size, reading only summary.md / ranking.md / result.json / \*-comparison.md.

<a id="tabelle-a--grid-sweep-qwen3-8b-focused-dataset-n30config"></a>

### Table A — Qwen3-8B grid sweep (focused dataset, n=30/configuration)

See `report/runs/2026-05-20T19-46-39_45bf322_dirty/summary.md`, `ranking.md` and `env.json`. Git `45bf322` (dirty), i9-9900K ×16 / 31.9 GB. Dataset `agent-batch-claude-opus-4-7-…`, hash `43207410dc46debe`, 260 questions / 52 chunks. Composite = 2·judge + recall@5 − 0.5·TTFT_sec.

| Config       |   n |   r@5 |  r@10 |   MRR | judge | TTFT p50 (ms) | TTFT p95 | FullResp p50 | composite |
| ------------ | --: | ----: | ----: | ----: | ----: | ------------: | -------: | -----------: | --------: |
| grid_k3_rr0  |  30 | 0.700 | 0.700 | 0.589 | 0.923 |           606 |     1489 |          809 | **2.243** |
| grid_k5_rr0  |  30 | 0.700 | 0.700 | 0.589 | 0.923 |           640 |      828 |          920 |     2.227 |
| grid_k2_rr5  |  30 | 0.700 | 0.700 | 0.700 | 0.922 |           648 |      759 |          786 |     2.221 |
| grid_k2_rr3  |  30 | 0.700 | 0.700 | 0.700 | 0.893 |           610 |      957 |          810 |     2.182 |
| grid_k3_rr10 |  30 | 0.733 | 0.733 | 0.683 | 0.906 |           743 |     1073 |          819 |     2.173 |
| grid_k5_rr5  |  30 | 0.700 | 0.700 | 0.700 | 0.912 |           722 |      860 |          906 |     2.163 |
| grid_k2_rr10 |  30 | 0.733 | 0.733 | 0.683 | 0.892 |           709 |      882 |          806 |     2.163 |
| grid_k3_rr3  |  30 | 0.700 | 0.700 | 0.700 | 0.888 |           628 |      785 |          777 |     2.162 |
| grid_k5_rr3  |  30 | 0.700 | 0.700 | 0.700 | 0.888 |           645 |      806 |          804 |     2.153 |
| grid_k5_rr10 |  30 | 0.733 | 0.733 | 0.683 | 0.887 |           787 |      970 |          866 |     2.113 |
| grid_k3_rr5  |  30 | 0.700 | 0.700 | 0.700 | 0.860 |           679 |      854 |          821 |     2.081 |
| grid_k2_rr0  |  30 | 0.633 | 0.633 | 0.567 | 0.831 |           581 |     2396 |          862 |     2.005 |

The report identifies `grid_k3_rr0` as winner (composite 2.243). Quality peaks at k=3 and disabling reranking usually helps here.

<a id="tabelle-b--3-modell-vergleich-qwen3-8b-vs-granite-33-8b-vs-mistral-nemo-12b"></a>

### Table B — three-model comparison (Qwen3-8B vs Granite-3.3-8B vs Mistral-Nemo-12B)

See `report/3-model-comparison-2026-05-20.md`. n=30 questions/configuration, top 3 configurations/model, pinned Nemotron 3 Nano 30B-A3B judge. Composite ranks combine all cells (lines 34–44).

| Rank | Model        | Config      | Composite | recall@5 | judge | corr | ground | help | TTFT p50 |
| ---: | ------------ | ----------- | --------: | -------: | ----: | ---: | -----: | ---: | -------: |
|    1 | Qwen3-8B     | grid_k3_rr0 |     2.243 |    0.700 | 0.923 | 0.95 |   0.96 | 0.86 |   606 ms |
|    2 | Qwen3-8B     | grid_k5_rr0 |     2.227 |    0.700 | 0.923 | 0.95 |   0.97 | 0.85 |   640 ms |
|    3 | Qwen3-8B     | grid_k2_rr5 |     2.221 |    0.700 | 0.922 | 0.95 |   0.97 | 0.85 |   648 ms |
|    4 | Mistral-Nemo | grid_k3_rr0 |     2.215 |    0.700 | 0.916 | 0.94 |   0.96 | 0.84 |   632 ms |
|    5 | Granite      | grid_k2_rr5 |     2.205 |    0.700 | 0.911 | 0.92 |   0.97 | 0.85 |   634 ms |
|    6 | Granite      | grid_k3_rr0 |     2.200 |    0.700 | 0.909 | 0.93 |   0.94 | 0.85 |   635 ms |
|    7 | Mistral-Nemo | grid_k5_rr0 |     2.187 |    0.700 | 0.912 | 0.94 |   0.96 | 0.84 |   674 ms |
|    8 | Granite      | grid_k5_rr0 |     2.180 |    0.700 | 0.913 | 0.94 |   0.96 | 0.84 |   693 ms |
|    9 | Mistral-Nemo | grid_k2_rr5 |     2.149 |    0.700 | 0.889 | 0.91 |   0.93 | 0.82 |   657 ms |

Model footprints (Q4_K_M, GPU/CUDA, `3-model-comparison` lines 11–18) are Qwen3-8B ~5 GB VRAM + ~6 GB RSS, Granite 3.3-8B ~5 GB VRAM + ~5.7 GB RSS, Mistral-Nemo-12B ~7.5 GB VRAM + ~8.2 GB RSS, bge-m3 CPU embedder ~440 MB, bge-reranker-v2-m3 GPU reranker ~440 MB VRAM and Nemotron 30B-A3B judge ~18 GB VRAM (pass 2 only).

Lines 60–67 show Qwen3-8B winning all 3 configurations (small but consistent judge margin 0.007–0.033). Larger Mistral-Nemo-12B trails the 8B incumbent. Granite is most robust (0.909/0.913/0.911). GPU TTFT spans only 606–693 ms across models.

<a id="tabelle-c--wikipedia-survival-retrieval-n1255-voller-2939-chunk-haystack"></a>

### Table C — Wikipedia survival retrieval (n=1255, full 2939-chunk haystack)

See `papers/_evidence/wikipedia-survival.md` lines 59–69. GPU placement, bge-m3 (Q4_K_M), bge-reranker-v2-m3 (pool=50 dense candidates), one relevant result.

| Metric    | dense (bge-m3, no reranking) | dense + rerank (bge-reranker-v2-m3) |
| --------- | ---------------------------: | ----------------------------------: |
| recall@1  |                        0.552 |                           **0.844** |
| recall@5  |                        0.714 |                           **0.894** |
| recall@10 |                        0.758 |                           **0.894** |
| MRR       |                        0.623 |                           **0.867** |
| nDCG@10   |                        0.656 |                           **0.874** |

Validation on 250 stride-sampled questions (dense without reranking) agrees with the full run at recall@1 0.544, recall@5 0.688, recall@10 0.744, MRR 0.615 and nDCG@10 0.646 (`wikipedia-survival.md` lines 67–69).

GPU timings (lines 85–88) include 3.6 s warm-up, **48.7 s** embedding 2939 chunks and **1052 s (~17.5 min, serial)** querying and reranking 1255 questions. CPU bge-m3 takes ≈ 1.5 s/chunk, exceeding 70 min for 2939 chunks (thermal throttling). `EmbedderBridge.embedBatch` embeds serially because node-llama-cpp lacks a batch API.

---

<a id="10-kern-befunde-methodisch-übergreifend"></a>

## 10. Findings across methods

1. **Incumbent Qwen3-8B (full profile) wins** the grid and three-model comparison. XL adds no quality and costs 18 GB to load (`3-model-comparison` findings and production recommendations, lines 60–77).
2. **k=3 maximizes quality** on all 3 models. Production adopted the `QAService.DEFAULT_TOP_K` change from 8 → 3 (`3-model-comparison` line 73).
3. **Reranking helps inconsistently** on clean presorted evaluation pools. At k=2, rr=5 prevents recall collapse. At k≥3 it tends to hurt. Reranking likely helps on noisier production fusion (BM25+dense) and remains opt-in (`3-model-comparison` finding 6 and recommendations).
4. **Reranking raises recall@1 from 0.552 → 0.844 (+0.292) on a large realistic haystack**. Recall@5 = recall@10 = 0.894 marks the dense top-50 ceiling (`wikipedia-survival.md` lines 72–78).
5. **GPU TTFT varies little** (606–693 ms). CPU embedding and prefill would vary much more (`3-model-comparison` finding 4).

---

<a id="11-caveats--limitationen"></a>

## 11. Caveats and limitations

- **Small model/grid samples.** With n=30 questions/configuration, margins (~0.01–0.03) barely exceed statistical noise. Repeat close rankings at n=100 before final decisions (`3-model-comparison` caveats, line 81).
- **Production RAG bypassed.** Evaluation skips BM25+dense fusion, multi-query expansion, title boost, short-chunk penalty, recency, document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC. It isolates embedding, reranking and generation on prepared chunks. Production TTFT of ~60 s needs separate debugging (likely automatic XL selection, cold load and multi-query) (`3-model-comparison` caveats, lines 82–83).
- **GPU runs check quality and correctness.** Representative production CPU timings require separate `evals:sweep --no-llm` runs (`wikipedia-survival.md` lines 90–92).
- **CPU reranking untested.** Its estimated 1–2 s cost favors rerank=off for CPU-only users (`3-model-comparison` caveats, line 85).
- **Self-bias prevention.** Keep the tested LLM separate from the XL judge (pin to `'full'`) to prevent self-evaluation bias (`configs.ts` lines 77–82, 183–191).
- **Chunk `size` counts characters** in the evaluation chunker (`Chunker.ts` line 9). Account for this when estimating tokens.
- **Predominantly German datasets.** Mistral-Nemo’s claimed German advantage fails to appear. Nemotron may miss nuances or the dataset may be too small (`3-model-comparison` caveats, line 84).
- **Evaluation status.** The scaffold and A/B/C automation (matrix/datasets/paper) are in place and unit-tested. Further embedder/chunker candidates are commented out. Coordinate with the RAG/embedding owner before enabling them (`README.md` lines 264–274, `configs.ts` lines 329–344).
- **Single-relevant artifact.** Wikipedia misses (~11%) are genuinely difficult because adjacent overlapping 512-character chunks share answer text and compete with the gold chunk (`wikipedia-survival.md` lines 79–81).

---

<a id="quell-dateien-referenz"></a>

## Source files

- `tests/evals/README.md` — principles, workflow, scripts, TTFT phases and composite formula
- `tests/evals/metrics.ts` — recall@k / recall_req@k / MRR / nDCG@k definitions and code
- `tests/evals/judge/Judge.ts` — three-dimensional judge, prompts, parsing and compositeScore
- `tests/evals/pipeline/configs.ts` — all configuration sources, LLM pinning and cache pitfall
- `tests/evals/pipeline/Chunker.ts` — FixedSizeChunker (512/64)
- `tests/evals/runDir.ts` — run directory layout, environment/git/dataset provenance and SHA-256
- `tests/evals/data/datasets/*.json` — dataset headers (license, generator, counts)
- `tests/evals/report/3-model-comparison-2026-05-20.md` — table B and findings
- `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/{summary.md,ranking.md,env.json}` — table A
- `papers/_evidence/wikipedia-survival.md` — table C and GPU timings
