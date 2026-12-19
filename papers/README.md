<a id="loklm--evaluierungs-papers"></a>

# LokLM evaluation papers

These standalone, citable papers consolidate evaluation work across the project. Every paper draws on actual runs (run directories under `tests/evals/report/`, committed datasets and evidence in [`_evidence/`](./_evidence/)). **No figures are invented.** “TODO: run needed” marks outstanding measurements.

All papers underwent adversarial fact-checking against their evidence. Every metric must trace back to a source file.

Line numbers refer to the sources as cited in the original papers. Translated files may have different line breaks.

<a id="die-papers"></a>

## Papers

| #   | Paper                                                          | Subject                                                           | Main finding                                                                                                                                                                    |
| --- | -------------------------------------------------------------- | ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 01  | [Retrieval pipeline](./01-retrieval-pipeline.md)               | Embedder (bge-m3), reranker (bge-reranker-v2-m3) and top-k grid   | Reranking raises recall@1 **0.552 → 0.844** on the large Wikipedia haystack and helps inconsistently on small clean pools                                                       |
| 02  | [Adaptive top-k](./02-adaptive-topk.md)                        | `classifyQueryBreadth` heuristic (focused→3, broad→8, summary→12) | Summary coverage nearly doubles, recall_req@12 **0.236 → 0.468** (k=3→k=12, +98%)                                                                                               |
| 03  | [LLM comparison](./03-llm-modellvergleich.md)                  | Local answer generation, LLM-as-Judge, 3- and 15-model sweeps     | Smaller models win. Qwen3-8B leads the 3-model comparison (composite **2.243**) and qwen3.5-4b the 15-model sweep (**1.798**). Defaults are `DEFAULT_TOP_K=3` and Qwen3-8B full |
| 04  | [Offline translation](./04-offline-uebersetzung.md)            | FLORES-200, chrF++/COMET, shipped trio vs Gemma fallback          | Which languages and tiers warrant a second model download (Gemma-3-4B) for fallback?                                                                                            |
| 05  | [Wikipedia survival corpus](./05-wikipedia-survival-korpus.md) | Generating and verifying RAG evaluation data with agents          | 1255 grounded focused questions from 1322 candidates (~5% rejected) on 2939 chunks. Reranked recall@1 **0.844** demonstrates discrimination                                     |

<a id="geteilter-kontext"></a>

## Shared context

All runs used one **Intel i9-9900K (16 threads, 31.9 GB RAM) + RTX 5090 (32 GB VRAM)** machine. Evaluations complement the pass/fail test pyramid by measuring probabilistic pipeline _quality_ and comparing configurations using recall@k, MRR, nDCG and chrF++. Each paper cites the shared methods in [`_evidence/methodology.md`](./_evidence/methodology.md), covering hardware, harness and run provenance, metric definitions, LLM-as-Judge (correctness/groundedness/helpfulness, composite `2·judge + recall@5 − 0.5·TTFT_sec`), the `fixed-512-64` chunker and dataset family.

<a id="_evidence--provenienz"></a>

## `_evidence/` — provenance

Each evaluation domain has a structured evidence file listing **exact** figures and their source files. Papers cite only these and directly referenced run directories. Sources in descending order of trust are curated reports (`report/*.md`), run aggregates (`summary.md`/`ranking.md`/`result.json`) and code definitions. We deliberately skipped `per-question.jsonl` due to its size.

<a id="bekannte-offene-läufe-über-alle-papers"></a>

## Outstanding runs across papers

- **Representative CPU timings.** Several runs used GPU placement to check quality. End-user CPU TTFT needs separate `evals:sweep --no-llm` runs.
- **COMET scores** for translation (chrF++ available, COMET optional and recommended).
- **n=100 repeats** for close model rankings (currently n=25/30, margins ~0.01–0.03).
- **Adaptive top-k judging** failed for lack of VRAM. 75 answers remain unjudged.
- **Git state.** Many comparison directories are `_dirty`. A clean rerun is recommended before citation.

<a id="format--kompilieren"></a>

## Format and compilation

Markdown renders widely and makes changes easy to review. For PDF output with pandoc, the original example retains its German language setting.

```bash
pandoc papers/05-wikipedia-survival-korpus.md -o 05.pdf --pdf-engine=xelatex -V lang=de
```
