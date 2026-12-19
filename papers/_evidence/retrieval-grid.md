# Evidence — Retrieval-Grid

Domain `retrieval-grid`. All figures come directly from LokLM evaluation artifacts. Each table or figure identifies its source. No values are invented, estimated or recomputed. Where reports round values and JSON retains full precision, both are labeled and shown.

<a id="was-getestet-wurde"></a>

## What was tested

The retrieval grid fixes **BGE-M3** and **bge-reranker-v2-m3**, varying `topK` (chunks passed to the LLM) × `rerank-pool` (candidates retrieved before reranking). Does cross-encoder reranking help on a clean cosine pool, and which `topK` maximizes quality at lowest TTFT?

Two runs cover this domain.

- **Run A** (`2026-05-20T18-31-49_9498853_dirty`) disables LLM/judge (`llmEnabled` off, judge column `-`). It measures retrieval alone (recall/MRR/nDCG) and phase latency, n=10 questions/configuration, with wider pools (rr0/10/20/40) and higher k (k3/k5/k8).
- **Run B** (`2026-05-20T19-46-39_45bf322_dirty`) includes an LLM (Qwen3-8B) and judge (Nemotron 3 Nano 30B-A3B), n=30 questions/configuration, with narrower pools (rr0/3/5/10) and lower k (k2/k3/k5). This supplies the Qwen3-8B figures for the three-model comparison.

See `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/summary.md` (header and `judge` column `-`), `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/summary.md` (header) and `tests/evals/report/3-model-comparison-2026-05-20.md` (Setup, Source Runs).

<a id="methodik"></a>

## Methods

- **Composite score** for ranking is `judge*2 + recall@5 - ttft_sec*0.5`, higher is better. In run A `judge` is empty (`-`), effectively reducing the composite to `recall@5 - ttft_sec*0.5`. See both `ranking.md` headers and `3-model-comparison-2026-05-20.md` (line 6, “Composite = 2·judge + recall@5 − 0.5·TTFT_sec”).
- **Judge.** Nemotron 3 Nano 30B-A3B runs on GPU, deterministically pinned and loaded only on pass 2 (~18 GB VRAM). Subscores cover correctness, groundedness and helpfulness. See `3-model-comparison-2026-05-20.md` (setup table line 18, line 6).
- **Embedder.** BGE-M3 on **CPU** (production default), ~440 MB. **Reranker.** bge-reranker-v2-m3 on GPU (auto), ~440 MB VRAM. See `3-model-comparison-2026-05-20.md` (setup table lines 16–17).
- **Run B model under test.** Qwen3-8B Instruct on GPU (CUDA), Q4_K_M, ~5 GB VRAM. See `3-model-comparison-2026-05-20.md` (setup table line 13, source runs line 89).
- **Hardware.** Intel Core i9-9900K @ 3.60GHz × 16, 31.9 GB RAM (+ RTX 5090, 32 GB VRAM per comparison report), win32 release 10.0.26200, Node v22.15.1. See both `summary.md` (line 5), `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/env.json` and `3-model-comparison-2026-05-20.md` (line 3).
- **Naming.** In `grid_k<topK>_rr<pool>`, `k` counts chunks passed to the LLM and `rr` gives reranking depth (`rr0` disables reranking). Only these vary. Embedding and reranking models stay fixed. See configuration directory names in `.../configs/` for both runs and the summary tables.

<a id="datensatz--provenienz"></a>

## Dataset and provenance

Both runs share the same dataset.

| Field        | Value                                                  | Source                                                    |
| ------------ | ------------------------------------------------------ | --------------------------------------------------------- |
| path         | `agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json` | run `dataset.json` (path)                                 |
| sha256       | `43207410dc46debe`                                     | run `dataset.json` (sha256) / `summary.md` (Dataset-hash) |
| generator    | `agent-batch:claude-opus-4-7`                          | run `dataset.json` (generator)                            |
| generatedAt  | `2026-05-17T20:43:09.742Z`                             | run `dataset.json` (generatedAt)                          |
| numQuestions | 260                                                    | `dataset.json` / `summary.md` (line 7)                    |
| numChunks    | 52                                                     | `dataset.json` / `summary.md` (line 7)                    |
| library      | null                                                   | `dataset.json` (library)                                  |

See `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/dataset.json` and both `summary.md` (lines 6–7).

Of 260 questions, each configuration uses a sample of **n=10** in run A and **n=30** in run B (see `n` column in the summary tables or `numQueries` in `result.json`).

---

<a id="ergebnis-tabelle-1--lauf-a-reines-retrieval-kein-llmjudge-n10"></a>

## Table 1 — run A, retrieval only (no LLM/judge), n=10

Directly from “Quality + TTFT”. `judge` = `-` (LLM off). Latencies including rerank/retr in ms, rss-max in MiB. Composite without judge = `recall@5 - ttft_sec*0.5`.

| Config       |   n |   r@5 |  r@10 |   MRR | TTFT p50 | TTFT p95 | FullResp p50 |  qEmb | retr | rerank | prefill | rss-max MiB | cpu% | free VRAM min GB | composite |
| ------------ | --: | ----: | ----: | ----: | -------: | -------: | -----------: | ----: | ---: | -----: | ------: | ----------: | ---: | ---------------: | --------: |
| grid_k3_rr0  |  10 | 0.800 | 0.800 | 0.633 |      667 |     7419 |          953 | 461.6 |  0.4 |    0.0 |     954 |        5952 |   99 |             21.6 |     0.467 |
| grid_k5_rr0  |  10 | 0.800 | 0.800 | 0.633 |      634 |      831 |          935 | 443.0 |  0.3 |    0.0 |     194 |        5872 |   88 |             21.6 |     0.483 |
| grid_k8_rr0  |  10 | 0.800 | 0.800 | 0.633 |      735 |      832 |          959 | 435.7 |  0.3 |    0.0 |     264 |        5881 |   86 |             21.6 |     0.432 |
| grid_k3_rr10 |  10 | 0.900 | 0.900 | 0.800 |      792 |     2313 |          837 | 434.1 |  0.2 |  211.9 |     253 |        6838 |   89 |             21.3 |     0.504 |
| grid_k5_rr10 |  10 | 0.900 | 0.900 | 0.800 |      790 |      956 |          896 | 437.7 |  0.3 |  158.0 |     179 |        6515 |   88 |             21.3 |     0.505 |
| grid_k8_rr10 |  10 | 0.900 | 0.900 | 0.800 |      869 |      996 |          961 | 434.5 |  0.2 |  156.8 |     252 |        6463 |   85 |             21.3 |     0.465 |
| grid_k3_rr20 |  10 | 0.800 | 0.800 | 0.700 |      963 |     1059 |          818 | 446.6 |  0.3 |  330.4 |     136 |        6864 |   88 |             21.3 |     0.318 |
| grid_k5_rr20 |  10 | 0.900 | 0.900 | 0.725 |      950 |     1079 |          895 | 430.1 |  0.2 |  311.8 |     183 |        6542 |   85 |             21.3 |     0.425 |
| grid_k8_rr20 |  10 | 0.900 | 0.900 | 0.725 |     1033 |     1174 |          977 | 431.1 |  0.2 |  312.9 |     263 |        6589 |   83 |             21.3 |     0.384 |
| grid_k3_rr40 |  10 | 0.800 | 0.800 | 0.700 |     1216 |     1363 |          817 | 441.2 |  0.2 |  628.1 |     139 |        6725 |   88 |             21.3 |     0.192 |

See `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/summary.md`
(lines 14-23, "Quality + TTFT").

<a id="tabelle-1b--lauf-a-zusätzliche-retrieval-metriken-aus-summaryjson-volle-präzision"></a>

### Table 1b — run A, additional retrieval metrics from summary.json (full precision)

Only `summary.json` includes r@1 and nDCG@10, omitted in summary.md. We reproduce them from JSON (MRR/nDCG to 4 decimal places).

| Config       | r@1 | r@5 | r@10 |    MRR | nDCG@10 |
| ------------ | --: | --: | ---: | -----: | ------: |
| grid_k3_rr0  | 0.5 | 0.8 |  0.8 | 0.6333 |  0.6762 |
| grid_k5_rr0  | 0.5 | 0.8 |  0.8 | 0.6333 |  0.6762 |
| grid_k8_rr0  | 0.5 | 0.8 |  0.8 | 0.6333 |  0.6762 |
| grid_k3_rr10 | 0.7 | 0.9 |  0.9 | 0.8000 |  0.8262 |
| grid_k5_rr10 | 0.7 | 0.9 |  0.9 | 0.8000 |  0.8262 |
| grid_k8_rr10 | 0.7 | 0.9 |  0.9 | 0.8000 |  0.8262 |
| grid_k3_rr20 | 0.6 | 0.8 |  0.8 | 0.7000 |  0.7262 |
| grid_k5_rr20 | 0.6 | 0.9 |  0.9 | 0.7250 |  0.7693 |
| grid_k8_rr20 | 0.6 | 0.9 |  0.9 | 0.7250 |  0.7693 |
| grid_k3_rr40 | 0.6 | 0.8 |  0.8 | 0.7000 |  0.7262 |

See `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/summary.json`
(`results[].recallAt1/recallAt5/recallAt10/mrr/ndcgAt10`).

<a id="tabelle-1c--lauf-a-ranking-nach-composite"></a>

### Table 1c — run A, ranking by composite

| Rank | Config       | Composite | recall@5 | judge | TTFT p50 (ms) | FullResp p50 (ms) |
| ---: | ------------ | --------: | -------: | ----: | ------------: | ----------------: |
|    1 | grid_k5_rr10 |     0.505 |    0.900 |     - |           790 |               896 |
|    2 | grid_k3_rr10 |     0.504 |    0.900 |     - |           792 |               837 |
|    3 | grid_k5_rr0  |     0.483 |    0.800 |     - |           634 |               935 |
|    4 | grid_k3_rr0  |     0.467 |    0.800 |     - |           667 |               953 |
|    5 | grid_k8_rr10 |     0.465 |    0.900 |     - |           869 |               961 |
|    6 | grid_k8_rr0  |     0.432 |    0.800 |     - |           735 |               959 |
|    7 | grid_k5_rr20 |     0.425 |    0.900 |     - |           950 |               895 |
|    8 | grid_k8_rr20 |     0.384 |    0.900 |     - |          1033 |               977 |
|    9 | grid_k3_rr20 |     0.318 |    0.800 |     - |           963 |               818 |
|   10 | grid_k3_rr40 |     0.192 |    0.800 |     - |          1216 |               817 |

See `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/ranking.md`
(lines 9-18).

---

<a id="ergebnis-tabelle-2--lauf-b-retrieval--llm-qwen3-8b--judge-n30"></a>

## Table 2 — run B, retrieval + LLM (Qwen3-8B) + judge, n=30

Directly from “Quality + TTFT”. Here `judge` is populated. Latencies in ms.

| Config       |   n |   r@5 |  r@10 |   MRR | judge | TTFT p50 | TTFT p95 | FullResp p50 |  qEmb | retr | rerank | prefill | rss-max MiB | cpu% | free VRAM min GB | composite |
| ------------ | --: | ----: | ----: | ----: | ----: | -------: | -------: | -----------: | ----: | ---: | -----: | ------: | ----------: | ---: | ---------------: | --------: |
| grid_k2_rr0  |  30 | 0.633 | 0.633 | 0.567 | 0.831 |      581 |     2396 |          862 | 506.5 |  0.3 |    0.0 |     690 |        5973 |   99 |             19.2 |     2.005 |
| grid_k3_rr0  |  30 | 0.700 | 0.700 | 0.589 | 0.923 |      606 |     1489 |          809 | 502.7 |  0.3 |    0.0 |     190 |        5849 |   91 |             25.2 |     2.243 |
| grid_k5_rr0  |  30 | 0.700 | 0.700 | 0.589 | 0.923 |      640 |      828 |          920 | 513.6 |  0.3 |    0.0 |     138 |        5865 |   90 |             25.2 |     2.227 |
| grid_k2_rr3  |  30 | 0.700 | 0.700 | 0.700 | 0.893 |      610 |      957 |          810 | 510.7 |  0.3 |  109.7 |      54 |        6745 |   93 |             25.0 |     2.182 |
| grid_k3_rr3  |  30 | 0.700 | 0.700 | 0.700 | 0.888 |      628 |      785 |          777 | 510.1 |  0.3 |   47.7 |      77 |        6454 |   90 |             25.0 |     2.162 |
| grid_k5_rr3  |  30 | 0.700 | 0.700 | 0.700 | 0.888 |      645 |      806 |          804 | 512.0 |  0.3 |   48.6 |      78 |        6473 |   90 |             25.0 |     2.153 |
| grid_k2_rr5  |  30 | 0.700 | 0.700 | 0.700 | 0.922 |      648 |      759 |          786 | 512.8 |  0.3 |   79.1 |      54 |        6644 |   90 |             25.0 |     2.221 |
| grid_k3_rr5  |  30 | 0.700 | 0.700 | 0.700 | 0.860 |      679 |      854 |          821 | 512.6 |  0.3 |   81.5 |      78 |        6516 |   90 |             25.0 |     2.081 |
| grid_k5_rr5  |  30 | 0.700 | 0.700 | 0.700 | 0.912 |      722 |      860 |          906 | 512.0 |  0.3 |   79.2 |     126 |        6519 |   88 |             25.0 |     2.163 |
| grid_k2_rr10 |  30 | 0.733 | 0.733 | 0.683 | 0.892 |      709 |      882 |          806 | 506.9 |  0.3 |  159.8 |      57 |        6722 |   90 |             25.0 |     2.163 |
| grid_k3_rr10 |  30 | 0.733 | 0.733 | 0.683 | 0.906 |      743 |     1073 |          819 | 515.0 |  0.3 |  158.9 |     123 |        6590 |   90 |             25.0 |     2.173 |
| grid_k5_rr10 |  30 | 0.733 | 0.733 | 0.683 | 0.887 |      787 |      970 |          866 | 518.1 |  0.3 |  157.9 |     132 |        6606 |   88 |             25.0 |     2.113 |

See `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/summary.md`
(lines 14-25, "Quality + TTFT").

<a id="tabelle-2b--lauf-b-r1--ndcg10--judge-sub-scores-aus-summaryjson-volle-präzision"></a>

### Table 2b — run B, r@1 / nDCG@10 / judge subscores from summary.json (full precision)

The JSON supplies r@1, nDCG@10 and judge subscores (correctness/groundedness/helpfulness) omitted in summary.md. We reproduce them verbatim.

| Config       |    r@1 | nDCG@10 |  judge |  corr | ground |  help | composite |
| ------------ | -----: | ------: | -----: | ----: | -----: | ----: | --------: |
| grid_k2_rr0  |    0.5 |  0.5841 | 0.8311 | 0.860 |  0.867 | 0.767 |    2.0050 |
| grid_k3_rr0  |    0.5 |  0.6175 | 0.9233 | 0.950 |  0.963 | 0.857 |    2.2434 |
| grid_k5_rr0  |    0.5 |  0.6175 | 0.9233 | 0.953 |  0.967 | 0.850 |    2.2267 |
| grid_k2_rr3  |    0.7 |  0.7000 | 0.8933 | 0.923 |  0.933 | 0.823 |    2.1819 |
| grid_k3_rr3  |    0.7 |  0.7000 | 0.8878 | 0.913 |  0.930 | 0.820 |    2.1616 |
| grid_k5_rr3  |    0.7 |  0.7000 | 0.8878 | 0.913 |  0.930 | 0.820 |    2.1532 |
| grid_k2_rr5  |    0.7 |  0.7000 | 0.9222 | 0.950 |  0.967 | 0.850 |    2.2205 |
| grid_k3_rr5  |    0.7 |  0.7000 | 0.8600 | 0.887 |  0.900 | 0.793 |    2.0806 |
| grid_k5_rr5  |    0.7 |  0.7000 | 0.9122 | 0.937 |  0.957 | 0.843 |    2.1635 |
| grid_k2_rr10 | 0.6333 |  0.6964 | 0.8922 | 0.920 |  0.933 | 0.823 |    2.1631 |
| grid_k3_rr10 | 0.6333 |  0.6964 | 0.9056 | 0.937 |  0.940 | 0.840 |    2.1729 |
| grid_k5_rr10 | 0.6333 |  0.6964 | 0.8867 | 0.917 |  0.933 | 0.810 |    2.1132 |

See `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/summary.json` (`results[].recallAt1/ndcgAt10/judgeAvg.{score,correctness,groundedness,helpfulness}/composite`), individual values verified against `.../configs/grid_k3_rr0/result.json`.

<a id="tabelle-2c--lauf-b-ranking-nach-composite"></a>

### Table 2c — run B, ranking by composite

| Rank | Config       | Composite | recall@5 | judge | TTFT p50 (ms) | FullResp p50 (ms) |
| ---: | ------------ | --------: | -------: | ----: | ------------: | ----------------: |
|    1 | grid_k3_rr0  |     2.243 |    0.700 | 0.923 |           606 |               809 |
|    2 | grid_k5_rr0  |     2.227 |    0.700 | 0.923 |           640 |               920 |
|    3 | grid_k2_rr5  |     2.221 |    0.700 | 0.922 |           648 |               786 |
|    4 | grid_k2_rr3  |     2.182 |    0.700 | 0.893 |           610 |               810 |
|    5 | grid_k3_rr10 |     2.173 |    0.733 | 0.906 |           743 |               819 |
|    6 | grid_k5_rr5  |     2.163 |    0.700 | 0.912 |           722 |               906 |
|    7 | grid_k2_rr10 |     2.163 |    0.733 | 0.892 |           709 |               806 |
|    8 | grid_k3_rr3  |     2.162 |    0.700 | 0.888 |           628 |               777 |
|    9 | grid_k5_rr3  |     2.153 |    0.700 | 0.888 |           645 |               804 |
|   10 | grid_k5_rr10 |     2.113 |    0.733 | 0.887 |           787 |               866 |
|   11 | grid_k3_rr5  |     2.081 |    0.700 | 0.860 |           679 |               821 |
|   12 | grid_k2_rr0  |     2.005 |    0.633 | 0.831 |           581 |               862 |

See `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/ranking.md`
(lines 9-20).

---

<a id="ergebnis-tabelle-3--retrievalreranklatenz-aus-dem-3-modell-vergleich"></a>

## Table 3 — retrieval, reranking and latency in the three-model comparison

The comparison report uses the same run B figures (Qwen3-8B) and adds phase latency across three models. We reproduce only retrieval, reranking and latency figures.

<a id="tabelle-3a--per-phase-latenz-mean-ms-alle-3-modelle-top-3-configs"></a>

### Table 3a — latency by phase, mean ms (all 3 models, top 3 configurations)

| Model        | Config      | qEmb (CPU) | retrieve | rerank (GPU) | promptAssemble | prefill (GPU) | fullResp p50 |
| ------------ | ----------- | ---------: | -------: | -----------: | -------------: | ------------: | -----------: |
| Qwen3-8B     | grid_k3_rr0 |        503 |      0.3 |            0 |           0.01 |           190 |          809 |
| Qwen3-8B     | grid_k5_rr0 |        514 |      0.3 |            0 |           0.00 |           138 |          920 |
| Qwen3-8B     | grid_k2_rr5 |        513 |      0.3 |           79 |           0.00 |            54 |          786 |
| Granite      | grid_k3_rr0 |        505 |      0.3 |            0 |           0.02 |           123 |          800 |
| Granite      | grid_k5_rr0 |        512 |      0.3 |            0 |           0.01 |           171 |          879 |
| Granite      | grid_k2_rr5 |        511 |      0.3 |           84 |           0.01 |            61 |          691 |
| Mistral-Nemo | grid_k3_rr0 |        518 |      0.4 |            0 |           0.02 |           112 |          613 |
| Mistral-Nemo | grid_k5_rr0 |        521 |      0.3 |            0 |           0.01 |           159 |          795 |
| Mistral-Nemo | grid_k2_rr5 |        523 |      0.3 |           84 |           0.01 |            64 |          578 |

See `tests/evals/report/3-model-comparison-2026-05-20.md`
(lines 48-58, "Per-Phase Latency , Mean ms").

<a id="tabelle-3b--composite-ranking-alle-zellen-kombiniert-top-3-configs--3-modelle"></a>

### Table 3b — composite ranking, all cells combined (top 3 configurations × 3 models)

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

See `tests/evals/report/3-model-comparison-2026-05-20.md` (lines 36–44, combined composite score ranking).

<a id="tabelle-3c--cross-model-zelle-judge--ttft-p50-ms"></a>

### Table 3c — cross-model cells (judge / TTFT p50 ms)

| Config      | Qwen3-8B       | Granite-3.3-8B | Mistral-Nemo-12B |
| ----------- | -------------- | -------------- | ---------------- |
| grid_k3_rr0 | 0.923 / 606 ms | 0.909 / 635 ms | 0.916 / 632 ms   |
| grid_k5_rr0 | 0.923 / 640 ms | 0.913 / 693 ms | 0.912 / 674 ms   |
| grid_k2_rr5 | 0.922 / 648 ms | 0.911 / 634 ms | 0.889 / 657 ms   |

See `tests/evals/report/3-model-comparison-2026-05-20.md`
(lines 24-28, "Cross-Model Cell Comparison").

---

<a id="kern-befunde"></a>

## Key findings

1. **Reranking helps inconsistently on the clean cosine pool** (main finding). Translated from `3-model-comparison-2026-05-20.md` (finding #6, line 67) “In the 12-configuration Qwen sweep, reranked configurations usually scored WORSE than those without reranking. At k=2, rr=5 measurably helps (otherwise recall collapses). At k=3+ it tends to hurt. This is probably an artifact of clean cosine ordering (production uses noisier BM25+dense fusion).”

2. **Disabling reranking wins run B by composite (LLM/judge).** The top two are `grid_k3_rr0` (2.243) and `grid_k5_rr0` (2.227), both judge 0.923. The first reranked configuration ranks third (`grid_k2_rr5`, 2.221, judge 0.922). `grid_k2_rr0` (no reranking, k=2) ranks last at composite 2.005 and r@5 0.633. At k=2, rr5 measurably helps, raising judge to 0.922 and r@5 to 0.700. See tables 2c and 2b.

3. **Judge response to reranking depends on k.** At k=2, rr5 raises judge from 0.831 (rr0) to 0.922. At k=3 it lowers judge from 0.923 (rr0) to 0.860 and at k=5 from 0.923 to 0.912. See table 2b.

4. **Reranking improves recall/MRR moderately in retrieval-only run A (no LLM).** At rr10, r@5/r@10 rise from 0.800 to 0.900 and MRR from 0.633 to 0.800 (nDCG@10 0.6762 → 0.8262). At rr20/rr40, MRR falls to 0.700–0.725 and rr40 returns r@5 to 0.800. The optimum is rr10. See tables 1 and 1b.

   Retrieval alone favors rr10 (A), while judged results favor rr0 (B). Recall/MRR gains do not carry over to judged answer quality. Different grids and samples preclude direct comparison (A k3/5/8 × rr0/10/20/40 @ n=10, B k2/3/5 × rr0/3/5/10 @ n=30).

5. **TTFT rises monotonically with pool depth** as reranking costs grow. In run A at k=3, TTFT rises from rr0 667 ms → rr10 792 ms → rr20 963 ms → rr40 1216 ms. Mean reranking time rises from 0.0 → 211.9 → 330.4 → 628.1 ms. See table 1.

6. **k=3 became the default.** The report recommends “`QAService.DEFAULT_TOP_K` ~~8~~ → 3 — adopted” because “k=3 maximizes quality across all 3 models, smaller prompt = faster TTFT” (translated from `3-model-comparison-2026-05-20.md`, production recommendations, line 73).

7. **Reranking remains opt-in in production.** The recommendation reads “Keep opt-in (cpuOptimized disables it). Evidence is mixed. The production fusion pool is noisier and reranking likely helps there” (translated from the same source, line 76).

<a id="caveats--limitationen"></a>

## Caveats and limitations

- **Small samples.** Run A n=10/configuration and B n=30/configuration out of 260 questions. The report states “n=30 questions per configuration. Margins (~0.01–0.03) barely exceed statistical noise. Repeat close rankings at n=100 before final decisions” (translated from `3-model-comparison-2026-05-20.md`, caveats, line 81).

- **Production RAG bypassed.** The report lists omitted stages as “BM25+dense fusion , multi-query expansion , heuristics (title boost / short chunk penalty / recency) , doc diversification , whole-doc fallback , neighbour expansion , database I/O , worker IPC.” It isolates embedding, reranking and generation on prepared chunks. Clean cosine ordering explains limited and inconsistent gains. The noisier production fusion pool remains unmeasured. See `3-model-comparison-2026-05-20.md` (caveats, lines 82–83).

- **CPU reranking untested.** The report states “On target hardware GPU reranking takes ~80–160 ms. On CPU it would cost 1–2 s, even harder to justify on quality grounds. Keep rerank=off for CPU-only users” (translated from `3-model-comparison-2026-05-20.md`, caveats, line 85). This agrees with mean reranking times of 47–159 ms (B) and 156–628 ms (A, deeper pools).

- **Predominantly German dataset** with Nemotron 3 Nano 30B-A3B judge. German nuances may be difficult to distinguish. See `3-model-comparison-2026-05-20.md` (caveats, line 84).

- **Both runs are `dirty`** (uncommitted working tree). Run A used git `9498853` (branch `feat/settings-ollama-connector`, dirty), B git `45bf322` (same branch, dirty). See both `summary.md` (line 4) / `env.json`.

- **Free VRAM differs between runs** (A ~21.3–21.6 GB, B ~19.2–25.2 GB). Measurements include judge/LLM occupancy and cannot isolate retrieval memory. See tables 1 and 2.

- **Run A’s judge column is empty** (`-`, `llmEnabled` off). Composite scores cannot be compared directly (A ~0.19–0.51 without judge term, B ~2.0–2.24 with `2·judge`). See run A `summary.md` (judge `-`) / `ranking.md`.

<a id="quell-läufe-komplett"></a>

## Complete source runs

- Run A (retrieval only, n=10) `tests/evals/report/runs/2026-05-20T18-31-49_9498853_dirty/` (`summary.md`, `ranking.md`, `summary.json`, `dataset.json`, `env.json`, `configs/<name>/result.json`).
- Run B (Qwen3-8B + judge, n=30) `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/` (`summary.md`, `ranking.md`, `summary.json`, `dataset.json`, `env.json`, `configs/<name>/result.json`).
- Synthesis report `tests/evals/report/3-model-comparison-2026-05-20.md` (retrieval/reranking/latency sections covering Setup, Cross-Model Cell Comparison, Composite Ranking, Per-Phase Latency, Findings #6, Production Recommendations, Caveats).
- Related runs cited only in tables 3a–3c without direct review are Granite-3.3-8B `tests/evals/report/runs/2026-05-20T20-49-53_45bf322_dirty/` and Mistral-Nemo-12B `tests/evals/report/runs/2026-05-20T21-04-46_45bf322_dirty/`.
