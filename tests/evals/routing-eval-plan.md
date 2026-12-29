<a id="routing-eval-plan-query-routing-adr-0003"></a>

# Evaluation plan for query routing (ADR-0003)

This outline hands off the quality evaluation work. The correctness tests already check whether each action occurs. They cover router classification and resolution in [tests/unit/queryRoute.test.ts](../unit/queryRoute.test.ts), the corpus template in [tests/unit/corpusAnswer.test.ts](../unit/corpusAnswer.test.ts), the new SQL in `tests/tx/db/search-repo.test.ts` (historical reference, absent from this checkout) and document prefilter integration in [tests/unit/retrieval-doc-prefilter.test.ts](../unit/retrieval-doc-prefilter.test.ts).

Three **outstanding** quality and regression comparisons require numerical evaluation (see the [README](README.md) on keeping evaluations separate). The owner decides when to run them because the models and judge take hours.

<a id="szenario-1--long-doc-summary-qualität-route-vs-alte-topk-12"></a>

## Scenario 1 — Long-document summary quality with routing vs. the old topK-12 path

Does the `doc_summary` route (a cached whole-document summary as a preamble) give better overviews than the old topK-12 fragments?

Use “fasse X zusammen” (“summarize X”) questions with reference summaries for documents longer than one generation window to trigger map-reduce. Compare A = `QAService.answer(..., { routing: true })` with B = `{ routing: false, topK: 12 }` using the override provided for this purpose. Judge correctness, groundedness and helpfulness (see [judge/Judge.ts](judge/Judge.ts)). Expect A ≥ B for coverage and helpfulness, with equal groundedness.

<a id="szenario-2--corpus-counting-genauigkeit-deterministisch-kein-judge"></a>

## Scenario 2 — Corpus counting accuracy (deterministic, no judge)

Does the `corpus` route count and list correctly?

Use a fixture library with a known topic distribution (e.g. 7 documents on “Strom” or electricity, 3 on “Optik” or optics) and German/English count and list questions with known counts. Exact matching requires **no** LLM or judge, making it fast enough for CI. Also test how well embeddings capture topics by comparing runs with and without backfilled summary embeddings to measure the recall gain from the Phase 3 index.

<a id="szenario-3--keine-regression-auf-fokussierte-qa"></a>

## Scenario 3 — Regression check for focused QA

Does routing degrade ordinary factual answers?

Run the existing sweep ([sweep.ts](sweep.ts)) on the existing focused questions with `routing: true` and again with `false`. Report changes in recall@k and judge score. Expect a delta near zero because focused questions match no route regex and follow the same path.

<a id="bench--latenz-pro-route"></a>

## Benchmarking latency per route

Measure wall time for each route with `perf.ts` / `PhasedTimer`.

- A **`doc_summary` cache hit** must beat the old topK-12 path (one SELECT for the summary versus 12 chunk prompts). This is the feature's main latency claim.
- On a **`doc_summary` cache miss** on CPU, `CPU_SUMMARY_MAX_WINDOWS` limits work and falls back to `retrieval`. Verify that the first token never stalls for minutes.
- **`corpus`** uses a database query and optionally one embedding pass without an LLM. It should come in well below the chunk pipeline's TTFT.
- Test **`docPrefilter`** (off by default) separately. It adds one embedding pass and a document cosine scan before chunk search. Compare it with flat retrieval before considering a default change (open question in ADR-0003).

<a id="hinweis"></a>

## Implementation notes

Generate and commit small datasets ahead of time (see “Workflow” in the [README](README.md)). Add `routing` as an axis to `gridConfigs()`/`sweepConfigs()` ([pipeline/configs.ts](pipeline/configs.ts)) so one sweep compares both settings.
