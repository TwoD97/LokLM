<a id="lokale-antwortgenerierung-modellvergleich-mit-llm-as-judge"></a>

# Comparing local answer generation models with an LLM judge

**Abstract.** We select LokLM’s local RAG answer generator using two independent evaluations, a curated three-model comparison (Qwen3-8B vs Granite-3.3-8B vs Mistral-Nemo-12B, top 3 configurations, n=30 questions/configuration) and a broader 15-model answer sweep (n=25 questions/model). A pinned LLM judge (Nemotron 3 Nano 30B-A3B) rates correctness, groundedness and helpfulness. A latency-weighted composite `2·judge + recall@5 − 0.5·TTFT_sec` determines rank. Smaller models win both runs. Incumbent Qwen3-8B (composite 2.243) beats the 50% larger Mistral-Nemo-12B. In the broad sweep qwen3.5-4b (composite 1.798) beats all larger models while latency drops qwen3.5-27b to rank 14 despite the second-best judge score. CPU embedding (qEmb ~500 ms) dominates TTFT over GPU prefill (54–190 ms). The resulting production defaults are `QAService.DEFAULT_TOP_K = 3` and Qwen3-8B (full), with XL opt-in only. Small margins (~0.01–0.03 judge) barely exceed statistical noise at n=25/30. Both runs deliberately bypass full production RAG and measure GPU timings, leaving CPU user latency open.

---

<a id="1-einleitung--motivation"></a>

## 1. Introduction and motivation

LokLM answers questions locally. Retrieval (embedder and reranker) supplies chunks to a local LLM that generates the answer. A production default must fit user hardware (download size, VRAM/RAM), deliver acceptable quality and maintain tolerable time to first token (TTFT). These goals conflict because larger models can improve answers at a cost in memory and latency.

We seek empirical evidence beyond intuition and vendor claims. Two questions guide the comparison.

1. **Is a larger model worthwhile?** Does moving from 8B to 12B (or 4B to 27B in the broader sweep) improve quality enough to justify the footprint?
2. **Which k and reranking settings maximize quality at acceptable latency?** Retrieval top-k directly affects prompt length and thus TTFT.

We quantify answers with an **LLM judge** (section 2.3) and rank them using a **latency-weighted composite**. Keeping the model under test separate from the judge avoids self-bias.

<a id="2-aufbau--methodik"></a>

## 2. Setup and methods

Methods follow `papers/_evidence/methodology.md` and `papers/_evidence/llm-comparison.md`.

<a id="21-hardware-dev-mess-box"></a>

### 2.1 Hardware (development and measurement machine)

Both runs used the same machine (automatically recorded by `tests/evals/runDir.ts` `hardwareInfo()` in `env.json`).

| Component | Value                                     | Source                                    |
| --------- | ----------------------------------------- | ----------------------------------------- |
| CPU       | Intel(R) Core(TM) i9-9900K @ 3.60GHz × 16 | `env.json` (`cpuCount: 16`)               |
| RAM       | 31.9 GB                                   | `env.json` (`totalRamGB: 31.9`)           |
| GPU       | RTX 5090, 32 GB VRAM                      | `3-model-comparison-2026-05-20.md` line 3 |
| OS / arch | win32, release 10.0.26200, x64            | `env.json`                                |
| Node      | v22.15.1                                  | `env.json`                                |

Placement mirrors production defaults with **bge-m3 on CPU** and **reranker and LLM on GPU**. GPU runs **check correctness and quality**. Representative production CPU timings require separate `evals:sweep --no-llm` runs.

### 2.2 Harness

The evaluation harness complements the test pyramid (`tests/evals/`). Evaluations compare configurations numerically without pass/fail judgments. A `PipelineConfig` combines a chunker, embedder, reranker, `topKToRerank` (default 20), `topKToLLM` (default 5) and optional LLM bridge.

- **Chunker.** All three datasets use the canonical `fixed-512-64` (512-character windows, overlap 64, `size` in characters rather than tokens).
- **Default LLM pinned to `'full'` (Qwen3-8B).** Using `'auto'` would let `resolveLlmPath` load the XL judge as the model under test, introducing self-bias and VRAM pressure. Both comparisons explicitly override the tested LLM per model.
- **Run provenance.** Each run writes `report/runs/<stamp>_<git-sha>[_dirty]/` with `env.json` (hardware/git/node), `dataset.json` (path and SHA-256), `summary.md`/`.json`, `ranking.md` and `configs/<name>/result.json`. Directories are never overwritten. The `_dirty` flag prevents treating dirty runs as clean baselines. Both runs are `_dirty` (section 6).

The 15-model sweep also **isolates each model in a subprocess** (`tests/evals/answer/run-pack.ts`). Initial in-process pack runs crashed after model 4–5 with ACCESS_VIOLATION (Windows `0xC0000005`). Apparently node-llama-cpp leaks state across load/unload cycles (CUDA context, listener registry or similar). Child processes cost 10× corpus embedding (~5 min/model on CPU) but resist crashes and support resuming by skipping models with an existing `result.json`.

<a id="23-metrik-definitionen"></a>

### 2.3 Metric definitions

**Retrieval metrics** from `tests/evals/metrics.ts`

| Metric   | Definition                                                                              | Formula in code                                                          |
| -------- | --------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| recall@k | Fraction of queries with the correct answer among the first k results (single relevant) | `hits / results.length`, hit if `chunkIds.slice(0,k).includes(expected)` |
| MRR      | Mean reciprocal rank, averaging 1/rank over queries                                     | `Σ (1/rank) / N`, `rank = indexOf(expected)+1`                           |
| nDCG@k   | Normalized discounted cumulative gain at k                                              | `Σ (1/log2(rank+1)) / N`                                                 |

**LLM-as-Judge** (`tests/evals/judge/Judge.ts`). A stronger model receives the question, gold chunk and generated answer and rates three dimensions from 0–10 (normalized to 0..1).

- **Correctness** — Does the answer match the gold reference? Broad and summary questions use coverage instead.
- **Groundedness** — Does the answer rely on supplied chunks or hallucinate?
- **Helpfulness** — Is it clear, direct and concise?

`score = (correctness + groundedness + helpfulness) / 3`. Parsing failures skip the record (`parsed: false`) to prevent a single formatting error from skewing the mean. Robust per-line regex parsing replaces JSON. **Default judge Nemotron 3 Nano 30B-A3B** runs locally (XL profile, ~18 GB VRAM, deterministically pinned, loaded only on pass 2), separately from the model under test.

**Composite score** (`tests/evals/judge/Judge.ts`, `tests/evals/README.md`)

```
composite = 2 × judge.score + 1 × recall@5 − 0.5 × (TTFT_p50_ms / 1000)
```

The chosen weights prioritize quality (judge ×2), use recall@5 ×1 as fallback without a judge and penalize TTFT linearly in seconds (×0.5, maximum penalty −1 at 2 s TTFT). Higher is better, with NaN handling. `ranking.md` sorts by this score to favor short TTFT at acceptable quality. **Interpretation.** Latency weighting changes the order relative to ranking by judge alone.

**Six TTFT phases** from `PhasedTimer`/`perf.ts` yield `ttftMs = sum(queryEmbed , retrieve , rerank , promptAssemble , prefill , firstDecode)`. `fullResponseMs` measures wall time until `ask()` resolves.

<a id="3-datensatz"></a>

## 3. Datasets

Provenance for the three datasets comes from their headers (`tests/evals/data/datasets/*.json`).

| Dataset (file)                                         | Questions | Chunks | Generator                                                    | License / source                                                                                                                                    | Used in                          |
| ------------------------------------------------------ | --------: | -----: | ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| `agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json` |       260 |     52 | `agent-batch:claude-opus-4-7`                                | Synthetic, agent-generated, hash `43207410dc46debe`                                                                                                 | 3-model comparison (section 4.1) |
| `xquad-de-300q-2026-05-24T17-05-53.json`               |       300 |    240 | `xquad-de-subset` (chunker `xquad-passage`)                  | **CC BY-SA 4.0**, XQuAD DE subset, raw `google-deepmind/xquad`, cite Artetxe et al. 2020, arXiv:1910.11856, subsample limit 300, seed 42, from 1190 | 15-model sweep (section 4.4)     |
| `wikipedia-survival-1255q-2026-06-13T11-42-44.json`    |      1255 |   2939 | `wikipedia-survival:agent-verified` (chunker `fixed-512-64`) | **CC BY-SA 4.0**, English Wikipedia `prop=extracts`, fetched 2026-06-13, 1322 generated → 1255 retained                                             | Retrieval context (section 4.6)  |

The three-model comparison uses **30 of 260 questions** per configuration and the 15-model sweep **25 of 300 XQuAD-DE questions** per model. Generate and commit datasets once. Regenerate only when sample documents or generator prompts change.

<a id="4-ergebnisse"></a>

## 4. Results

> All figures come directly from committed run reports. We skipped `per-question.jsonl` because of its size, reading only `summary.md` / `ranking.md` / `summary.json` / `*-comparison.md`.

<a id="41-3-modell-vergleich--setup"></a>

### 4.1 Three-model comparison — setup

See `tests/evals/report/3-model-comparison-2026-05-20.md`. Run date 2026-05-20. All models Q4_K_M.

| Slot          | Model                            | Backend                    | Footprint (Q4_K_M)         |
| ------------- | -------------------------------- | -------------------------- | -------------------------- |
| Under-test #1 | Qwen3-8B Instruct                | GPU (CUDA)                 | ~5 GB VRAM + ~6 GB RSS     |
| Under-test #2 | IBM Granite 3.3-8B Instruct      | GPU (CUDA)                 | ~5 GB VRAM + ~5.7 GB RSS   |
| Under-test #3 | Mistral-Nemo-Instruct-2407 (12B) | GPU (CUDA)                 | ~7.5 GB VRAM + ~8.2 GB RSS |
| Embedder      | bge-m3                           | CPU (mirrors prod default) | ~440 MB                    |
| Reranker      | bge-reranker-v2-m3               | GPU (auto)                 | ~440 MB VRAM               |
| Judge         | Nemotron 3 Nano 30B-A3B          | GPU (CUDA), pass-2 only    | ~18 GB VRAM                |

<a id="42-3-modell-vergleich--composite-ranking"></a>

### 4.2 Three-model comparison — composite ranking

See `tests/evals/report/3-model-comparison-2026-05-20.md` lines 34–44 (source runs for Qwen3-8B `report/runs/2026-05-20T19-46-39_45bf322_dirty/`, Granite `report/runs/2026-05-20T20-49-53_45bf322_dirty/` and Mistral-Nemo `report/runs/2026-05-20T21-04-46_45bf322_dirty/`). All cells combined, n=30 questions/configuration, composite = 2·judge + recall@5 − 0.5·TTFT_sec.

| Rank | Model        | Config      | Composite | recall@5 | judge | corr | ground | help | TTFT p50 |
| ---: | ------------ | ----------- | --------: | -------: | ----: | ---: | -----: | ---: | -------: |
|    1 | Qwen3-8B     | grid_k3_rr0 | **2.243** |    0.700 | 0.923 | 0.95 |   0.96 | 0.86 |   606 ms |
|    2 | Qwen3-8B     | grid_k5_rr0 |     2.227 |    0.700 | 0.923 | 0.95 |   0.97 | 0.85 |   640 ms |
|    3 | Qwen3-8B     | grid_k2_rr5 |     2.221 |    0.700 | 0.922 | 0.95 |   0.97 | 0.85 |   648 ms |
|    4 | Mistral-Nemo | grid_k3_rr0 |     2.215 |    0.700 | 0.916 | 0.94 |   0.96 | 0.84 |   632 ms |
|    5 | Granite      | grid_k2_rr5 |     2.205 |    0.700 | 0.911 | 0.92 |   0.97 | 0.85 |   634 ms |
|    6 | Granite      | grid_k3_rr0 |     2.200 |    0.700 | 0.909 | 0.93 |   0.94 | 0.85 |   635 ms |
|    7 | Mistral-Nemo | grid_k5_rr0 |     2.187 |    0.700 | 0.912 | 0.94 |   0.96 | 0.84 |   674 ms |
|    8 | Granite      | grid_k5_rr0 |     2.180 |    0.700 | 0.913 | 0.94 |   0.96 | 0.84 |   693 ms |
|    9 | Mistral-Nemo | grid_k2_rr5 |     2.149 |    0.700 | 0.889 | 0.91 |   0.93 | 0.82 |   657 ms |

Cross-model cells show judge score / TTFT p50 (same judge and source).

| Config      | Qwen3-8B       | Granite-3.3-8B | Mistral-Nemo-12B |
| ----------- | -------------- | -------------- | ---------------- |
| grid_k3_rr0 | 0.923 / 606 ms | 0.909 / 635 ms | 0.916 / 632 ms   |
| grid_k5_rr0 | 0.923 / 640 ms | 0.913 / 693 ms | 0.912 / 674 ms   |
| grid_k2_rr5 | 0.922 / 648 ms | 0.911 / 634 ms | 0.889 / 657 ms   |

<a id="43-3-modell-vergleich--per-phase-latenz"></a>

### 4.3 Three-model comparison — latency by phase

See `tests/evals/report/3-model-comparison-2026-05-20.md` lines 76–86 (mean ms).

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

CPU embedding (qEmb ~503–523 ms) dominates TTFT over GPU LLM prefill (54–190 ms). `retrieve` and `promptAssemble` are negligible (< 0.5 ms). `rerank` costs 0 when `topKToRerank=0` and otherwise 79–84 ms on GPU.

<a id="44-15-modell-sweep--ranking"></a>

### 4.4 15-model sweep — ranking

See `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/ranking.md` and `summary.md` (identical table). XQuAD-DE, n=25 queries/model, composite = judge·2 + recall@5 − ttft_sec·0.5. Model-independent retrieval keeps recall@5 constant at **0.520** across models.

| Rank | Model                    | Composite | judge | recall@5 | TTFT p50 (ms) | FullResp p50 (ms) |   n |
| ---: | ------------------------ | --------: | ----: | -------: | ------------: | ----------------: | --: |
|    1 | answer@qwen3.5-4b        | **1.798** | 0.869 |    0.520 |           922 |              3254 |  25 |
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

Pack `tests/evals/answer/model-pack.json` (`loklm-rag-eval-15`, summary uses run tag `loklm-rag-eval-10`, see section 6). Of 15 models, 15 succeeded and 0 failed. All used Q4_K_M, contextSize 8192 (imposed cap below or at native capacity) and language `de`.

<a id="45-15-modell-sweep--judge-subscores--ressourcen"></a>

### 4.5 15-model sweep — judge subscores and resources

See `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/summary.json` (`judgeAvg` and `resourcePeak`, full-precision composite). `parsedFraction` was 1.0 throughout. All 15 models shared recall@1=0.28, recall@5=recall@10=0.52, MRR=0.388 and nDCG@10=0.42166.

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

<a id="46-retrieval-kontext-wikipedia-survival--n1255"></a>

### 4.6 Retrieval context (Wikipedia survival, n=1255)

See `papers/_evidence/wikipedia-survival.md` lines 59–69. GPU placement, bge-m3 (Q4_K_M), bge-reranker-v2-m3 (pool=50 dense candidates), one relevant result. This run isolates retrieval (no LLM) and indicates that recall@5 does not constrain the model comparisons.

| Metric    | dense (bge-m3, no reranking) | dense + rerank (bge-reranker-v2-m3) |
| --------- | ---------------------------: | ----------------------------------: |
| recall@1  |                        0.552 |                           **0.844** |
| recall@5  |                        0.714 |                           **0.894** |
| recall@10 |                        0.758 |                           **0.894** |
| MRR       |                        0.623 |                           **0.867** |
| nDCG@10   |                        0.656 |                           **0.874** |

GPU timings (same source, lines 85–88) include 3.6 s warm-up, **48.7 s** embedding 2939 chunks and **1052 s (~17.5 min, serial)** querying and reranking 1255 questions. CPU bge-m3 takes ≈ 1.5 s/chunk, exceeding 70 min for 2939 chunks (thermal throttling).

<a id="5-diskussion--befunde"></a>

## 5. Discussion and findings

1. **Smaller models win both runs.** Qwen3-8B wins all three configurations (judge margins 0.010–0.014 over Granite and 0.007–0.033 over Mistral-Nemo). The 50% larger Mistral-Nemo-12B trails the 8B incumbent, especially on `grid_k2_rr5` with judge 0.889 vs Qwen 0.922. In the 15-model sweep `qwen3.5-4b` wins (composite 1.798, judge 0.869). The report places the two largest models low. Despite the second-best judge score (0.831), `qwen3.5-27b` ranks 14th with TTFT p50 1361 ms, FullResp p50 11673 ms and ~14.21 GB minimum free VRAM.

2. **k=3 maximizes quality.** `grid_k3_rr0` ranks first or second on all three models. Production adopted the `QAService.DEFAULT_TOP_K` change from 8 to 3. Smaller prompts also reduce TTFT.

3. **Embedding dominates TTFT.** Section 4.3 shows qEmb ~500 ms (CPU) versus prefill 54–190 ms (GPU). With GPU available TTFT varies little (606–693 ms across models and configurations), making model choice primarily a quality decision.

4. **Composite deliberately weights latency.** `qwen3.5-27b` ranks second by judge alone and 14th by composite, with the highest FullResp p50 in the sweep (11673 ms). The ×0.5 TTFT penalty reflects the importance of response time in a local tool.

5. **Reranking gains vary on presorted evaluation pools and are substantial on a large realistic haystack.** In the three-model comparison rr=5 helps at k=2 (otherwise recall collapses) and tends to hurt at k≥3, likely an artifact of clean cosine ordering. On all 2939 chunks (4.6), reranking raises recall@1 from 0.552 → 0.844 (+0.292). Recall@5 = recall@10 = 0.894 marks the dense top-50 ceiling. Reranking likely helps on noisier production fusion (BM25+dense) and remains opt-in.

6. **RAM use tracks model size.** RSS rises from Granite 5.7 GB → Qwen 6.0 GB → Mistral-Nemo 8.2 GB. Only Mistral-Nemo risks pressure on 16 GB user machines. Peak RSS in the 15-model sweep ranges from 3629 MiB (qwen3.5-2b) to 15375 MiB (qwen3.5-27b).

**Production recommendations** translated from `3-model-comparison-2026-05-20.md` lines 71–77

| Setting                       | Current                | Recommendation                         | Reason                                                                     |
| ----------------------------- | ---------------------- | -------------------------------------- | -------------------------------------------------------------------------- |
| `QAService.DEFAULT_TOP_K`     | 8 → 3                  | Adopted                                | k=3 maximizes quality across all 3 models and smaller prompts shorten TTFT |
| Default LLM                   | Auto-picks XL on 32 GB | Keep Qwen3-8B (full)                   | XL adds no quality gain and costs 18 GB to load plus ~60 s production TTFT |
| `recommendedProfile()`        | XL for ≥32 GB RAM      | Default to full, XL opt-in only        | The sweep shows 8B suffices for this corpus size                           |
| Rerank default                | Opt-in via UI          | Keep opt-in (cpuOptimized disables it) | Mixed evidence, noisier production fusion pool                             |
| Bundle Mistral-Nemo / Granite | —                      | Omit both                              | Both trail Qwen3-8B and offer too little benefit for ~5 GB extra download  |

<a id="6-limitationen--threats-to-validity"></a>

## 6. Limitations and threats to validity

- **Small samples.** The three-model comparison uses n=30 questions/configuration and the 15-model sweep n=25 questions/model. Judge margins (~0.01–0.03) barely exceed statistical noise. Repeat close rankings at n=100 before final decisions. Midfield composite scores cluster tightly (ranks 6–13, ~1.54–1.63).

- **Production RAG bypassed.** We isolate embedding, reranking and generation on prepared chunks, skipping BM25+dense fusion, multi-query expansion, title boost, short-chunk penalty, recency, document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC. This explains constant model-independent recall@5 of 0.520 across the 15-model sweep. Only judge score and latency distinguish models. Production TTFT of ~60 s requires separate debugging (likely automatic XL selection, cold load and multi-query).

- **GPU versus CPU timing.** All latency and TTFT figures come from GPU runs (RTX 5090) checking correctness and quality. Production CPU embedding and prefill vary much more (CPU bge-m3 ≈ 1.5 s/chunk, CPU reranking 1–2 s vs ~80 ms GPU). Keep rerank=off on CPU only.

- **Dirty Git state.** Both directory names contain `_dirty` (three models `45bf322_dirty`, 15 models `961e6d4_dirty`). The 15-model `env.json` also reports git shortSha `c7ef2e3` (branch `feat/tier-infrastructure`), differing from `961e6d4` in the directory name. This remains unresolved. Similarly, `model-pack.json` names the pack `loklm-rag-eval-15` while the summary uses run tag `loklm-rag-eval-10`.

- **contextSize cap.** The 15-model sweep imposed contextSize 8192 uniformly, truncating larger native capacities such as Phi-4’s 16k.

- **Self-bias prevention.** Keep the tested LLM separate from the XL judge (Nemotron 30B-A3B) through default pinning to `'full'` and explicit per-model overrides in comparisons. No independent human-versus-Nemotron calibration exists.

- **Predominantly German datasets.** Mistral-Nemo’s claimed German advantage fails to appear. The Nemotron judge may miss linguistic nuances or the sample may be too small.

- **per-question.jsonl skipped.** Aggregates come exclusively from `summary.md`/`ranking.md`/`summary.json`/`result.json`. We did no per-question error analysis.

- **TODO: run needed.** Representative CPU timings (`evals:sweep --no-llm`) remain outstanding for both the 3- and 15-model comparisons, as do n=100 repeats of close rankings.

<a id="7-reproduzierbarkeit"></a>

## 7. Reproducibility

Prerequisites include GGUF models in `models/` (paths as in `tests/evals/answer/model-pack.json`), a local Nemotron 3 Nano 30B-A3B judge GGUF and `pnpm install`. Hardware, Git and dataset provenance are recorded automatically in `env.json` and `dataset.json`.

**Three-model comparison (grid sweep, one model per GPU run)**

```bash
# Qwen3-8B (point --llm-models to the corresponding GGUF), grid configurations with judge
pnpm exec tsx tests/evals/sweep.ts \
  --configs grid \
  --dataset tests/evals/data/datasets/agent-batch-claude-opus-4-7-2026-05-17T20-43-09.json \
  --limit 30 \
  --judge --judge-path <pfad/zu/Nemotron-30B-A3B-Q4_K_M.gguf>
# Repeat for Granite-3.3-8B and Mistral-Nemo-12B
```

The npm script alias maps `pnpm evals:sweep` → `tsx tests/evals/sweep.ts`. Source runs are in `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/`, `…20-49-53…` and `…21-04-46…`.

**15-model answer sweep (resumable, one subprocess per model)**

```bash
pnpm exec tsx tests/evals/answer/run-pack.ts \
  --pack tests/evals/answer/model-pack.json \
  --dataset tests/evals/data/datasets/xquad-de-300q-2026-05-24T17-05-53.json \
  --limit 25 \
  --judge-path <pfad/zu/Nemotron-30B-A3B-Q4_K_M.gguf>
# To resume after a crash, add --run-dir <existing-run-dir>
```

The npm script alias maps `pnpm evals:pack` → `tsx tests/evals/answer/run-pack.ts`. The orchestrator spawns `tsx tests/evals/sweep.ts --configs answer --llm-models <temp> --run-dir <shared> --skip-summary --judge --judge-path …` per model. See source run `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/`.

**Retrieval context (Wikipedia survival, no LLM)**

```bash
pnpm exec tsx tests/evals/sweep.ts \
  --dataset tests/evals/data/datasets/wikipedia-survival-1255q-2026-06-13T11-42-44.json \
  --no-llm
```

**Aggregate all run directories** (one flat row per dataset × configuration with provenance, `--clean-only` excludes dirty runs)

```bash
pnpm evals:paper            # tsx tests/evals/aggregate-paper.ts
pnpm evals:paper --clean-only
```

<a id="referenzen"></a>

## References

**Evidence and source files in this repository**

- `papers/_evidence/methodology.md` — shared methods (hardware, metrics, judge, composite, chunker, run provenance, dataset overview)
- `papers/_evidence/llm-comparison.md` — section A (3 models) and section B (15 models), verbatim tables
- `papers/_evidence/wikipedia-survival.md` — retrieval context and GPU timings
- `tests/evals/report/3-model-comparison-2026-05-20.md` — three-model comparison (composite, phases, findings, recommendations)
- `tests/evals/report/runs/2026-05-20T19-46-39_45bf322_dirty/{summary.md,ranking.md,env.json}` — Qwen3-8B grid sweep
- `tests/evals/report/runs/2026-05-20T20-49-53_45bf322_dirty/` — Granite-3.3-8B grid sweep
- `tests/evals/report/runs/2026-05-20T21-04-46_45bf322_dirty/` — Mistral-Nemo-12B grid sweep
- `tests/evals/report/runs/2026-05-22T12-29-08_961e6d4_dirty/{ranking.md,summary.md,summary.json,env.json}` — 15-model answer sweep
- `tests/evals/answer/model-pack.json` — pack `loklm-rag-eval-15` (15 models, Q4_K_M, ctx 8192)
- `tests/evals/answer/run-pack.ts` — per-model subprocess orchestrator (methodology comments)
- `tests/evals/metrics.ts`, `tests/evals/judge/Judge.ts`, `tests/evals/pipeline/configs.ts`, `tests/evals/pipeline/Chunker.ts`, `tests/evals/runDir.ts` — metric, judge, configuration, chunker and provenance implementations

**External datasets and models (licenses)**

- XQuAD DE-subset — `google-deepmind/xquad`, **CC BY-SA 4.0**, cite Artetxe, Ruder, Yogatama 2020, „On the Cross-lingual Transferability of Monolingual Representations", arXiv:1910.11856
- Wikipedia survival corpus — EN-Wikipedia `prop=extracts`, **CC BY-SA 4.0**, fetched 2026-06-13
- Models (all Q4_K_M GGUF) — Qwen3-8B / Qwen3-14B / Qwen3-4B-Instruct (Apache-2.0), Qwen3.5-2B/4B/9B/27B, IBM Granite 3.3-8B Instruct (Apache-2.0), Mistral-Nemo-Instruct-2407 12B (Apache-2.0), Microsoft Phi-4 / Phi-4-mini (MIT), Google Gemma-3-4B (Gemma license), Meta Llama-3.2-3B (Llama-3.2-Community license), HuggingFaceTB SmolLM3-3B (Apache-2.0), NousResearch Hermes-3-Llama-3.1-8B
- Judge — Nemotron 3 Nano 30B-A3B (XL profile, local, pinned)
