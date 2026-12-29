# Evidence — Adaptive-TopK

Domain: `adaptive-topk`. Every number below is copied verbatim from a LokLM
eval artifact; the source file is named for each table/figure. No values are
inferred or recomputed — where a report prints a rounded value and the JSON
prints full precision, both are shown and labelled.

## What was tested

The eval measures whether the `classifyQueryBreadth` heuristic in
`src/main/services/qa/QAService.ts` — which maps query intent to retrieval
depth (`focused → topK=3`, `broad → topK=8`, `summary → topK=12`) — actually
surfaces more of the relevant chunks on a broad/summary-heavy dataset than the
previous fixed `topK=3`.

Source: `tests/evals/report/adaptive-topk-2026-05-21.md` (intro paragraph).

<a id="methodik"></a>

## Methods

- **Metric.** `recall_req@K = mean_q( |required(q) ∩ retrieved_top-K(q)| / |required(q)| )` measures multi-relevant recall. It reduces to classical `recall@K` when `|required| = 1`. See `tests/evals/report/adaptive-topk-2026-05-21.md` (setup, metric).
- **Multi-relevant ground truth.** Each question has a manually curated `requiredChunkIds` set listing all chunks needed for a complete answer. See `tests/evals/report/adaptive-topk-2026-05-21.md` (setup).
- Three configurations differ only in `topKToLLM`, namely `adaptive_k3_rr20` (baseline, current default), `adaptive_k8_rr20` (broad target) and `adaptive_k12_rr20` (summary target). All use `topKToRerank = 20`. See `tests/evals/report/adaptive-topk-2026-05-21.md` (setup, configurations).
- BGE-M3 embeds on CPU and bge-reranker-v2-m3 reranks on GPU. See `tests/evals/report/adaptive-topk-2026-05-21.md` (setup, configurations).
- **Ranking composite** (sort key in ranking.md) is `judge*2 + recall@5 - ttft_sec*0.5`, higher is better. Here `judge` is empty (`llmEnabled:false`, `judgeAvg:null`), effectively reducing the composite to `recall@5 - ttft_sec*0.5`. See `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/ranking.md` (header) and `.../summary.json` (`llmEnabled`, `judgeAvg`).

<a id="datensatz--provenienz"></a>

## Dataset and provenance

| Field        | Value                                                | Source                                      |
| ------------ | ---------------------------------------------------- | ------------------------------------------- |
| generator    | `manual-handcrafted:adaptive-topk-eval`              | dataset JSON header (line 2) / dataset.json |
| generatedAt  | `2026-05-21T18:46:35.814Z`                           | dataset JSON header (line 3) / dataset.json |
| chunker      | `fixed-512-64`                                       | dataset JSON header (line 4)                |
| numQuestions | 25                                                   | run dataset.json / summary.json `dataset`   |
| numChunks    | 109                                                  | run dataset.json / summary.json `dataset`   |
| sha256       | `7309d51bec624f6d`                                   | run dataset.json / summary.json `dataset`   |
| library      | null                                                 | run dataset.json                            |
| dataset-file | `handcrafted-adaptive-topk-2026-05-21T18-46-35.json` | report md (run directory line)              |

See `tests/evals/data/datasets/handcrafted-adaptive-topk-2026-05-21T18-46-35.json` (header, lines 1–4), `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/dataset.json` and `.../summary.json` (`dataset` block).

<a id="korpus--fragen-verteilung"></a>

### Corpus and question distribution

- **Corpus.** The 5 sample documents yield 109 chunks (fixed-512-64).
  - Two new documents are `chunking-strategien.txt` (29 chunks, ~1600 words) and `llm-inferenz-optimierung.txt` (27 chunks, ~1590 words).
  - The 3 existing documents (eval-metriken, loklm-architektur, rag-grundlagen) remain as distractors.
- **Questions.** We manually curated 25 questions about the 2 new documents.
  - **6 focused** — single-chunk facts (control group).
  - **13 broad** — lists/comparisons.
  - **6 summary** — whole-document summaries.

See `tests/evals/report/adaptive-topk-2026-05-21.md` (setup, corpus and questions).

<a id="lauf-umgebung"></a>

## Run environment

| Field              | Value                                                        | Source                |
| ------------------ | ------------------------------------------------------------ | --------------------- |
| startedAt          | `2026-05-21T18:47:06.005Z`                                   | env.json              |
| git shortSha       | `2208911`                                                    | env.json / summary.md |
| git branch         | `feat/settings-ollama-connector`                             | env.json / summary.md |
| git dirty          | true                                                         | env.json / summary.md |
| platform / release | win32 / 10.0.26200                                           | env.json              |
| CPU                | Intel(R) Core(TM) i9-9900K CPU @ 3.60GHz × 16                | env.json / summary.md |
| totalRamGB         | 31.9                                                         | env.json / summary.md |
| node               | v22.15.1                                                     | env.json              |
| envFlags           | `OLLAMA_HOST=0.0.0.0:11434`                                  | env.json              |
| Run-Dir            | `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/` | summary.md            |

See `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/env.json` and `.../summary.md` (header).

<a id="ergebnis-tabellen"></a>

## Results

<a id="tabelle-1--headline-exakt-aus-report-md"></a>

### Table 1 — headline (exact figures from the Markdown report)

| Config            |   n |   r@5 | r_req@5 |  r_req@12 |
| ----------------- | --: | ----: | ------: | --------: |
| adaptive_k3_rr20  |  25 | 0.480 |   0.427 |     0.427 |
| adaptive_k8_rr20  |  25 | 0.520 |   0.507 |     0.527 |
| adaptive_k12_rr20 |  25 | 0.520 |   0.507 | **0.592** |

Aggregate finding (translated from the report) “Increasing topK=3 → topK=12 raises multi-relevant coverage from 0.427 to 0.592 (+39%).”

Source: `tests/evals/report/adaptive-topk-2026-05-21.md` (## Headline).

<a id="tabelle-2--per-intent-breakdown-das-eigentliche-signal-exakt-aus-report-md"></a>

### Table 2 — breakdown by intent (main signal, exact figures from the Markdown report)

| Intent  |   n | k=3 r_req@12 | k=8 r_req@12 | k=12 r_req@12 | Δ (k=3→k=12) |
| ------- | --: | -----------: | -----------: | ------------: | -----------: |
| focused |   6 |        0.500 |        0.667 |         0.667 |         +33% |
| broad   |  13 |        0.481 |        0.558 |         0.615 |         +28% |
| summary |   6 |        0.236 |        0.319 |     **0.468** |     **+98%** |

Source: `tests/evals/report/adaptive-topk-2026-05-21.md` (## Per-Intent-Breakdown).

<a id="tabelle-3--quality--ttft-exakt-aus-summarymd"></a>

### Table 3 — Quality + TTFT (directly from summary.md)

| Config            |   n |   r@5 |  r@10 | r_req@5 | r_req@12 |   MRR | judge | TTFT p50 | TTFT p95 | FullResp p50 |  qEmb | retr | rerank | prefill | rss-max MiB | cpu% | free VRAM min GB | composite |
| ----------------- | --: | ----: | ----: | ------: | -------: | ----: | ----: | -------: | -------: | -----------: | ----: | ---: | -----: | ------: | ----------: | ---: | ---------------: | --------: |
| adaptive_k3_rr20  |  25 | 0.480 | 0.480 |   0.427 |    0.427 | 0.380 |     - |        - |        - |            - | 406.5 |  0.7 |  342.0 |       0 |        1625 |  100 |                - |     0.114 |
| adaptive_k8_rr20  |  25 | 0.520 | 0.520 |   0.507 |    0.527 | 0.388 |     - |        - |        - |            - | 408.0 |  0.5 |  323.8 |       0 |        1352 |   95 |                - |     0.156 |
| adaptive_k12_rr20 |  25 | 0.520 | 0.600 |   0.507 |    0.592 | 0.400 |     - |        - |        - |            - | 405.0 |  0.5 |  323.4 |       0 |        1479 |   96 |                - |     0.159 |

Note: `judge`, TTFT and FullResp columns are `-` because the LLM/judge pass did
not run (`llmEnabled:false`). qEmb/retr/rerank are phase means in ms.

Source: `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.md`
(## Quality + TTFT).

<a id="tabelle-4--ranking-by-composite-exakt-aus-rankingmd"></a>

### Table 4 — Ranking by composite (directly from ranking.md)

| Rank | Config            | Composite | recall@5 | judge | TTFT p50 (ms) | FullResp p50 (ms) |
| ---: | ----------------- | --------: | -------: | ----: | ------------: | ----------------: |
|    1 | adaptive_k12_rr20 |     0.159 |    0.520 |     - |             - |                 - |
|    2 | adaptive_k8_rr20  |     0.156 |    0.520 |     - |             - |                 - |
|    3 | adaptive_k3_rr20  |     0.114 |    0.480 |     - |             - |                 - |

Source: `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/ranking.md`.

<a id="tabelle-5--full-precision-per-config-metrics-exakt-aus-summaryjson"></a>

### Table 5 — Full-precision per-config metrics (directly from summary.json)

These unrounded values underlie tables 1, 3 and 4.

| Config            | numQueries | recall@1 | recall@5 | recall@10 |             r_req@5 |            r_req@10 |            r_req@12 |                 MRR |             nDCG@10 |           composite | llmEnabled | judgeAvg |
| ----------------- | ---------: | -------: | -------: | --------: | ------------------: | ------------------: | ------------------: | ------------------: | ------------------: | ------------------: | ---------- | -------- |
| adaptive_k3_rr20  |         25 |     0.28 |     0.48 |      0.48 | 0.42666666666666664 | 0.42666666666666664 | 0.42666666666666664 |                0.38 | 0.40618595071429153 | 0.11394560000003545 | false      | null     |
| adaptive_k8_rr20  |         25 |     0.28 |     0.52 |      0.52 |  0.5066666666666666 |  0.5266666666666666 |  0.5266666666666666 | 0.38799999999999996 |  0.4216600630036732 | 0.15636754999999541 | false      | null     |
| adaptive_k12_rr20 |         25 |     0.28 |     0.52 |       0.6 |  0.5066666666666666 |                0.56 |  0.5923809523809525 | 0.39977777777777773 |  0.4452638558829479 |   0.158799399999989 | false      | null     |

Source: `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.json`
(`results[]`).

<a id="tabelle-6--phase-timings--ressourcen-exakt-aus-summaryjson-ms--mib"></a>

### Table 6 — Phase timings and resources (directly from summary.json, ms / MiB)

| Config            |         qEmbed p50 |        qEmbed p95 |        qEmbed mean |        retrieve p50 |       retrieve mean |         rerank p50 |         rerank p95 |        rerank mean |          ttft p50 |           ttft p95 | rssMiBMax | rssMiBMean | cpuLoadMean | freeVramGBMin |               buildMs |
| ----------------- | -----------------: | ----------------: | -----------------: | ------------------: | ------------------: | -----------------: | -----------------: | -----------------: | ----------------: | -----------------: | --------: | ---------: | ----------: | ------------: | --------------------: |
| adaptive_k3_rr20  |  392.8892999999807 | 681.3841999999713 | 406.48267999999456 |  0.5587999999988824 |  0.6578800000017508 | 328.37960000004387 | 435.78229999996256 |   342.000783999993 |  732.108799999929 | 1026.5270000000019 |      1625 |       1043 |       0.997 |          null |           271597.5674 |
| adaptive_k8_rr20  | 406.06930000003194 | 673.1146999999764 | 407.99056400000586 | 0.46740000002318993 |  0.4969319999963045 | 323.51149999996414 |   333.070699999982 | 323.75883599999594 | 727.2649000000092 | 1005.4194000000134 |      1352 |       1299 |       0.953 |          null |  0.004100000020116568 |
| adaptive_k12_rr20 |  401.2017999999807 | 689.6375999999582 |  405.0309319999977 | 0.45929999998770654 | 0.48687200000276787 |  323.1190999999526 |  337.6195000000298 | 323.39230399999536 | 722.4012000000221 |  1018.731599999941 |      1479 |       1329 |       0.963 |          null | 0.0027000000118277967 |

`freeVramGBMin = null` (VRAM not sampled). The `promptAssemble`, `prefill`, `firstDecode` and `fullResponse` phases are always 0 (LLM disabled). TTFT stubs exist despite `llmEnabled:false` and appear as `-` in the headline and summary.md.

Source: `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.json`
(`results[].phased`, `results[].resourcePeak`, `results[].buildMs`).

<a id="kern-befunde"></a>

## Key findings

1. **Summary coverage nearly doubles** from topK=3 (0.236) to topK=12 (0.468), Δ +98%. With 3 chunks the model sees less than a quarter of required chunks on average (24%), with 12 nearly half (47%). See the report’s breakdown by intent, interpretation and conclusion.
2. **Broad questions gain from k=8 → k=12** (+10%). Lists and comparisons work best at k=8 or higher (0.481 → 0.558 → 0.615). See the report’s interpretation.
3. **Focused coverage plateaus at k=8** (0.500 → 0.667 → 0.667). Raising k to 12 neither hurts nor helps, the desired pattern for directing extra chunks where useful. See the report’s interpretation.
4. **Aggregate** r_req rises from 0.427 (k3) to 0.592 (k12), +39%. See the report headline.
5. **Ranking.** adaptive_k12_rr20 leads with composite 0.159 ahead of k8 (0.156) and k3 (0.114). See ranking.md / summary.json.

<a id="caveats--limitationen"></a>

## Caveats and limitations

- **Coverage ≠ answer quality.** This evaluation measures retrieval recall only. The planned parallel judge pass (Nemotron 30B-A3B XL) failed because only ~19 GB of the RTX 5090’s 32 GB was free and Nemotron Q4 with KV cache needs ~20–22 GB. The 75 generated answers in `2026-05-21T18-55-39_2208911_dirty/configs/*/per-question.jsonl` can be judged after freeing VRAM. See the report conclusion, follow-up 1, confirmed by `llmEnabled:false`/`judgeAvg:null` in summary.json.
- **Summary ceiling.** Even topK=12 covers only ~47% of required summary chunks, the observed limit of increasing top-k. Further gains require MapReduce. See the report conclusion, follow-up 2.
- **FOCUSED_TOP_K=3 may be too conservative.** The surprise +33% focused gain from k=3 → k=8 suggests some facts rank 4–7 after reranking instead of 1–3. A wider baseline (k=5) might help all three intents. Confirm with a dedicated focused evaluation. See the last interpretation point and conclusion, follow-up 3.
- **Run marked `dirty`** (uncommitted working tree, git 2208911, branch feat/settings-ollama-connector), measured with CPU embedding. See env.json / summary.md.
- **Small samples per intent** (focused 6, broad 13, summary 6). The +98% summary effect rests on 6 questions. See the report setup (questions).
- **VRAM was not sampled** (`freeVramGBMin = null` for all configurations). See summary.json (`resourcePeak.freeVramGBMin`).

<a id="verwendete-quell-dateien-alle-workspace-relativ"></a>

## Source files relative to the workspace

- `tests/evals/report/adaptive-topk-2026-05-21.md` (narrative report covering headline, breakdown by intent, interpretation and conclusion)
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.md` (quality and TTFT table)
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/summary.json` (full-precision metrics, phases and resources)
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/ranking.md` (composite ranking)
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/dataset.json` (dataset provenance)
- `tests/evals/report/runs/2026-05-21T18-47-06_2208911_dirty/env.json` (run environment)
- `tests/evals/data/datasets/handcrafted-adaptive-topk-2026-05-21T18-46-35.json` (header only, lines 1–4, generator/generatedAt/chunker)

We deliberately skipped per-question.jsonl files due to size.
