<a id="loklm--eval-bericht-antwort-llm-vergleich-15-modell-pack"></a>

# LokLM evaluation report — Comparing answer LLMs (15-model pack)

**Date** 2026-06-07 · **git-sha** `af20084` (dirty=false)
**Run by** Test owner · **Pack** `tests/evals/answer/model-pack.json`

---

<a id="1-fragestellung"></a>

## 1. Research question

Which **answer LLM** produces the best answers at acceptable latency in LokLM's RAG pipeline? The embedder, reranker and chunking remain **fixed**. Only the answer model varies. A separate large model (Mistral-Small-24B) **judges** each answer for correctness, groundedness and helpfulness.

<a id="2-methode-reproduzierbarkeit"></a>

## 2. Reproducible method

- **Orchestration** — `evals:pack` uses a subprocess per model and can resume after a crash.
- **15 answer models** × **2 datasets** × judge.
- **Composite score** = `judge·2 + recall@5 − TTFT_sek·0.5` (TTFT in seconds, higher score is better).
- **Judge** — Mistral-Small-3.2-24B-Instruct-2506 (Q5_K_M) is separate from the model under test to avoid self-evaluation bias.
- **Embedder** bge-m3 (Q4_K_M, CPU) · **Reranker** bge-reranker-v2-m3 (Q4_K_M).

<a id="provenienz-für-die-paper-zitierfähigkeit"></a>

### Provenance for citation in papers

| Field            | Value                                                                                    |
| --------------- | --------------------------------------------------------------------------------------- |
| git-sha / dirty | `af20084` / `false`                                                                     |
| Hardware        | RunPod, **RTX PRO 4500 Blackwell (32 GB)**, AMD EPYC 7443 (48 T), 251 GB RAM, Linux 6.8 |
| Node            | v24.16.0                                                                                |
| Dataset A     | `xquad-de-300q` — sha256 `b9d1dc5b427dc117`, 300 questions, 240 chunks                     |
| Dataset B     | `focused-260q` — sha256 `c3c7890ee5801008`, 260 questions, 52 chunks                       |

---

<a id="3-ergebnisse"></a>

## 3. Results

<a id="31-datensatz-a--xquad-de-300q-300-fragen-recall5--0973-für-alle"></a>

### 3.1 Dataset A — xquad-de-300q (300 questions, recall@5 = 0.973 for all models)

| Rank | Model                | Composite |     Judge | recall@5 | TTFT p50 (ms) | FullResp p50 (ms) |
| ---: | --------------------- | --------: | --------: | -------: | ------------: | ----------------: |
|    1 | **qwen3-4b-instruct** | **2.739** |     0.975 |    0.973 |           367 |               778 |
|    2 | qwen3.5-4b            |     2.681 |     0.961 |    0.973 |           430 |               625 |
|    3 | qwen3-8b              |     2.667 |     0.958 |    0.973 |           445 |               888 |
|    4 | mistral-nemo-12b      |     2.646 |     0.960 |    0.973 |           493 |               905 |
|    5 | qwen3.5-9b            |     2.631 |     0.957 |    0.973 |           511 |             20112 |
|    6 | smollm3-3b            |     2.628 |     0.910 |    0.973 |           330 |               335 |
|    7 | qwen3-14b             |     2.625 | **0.981** |    0.973 |           621 |              1266 |
|    8 | phi-4-14b             |     2.625 |     0.974 |    0.973 |           592 |              1154 |
|    9 | phi-4-mini            |     2.618 |     0.901 |    0.973 |           317 |               243 |
|   10 | qwen3.5-2b            |     2.617 |     0.900 |    0.973 |           313 |               963 |
|   11 | hermes-3-8b           |     2.604 |     0.921 |    0.973 |           422 |               704 |
|   12 | gemma-3-4b            |     2.600 |     0.910 |    0.973 |           384 |               385 |
|   13 | granite-3.3-8b        |     2.570 |     0.936 |    0.973 |           551 |              1349 |
|   14 | llama-3.2-3b          |     2.531 |     0.860 |    0.973 |           323 |               590 |
|   15 | qwen3.5-27b           |     2.333 |     0.956 |    0.973 |          1107 |             55167 |

<a id="32-datensatz-b--focused-260q-260-fragen-recall5--0804-für-alle"></a>

### 3.2 Dataset B — focused-260q (260 questions, recall@5 = 0.804 for all models)

| Rank | Model                | Composite |     Judge | recall@5 | TTFT p50 (ms) | FullResp p50 (ms) |
| ---: | --------------------- | --------: | --------: | -------: | ------------: | ----------------: |
|    1 | **qwen3-4b-instruct** | **2.515** |     0.927 |    0.804 |           284 |              1003 |
|    2 | qwen3-14b             |     2.503 |     0.957 |    0.804 |           429 |              1291 |
|    3 | qwen3.5-4b            |     2.478 |     0.926 |    0.804 |           357 |               639 |
|    4 | qwen3-8b              |     2.474 |     0.918 |    0.804 |           331 |               982 |
|    5 | phi-4-14b             |     2.465 |     0.933 |    0.804 |           412 |              1515 |
|    6 | qwen3.5-9b            |     2.452 |     0.927 |    0.804 |           413 |             20128 |
|    7 | mistral-nemo-12b      |     2.430 |     0.905 |    0.804 |           369 |               948 |
|    8 | qwen3.5-2b            |     2.423 |     0.877 |    0.804 |           270 |              1050 |
|    9 | granite-3.3-8b        |     2.407 |     0.895 |    0.804 |           376 |              1387 |
|   10 | gemma-3-4b            |     2.363 |     0.853 |    0.804 |           296 |               404 |
|   11 | smollm3-3b            |     2.353 |     0.840 |    0.804 |           261 |               521 |
|   12 | hermes-3-8b           |     2.344 |     0.848 |    0.804 |           311 |               941 |
|   13 | phi-4-mini            |     2.268 |     0.796 |    0.804 |           257 |               218 |
|   14 | llama-3.2-3b          |     2.090 |     0.708 |    0.804 |           257 |               624 |
|   15 | qwen3.5-27b           |     0.386 | — (crash) |    0.804 |           835 |              8311 |

---

<a id="4-erkenntnisse"></a>

## 4. Findings

1. **Retrieval dominates.** All 15 models have **identical** `recall@5` (0.973 and 0.804 respectively). The embedder and reranker find the relevant passage independently of the answer model. Only the **judge score** distinguishes answer quality, and it varies moderately.
2. **A 4B model wins on both datasets.** `qwen3-4b-instruct` ranks first on xquad _and_ focused, combining good answer quality with low latency. For the 14B/27B models, latency outweighs small gains in judge scores in the composite ranking.
3. **The results support the app's tier selection.** `qwen3.5-4b` (standard tier) ranks second and third, making the shipped model a good choice.
4. **The 27B model offers poor value.** It has the slowest response time (FullResp up to about 55 s) and crashed on focused (node-llama-cpp exit 134).

<a id="5-einschränkungen"></a>

## 5. Limitations

- **1 of 30 runs failed.** `qwen3.5-27b` aborted on focused (exit 134 on the largest model) but completed xquad. This reproducible node-llama-cpp issue leaves the conclusion unchanged because the 27B model ranks last anyway.
- Judge scores come from Mistral-24B. No human annotations were used.
- The gitignored run directories contain the raw data (per-question JSONL and resource samples). The provenance above allows exact reproduction at git-sha `af20084`.
