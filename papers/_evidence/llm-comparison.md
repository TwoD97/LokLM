<a id="evidence-llm-comparison-lokale-antwortgenerierung"></a>

# Evidence — LLM comparison for local answer generation

Domain `llm-comparison`. We select the local LLM for LokLM RAG answers using two independent evaluations, (A) a curated three-model configuration grid and (B) a broad 15-model answer sweep. Figures come directly from the source files identified for each table.

Source files reviewed

- `tests/evals/report/3-model-comparison-2026-05-20.md`
- `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/ranking.md`
- `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/summary.md`
- `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/summary.json`
- `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/env.json`
- `tests/evals/answer/model-pack.json`
- `tests/evals/answer/run-pack.ts` (opening methodology comments only)

---

<a id="a-kuratierter-3-modell-vergleich-qwen3-8b-vs-granite-33-8b-vs-mistral-nemo-12b"></a>

## A. Curated comparison of Qwen3-8B vs Granite-3.3-8B vs Mistral-Nemo-12B

All of section A draws on `tests/evals/report/3-model-comparison-2026-05-20.md`.

<a id="a1-methodik--setup"></a>

### A.1 Methods and setup

- Run date 2026-05-20.
- Intel Core i9-9900K CPU @ 3.60GHz + RTX 5090 (32 GB VRAM).
- Dataset `tests/evals/data/datasets/agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json`, hash `43207410dc46debe`, 260 questions, 52 chunks.
- Top 3 configurations per model with 30 questions each.
- Judge Nemotron 3 Nano 30B-A3B, deterministically pinned, loaded on pass 2.
- Composite `Composite = 2·judge + recall@5 − 0.5·TTFT_sec`. Higher is better.
- All models quantized to Q4_K_M.
- bge-m3 runs on CPU (production default) and bge-reranker-v2-m3 on GPU (auto).

Setup from 3-model-comparison-2026-05-20.md

| Slot          | Model                            | Backend                    | Footprint (Q4_K_M)         |
| ------------- | -------------------------------- | -------------------------- | -------------------------- |
| Under-test #1 | Qwen3-8B Instruct                | GPU (CUDA)                 | ~5 GB VRAM + ~6 GB RSS     |
| Under-test #2 | IBM Granite 3.3-8B Instruct      | GPU (CUDA)                 | ~5 GB VRAM + ~5.7 GB RSS   |
| Under-test #3 | Mistral-Nemo-Instruct-2407 (12B) | GPU (CUDA)                 | ~7.5 GB VRAM + ~8.2 GB RSS |
| Embedder      | bge-m3                           | CPU (mirrors prod default) | ~440 MB                    |
| Reranker      | bge-reranker-v2-m3               | GPU (auto)                 | ~440 MB VRAM               |
| Judge         | Nemotron 3 Nano 30B-A3B          | GPU (CUDA), pass-2 only    | ~18 GB VRAM                |

### A.2 Cross-Model Cell Comparison (judge-score / TTFT p50 ms)

Three configurations × three models, same judge. See 3-model-comparison-2026-05-20.md.

| Config      | Qwen3-8B       | Granite-3.3-8B | Mistral-Nemo-12B |
| ----------- | -------------- | -------------- | ---------------- |
| grid_k3_rr0 | 0.923 / 606 ms | 0.909 / 635 ms | 0.916 / 632 ms   |
| grid_k5_rr0 | 0.923 / 640 ms | 0.913 / 693 ms | 0.912 / 674 ms   |
| grid_k2_rr5 | 0.922 / 648 ms | 0.911 / 634 ms | 0.889 / 657 ms   |

<a id="a3-composite-score-ranking-alle-zellen-kombiniert"></a>

### A.3 Composite score ranking (all cells combined)

See 3-model-comparison-2026-05-20.md. Composite = 2·judge + recall@5 − 0.5·TTFT_sec.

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

### A.4 Per-Phase Latency (Mean ms)

See 3-model-comparison-2026-05-20.md.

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

<a id="a5-kern-befunde-wörtlich-aus-report"></a>

### A.5 Key findings (translated from the report)

1. Qwen3-8B wins all three configurations by small but consistent judge margins of 0.010–0.014 over Granite and 0.007–0.033 over Mistral-Nemo.
2. The 50% larger Mistral-Nemo-12B trails incumbent Qwen3-8B, especially at k=2_rr5 where Mistral-Nemo drops to 0.889 vs Qwen 0.922.
3. Granite is more robust, with three configurations within 0.005 (0.909 / 0.913 / 0.911).
4. GPU TTFT spans only 606–693 ms across models and configurations.
5. RAM follows size, from Granite 5.7 GB → Qwen 6.0 GB → Mistral-Nemo 8.2 GB. Only Mistral-Nemo risks memory pressure on 16 GB user machines.
6. Reranking helps inconsistently. At k=2, rr=5 measurably helps (otherwise recall collapses). At k=3+ it tends to hurt, likely due to clean cosine ordering (production BM25+dense fusion is noisier).

<a id="a6-production-recommendations-wörtlich-aus-report"></a>

### A.6 Production recommendations (translated from the report)

| Setting                       | Current                | Recommendation                         | Reason                                                                    |
| ----------------------------- | ---------------------- | -------------------------------------- | ------------------------------------------------------------------------- |
| `QAService.DEFAULT_TOP_K`     | 8 → 3                  | Adopted                                | k=3 maximizes quality on all 3 models and smaller prompts shorten TTFT    |
| Default LLM                   | Auto-picks XL on 32 GB | Keep Qwen3-8B (full)                   | XL adds no quality and costs 18 GB to load plus ~60 s production TTFT     |
| `recommendedProfile()`        | XL for ≥32 GB RAM      | Default to full, XL opt-in only        | The sweep shows 8B suffices for this corpus size                          |
| Rerank default                | Opt-in via UI          | Keep opt-in (cpuOptimized disables it) | Mixed evidence, noisier production fusion pool                            |
| Bundle Mistral-Nemo / Granite | —                      | Omit both                              | Both trail Qwen3-8B and offer too little benefit for ~5 GB extra download |

<a id="a7-caveats--limitationen-abschnitt-a"></a>

### A.7 Caveats and limitations (section A)

- With n=30 questions/configuration, margins (~0.01–0.03) barely exceed statistical noise. Repeat close rankings at n=100 before final decisions.
- Evaluation bypasses production RAG, skipping BM25+dense fusion, multi-query expansion, title boost, short-chunk penalty, recency, document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC. It isolates embedding, reranking and generation on prepared chunks. Production TTFT of ~60 s needs separate debugging (most likely automatic XL selection, cold load and multi-query).
- The predominantly German dataset shows no claimed German advantage for Mistral-Nemo. Nemotron may miss nuances or the sample may be too small.
- CPU reranking is untested. GPU reranking takes ~80–160 ms vs an estimated 1–2 s on CPU. Keep rerank=off for CPU-only users.

<a id="a8-source-runs-für-abschnitt-a"></a>

### A.8 Source runs for section A

- Qwen3-8B (Q4_K_M, 5.0 GB) → `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/`
- Granite-3.3-8B (Q4_K_M, 4.9 GB) → `tests/evals/report/runs/2026-05-20T20-49-53_45bf322_dirty/`
- Mistral-Nemo-12B (Q4_K_M, 7.5 GB) → `tests/evals/report/runs/2026-05-20T21-04-46_45bf322_dirty/`

---

<a id="b-breiter-15-modell-answer-sweep"></a>

## B. Broad 15-model answer sweep

Run-Dir: `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/`

<a id="b1-methodik--konfiguration"></a>

### B.1 Methods and configuration

- Pack `tests/evals/answer/model-pack.json` (pack name `loklm-rag-eval-15`, summary run tag `loklm-rag-eval-10`). See model-pack.json and summary.md.
- Of 15 models the reports list 15 successful, 15 skipped and 0 failed. See summary.md / summary.json.
- Dataset `tests/evals/data/datasets/xquad-de-300q-2026-05-24T17-05-53.json` (XQuAD-DE). See summary.md.
- n = 25 queries/model (`numQueries: 25`). See summary.json.
- Composite `Composite = judge*2 + recall@5 − ttft_sec*0.5`. Higher is better. See ranking.md.
- Q4_K_M, contextSize 8192 (imposed cap, Phi-4 natively supports 16k), all language `de`. See model-pack.json.
- Run metadata (env.json) records start 2026-05-24T16:53:18Z, git `c7ef2e3`, branch `feat/tier-infrastructure`, dirty, win32 10.0.26200, x64, i9-9900K, 16 CPUs, 31.9 GB RAM, Node v22.15.1 and `OLLAMA_HOST=0.0.0.0:11434`. The directory SHA `961e6d4` differs from `c7ef2e3` in env.json (see caveats).

Per-model subprocess isolation (opening methodology comments in `tests/evals/answer/run-pack.ts`)

- Initial sweep.ts in-process pack runs crashed after model 4–5 with ACCESS_VIOLATION (Windows `0xC0000005`). Apparently node-llama-cpp leaks state across load/unload cycles (CUDA context, listener registry or similar).
- Isolation costs 10× corpus embedding (~5 min/model on CPU) but prevents one model from crashing the entire ~3h run.
- The parent creates one run directory and writes env.json/dataset.json. For each model it writes a temporary single-model-pack.json and spawns `tsx tests/evals/sweep.ts --configs answer
--llm-models <temp> --run-dir <shared> --skip-summary --judge ...`. Each child runs pass 1 and judging independently and writes `configs/answer@<label>/result.json`. Resuming skips models with an existing result.json. Finally all result.json files feed a combined summary.md and ranking.md.

<a id="b2-modell-liste-pack-reihenfolge--lade-reihenfolge"></a>

### B.2 Model list (pack order = load order)

See model-pack.json. All use Q4_K_M, contextSize 8192 and language `de`.

|   # | Label             | GGUF path relative to models/             |
| --: | ----------------- | ----------------------------------------- |
|   1 | qwen3-4b-instruct | Qwen_Qwen3-4B-Instruct-2507-Q4_K_M.gguf   |
|   2 | llama-3.2-3b      | Llama-3.2-3B-Instruct-Q4_K_M.gguf         |
|   3 | phi-4-mini        | microsoft_Phi-4-mini-instruct-Q4_K_M.gguf |
|   4 | gemma-3-4b        | gemma-3-4b-it-Q4_K_M.gguf                 |
|   5 | smollm3-3b        | HuggingFaceTB_SmolLM3-3B-Q4_K_M.gguf      |
|   6 | qwen3-14b         | Qwen_Qwen3-14B-Q4_K_M.gguf                |
|   7 | phi-4-14b         | phi-4-Q4_K_M.gguf                         |
|   8 | granite-3.3-8b    | granite-3.3-8b-instruct-Q4_K_M.gguf       |
|   9 | mistral-nemo-12b  | Mistral-Nemo-Instruct-2407-Q4_K_M.gguf    |
|  10 | hermes-3-8b       | Hermes-3-Llama-3.1-8B.Q4_K_M.gguf         |
|  11 | qwen3-8b          | Qwen_Qwen3-8B-Q4_K_M.gguf                 |
|  12 | qwen3.5-2b        | Qwen3.5-2B-Q4_K_M.gguf                    |
|  13 | qwen3.5-4b        | Qwen3.5-4B-Q4_K_M.gguf                    |
|  14 | qwen3.5-9b        | Qwen3.5-9B-Q4_K_M.gguf                    |
|  15 | qwen3.5-27b       | Qwen3.5-27B-Q4_K_M.gguf                   |

<a id="b3-ranking-composite-höher--besser"></a>

### B.3 Ranking (composite, higher is better)

See ranking.md / summary.md (identical table). With n=25 per model, model-independent retrieval keeps recall@5 constant at 0.520.

| Rank | Model                    | Composite | judge | recall@5 | TTFT p50 (ms) | FullResp p50 (ms) |   n |
| ---: | ------------------------ | --------: | ----: | -------: | ------------: | ----------------: | --: |
|    1 | answer@qwen3.5-4b        |     1.798 | 0.869 |    0.520 |           922 |              3254 |  25 |
|    2 | answer@qwen3-4b-instruct |     1.732 | 0.819 |    0.520 |           850 |              2698 |  25 |
|    3 | answer@qwen3.5-2b        |     1.724 | 0.809 |    0.520 |           829 |              1996 |  25 |
|    4 | answer@qwen3-8b          |     1.667 | 0.785 |    0.520 |           848 |              2318 |  25 |
|    5 | answer@qwen3.5-9b        |     1.657 | 0.819 |    0.520 |          1000 |              6194 |  25 |
|    6 | answer@phi-4-14b         |     1.632 | 0.781 |    0.520 |           902 |              2499 |  25 |
|    7 | answer@granite-3.3-8b    |     1.630 | 0.787 |    0.520 |           926 |              2580 |  25 |
|    8 | answer@phi-4-mini        |     1.620 | 0.776 |    0.520 |           904 |              1533 |  25 |
|    9 | answer@gemma-3-4b        |     1.598 | 0.771 |    0.520 |           927 |              2315 |  25 |
|   10 | answer@qwen3-14b         |     1.596 | 0.784 |    0.520 |           984 |              2831 |  25 |
|   11 | answer@mistral-nemo-12b  |     1.569 | 0.760 |    0.520 |           943 |              1504 |  25 |
|   12 | answer@hermes-3-8b       |     1.538 | 0.732 |    0.520 |           893 |              1378 |  25 |
|   13 | answer@smollm3-3b        |     1.521 | 0.732 |    0.520 |           925 |              2199 |  25 |
|   14 | answer@qwen3.5-27b       |     1.501 | 0.831 |    0.520 |          1361 |             11673 |  25 |
|   15 | answer@llama-3.2-3b      |     1.243 | 0.579 |    0.520 |           868 |              1243 |  25 |

<a id="b4-judge-subscores--ressourcen-per-modell"></a>

### B.4 Judge subscores and resources by model

See summary.json (`judgeAvg` and `resourcePeak`). Composite values retain full precision. Score aggregates judge ratings, corr/ground/help indicate correctness/groundedness/helpfulness and parsedFraction was 1.0 throughout. All 15 models share recall@1=0.28, recall@5=recall@10=0.52, MRR=0.388 and nDCG@10=0.42166.

| Model             | judge score |  corr | ground |  help | RSS max (MiB) | RSS mean (MiB) | freeVRAM min (GB) | composite (full) |
| ----------------- | ----------: | ----: | -----: | ----: | ------------: | -------------: | ----------------: | ---------------: |
| qwen3.5-4b        |      0.8693 | 0.736 |  1.000 | 0.872 |          5387 |           4461 |             26.95 |         1.797627 |
| qwen3-4b-instruct |      0.8187 | 0.676 |  0.960 | 0.820 |          4505 |           3906 |             26.98 |         1.732134 |
| qwen3.5-2b        |      0.8093 | 0.660 |  0.956 | 0.812 |          3629 |           2917 |             28.38 |         1.724332 |
| qwen3-8b          |      0.7853 | 0.636 |  0.940 | 0.780 |          6767 |           6165 |             24.95 |         1.666879 |
| qwen3.5-9b        |      0.8187 | 0.684 |  0.952 | 0.820 |          7769 |           7077 |             24.71 |         1.657401 |
| phi-4-14b         |      0.7813 | 0.612 |  0.960 | 0.772 |         10345 |           9801 |             21.34 |         1.631758 |
| granite-3.3-8b    |      0.7867 | 0.648 |  0.940 | 0.772 |          6596 |           6064 |             24.81 |         1.630334 |
| phi-4-mini        |      0.7760 | 0.644 |  0.944 | 0.740 |          4713 |           4081 |             26.94 |         1.619853 |
| gemma-3-4b        |      0.7707 | 0.636 |  0.916 | 0.760 |          4935 |           4155 |             27.17 |         1.598007 |
| qwen3-14b         |      0.7840 | 0.632 |  0.940 | 0.780 |         10600 |          10008 |             21.27 |         1.595882 |
| mistral-nemo-12b  |      0.7600 | 0.608 |  0.932 | 0.740 |          9119 |           8516 |             22.64 |         1.568742 |
| hermes-3-8b       |      0.7320 | 0.568 |  0.916 | 0.712 |          6658 |           6039 |             25.10 |         1.537590 |
| smollm3-3b        |      0.7320 | 0.596 |  0.848 | 0.752 |          3839 |           3264 |             27.86 |         1.521490 |
| qwen3.5-27b       |      0.8307 | 0.700 |  0.952 | 0.840 |         15375 |          12431 |             14.21 |         1.500645 |
| llama-3.2-3b      |      0.5787 | 0.472 |  0.688 | 0.576 |          4122 |           3471 |             27.60 |         1.243399 |

<a id="b5-kern-befunde-abschnitt-b"></a>

### B.5 Key findings (section B)

- `qwen3.5-4b` wins (composite 1.798, highest judge 0.869), outperforming larger models.
- The report describes Qwen3.5 as dominant, with 4b > 2b > 9b by composite and all ahead of qwen3-8b. The ranking table places 9b just behind qwen3-8b.
- The report highlights two large models near the bottom. Despite the second-best judge score (0.831), qwen3.5-27b ranks 14th with TTFT p50 1361 ms, FullResp p50 11673 ms (highest latency) and ~14 GB minimum free VRAM. Mistral-Nemo-12B ranks only 11th (judge 0.760).
- llama-3.2-3b finishes clearly last (composite 1.243, judge 0.579, groundedness 0.688, the only model below 0.84 groundedness).
- FullResp p50 varies widely from 1243 ms (llama-3.2-3b) to 11673 ms (qwen3.5-27b). TTFT p50 spans 829–1361 ms.
- Peak RSS correlates with size, from 3629 MiB (qwen3.5-2b) to 15375 MiB (qwen3.5-27b).

<a id="b6-caveats--limitationen-abschnitt-b"></a>

### B.6 Caveats and limitations (section B)

- As in section A, a small model beats a larger one by composite. Latency weighting puts 27B near the bottom despite a high judge score (rank 2 on quality alone).
- Model-independent retrieval yields identical recall@5 / recall@1 / MRR / nDCG@10 for all 15 models. Only judge score and latency distinguish them.
- n=25 queries/model is small. Midfield composite scores cluster tightly (ranks 6–13, ~1.54–1.63).
- The directory name `...961e6d4_dirty` differs from git shortSha `c7ef2e3` in env.json (branch `feat/tier-infrastructure`, dirty). The cause remains unresolved.
- Pack names differ between model-pack.json (`loklm-rag-eval-15`) and summary.md (`loklm-rag-eval-10`).
- The contextSize cap of 8192 uniformly truncates larger native capacities (Phi-4 supports 16k).
- We deliberately skipped per-question.jsonl due to size. All per-model aggregates come from summary.json/result.json.
