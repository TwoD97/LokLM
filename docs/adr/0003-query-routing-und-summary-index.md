<a id="adr-0003--query-routing--per-dokument-summary-index"></a>

# ADR-0003 — Query routing and per-document summary index

**Status:** accepted
**Date:** 2026-06-13
**Owner:** Denys
**Related work:** Retrieval and chat/QA, [ADR-0002](0002-envelope-encryption-aes-gcm.md) (vault storing summaries and embeddings)
**Implementation:**
[src/main/services/qa/router.ts](../../src/main/services/qa/router.ts),
[src/main/services/qa/QAService.ts](../../src/main/services/qa/QAService.ts),
[src/main/services/qa/corpusAnswer.ts](../../src/main/services/qa/corpusAnswer.ts),
[src/main/db/database.ts](../../src/main/db/database.ts) (`searchDocumentsByTheme`, `topDocumentsBySummarySimilarity`, summary embedding methods),
[src/main/db/migrations/0010_document_summary_embedding.sql](../../src/main/db/migrations/0010_document_summary_embedding.sql),
[src/main/services/embeddings/EmbeddingBackfillService.ts](../../src/main/services/embeddings/EmbeddingBackfillService.ts),
[src/main/services/retrieval/RetrievalService.ts](../../src/main/services/retrieval/RetrievalService.ts) (`docPrefilter`)

## Context

Previously **every** chat question used the same chunk retrieval pipeline (BM25 + dense + RRF + optional reranking). Only topK varied by question type (`classifyQueryBreadth`: summary → 12 chunks). This cannot structurally answer two kinds of questions:

1. **“Summarize document X”** — Top-k chunks yield fragments without an overview. A cached whole-document summarizer ([SummarizationService](../../src/main/services/summarize/SummarizationService.ts), migration 0008) was available only through the Library “Summarize” action, inaccessible from chat.
2. **“How many / which documents do I have on Y?”** — Aggregating over documents requires counting documents. Chunk top-k counts chunks.

Route requests to the **right** strategy while preserving the existing pipeline (CPU preset, no LLM before retrieval, bilingual DE/EN, stage reporter).

We studied three production open-source implementations in source code: **LlamaIndex** (`RouterQueryEngine`, `DocumentSummaryIndex`), **Microsoft GraphRAG** (local/global search), **RAGFlow** (metadata filters + `doc_aggs`). We verified each row of the adopt/reject table below against actual project source.

## Decision

<a id="drei-routen-hinter-einem-regex-first-dispatcher"></a>

### Three routes behind a regex-first dispatcher

`resolveRoute(query, ctx)` ([router.ts](../../src/main/services/qa/router.ts)) chooses **purely heuristically** (regex and title token matching, no LLM call):

- **`corpus`** — “wie viele / welche Dokumente zu X” (how many / which documents on X) → answer from the `documents` table (Drizzle/PGlite) using a DE/EN template, **no LLM**.
- **`doc_summary`** — “fasse X zusammen” (summarize X) with a uniquely resolved target → cached whole-document summary as an uncited context preamble.
- **`retrieval`** — Default for every routing miss.

**Precedence: `corpus` > `doc_summary` > `retrieval`.** Corpus goes first because its gate is strictest (intent AND scope noun). Queries matching neither gate incur **no** extra DB round trip because `getDocuments` is lazy.

Routing misses **never raise errors or ask the LLM**. LlamaIndex's `RouterQueryEngine` throws `ValueError` on ambiguous selection. We deliberately fall back silently to `retrieval` because chunk retrieval always produces _something_, whereas a misroute replaces a real answer with a document list or the wrong summary. **False negatives cost less.**

### Multi-question messages (decomposition)

A message can contain distinct questions (“What is argon2id? And how many documents do I have on the vault?”). Three problems arise. (1) Routing chooses **one** winner for the message. The corpus regex matches the second half and silently drops the first question. (2) The dense embedder produces **one** vector across topics, a centroid matching none well. (3) Small local models often answer only the most prominent part.

`splitQuestions(query)` ([retrieval/heuristics.ts](../../src/main/services/retrieval/heuristics.ts)) splits messages **heuristically** (only at `?` boundaries, no LLM, safe on the hot path). Splitting only at `?` keeps “and”/“und” **within** a question intact (“Difference between X and Y?”, “How does X work and why?”). A false merge (current behavior) costs less than a false split. Two changes follow:

- **Router guard:** Compound messages bypass single-intent routes (corpus/doc_summary each answer _one_ thing) and go to `retrieval`.
- **Retrieval decomposition** ([RetrievalService](../../src/main/services/retrieval/RetrievalService.ts)): Retrieve each subquestion independently and fuse pools with RRF (same machinery as `multiQuery`, using heuristic subquestions in place of LLM-generated paraphrases). The model receives **one** combined context covering all topics and answers the entire message. Enabled by default (`decomposeQuestions`, opt out for evaluations), taking precedence over paraphrase expansion. **One** answer stream preserves the citation and streaming contract.

<a id="prompt-komposition--citation-vertrag-option-a"></a>

### Prompt composition and citation contract (option A)

Phase 1 overlapped with pinned documents (`dd62973`). Both prepend prompt content. The resolution (in [prompt.ts `buildPrompt`](../../src/main/services/llm/prompt.ts)):

```
[system] → [Context (pinned)] → [history] → [Context: summary-preamble → rag-hits] → [question]
```

- **Pinned section first** — Byte-stable across turns, enabling node-llama-cpp sequence alignment to reuse KV cache. Anything preceding it would invalidate this stable prefix each turn.
- **Summary preamble next, before RAG hits** — The resolved document and packing result vary per turn, so this belongs in the volatile region. Summaries go first there, with chunks absorbing budget overflow (GraphRAG fill order).

**Citations remain chunk-based (option A).** The summary supplies _uncited_ background (`buildSummaryPreamble`, no `[doc:X, chunk:Y]` header). Supplemental chunks from the same document provide citable evidence. Marker grammar, the `citations.chunkId` NOT NULL FK and renderer chips remain unchanged. Corpus answers cite each listed document via its **first chunk** (`[doc:X, chunk:firstChunkId]`), reusing the mechanism without a new StreamEvent.

<a id="per-dokument-summary-embedding-index-phase-3"></a>

### Per-document summary embedding index (phase 3)

Migration 0010 adds `documents.summary_embedding vector(1024)` and `summary_embedder_identity`. **No HNSW** — For hundreds of rows a sequential cosine scan costs less than index maintenance. The HNSW-indexed `chunks` is orders of magnitude larger.

- **Lazy and identity-aware** like chunk embeddings. NULL until idle backfill embeds an existing summary. `reindex_document` clears summary and embedding together. Changing embedders (different `embedderModelStem`) triggers purging and re-embedding.
- **Used for (a)** corpus topic detection (cosine ≥ 0.2 alongside title/summary ILIKE and chunk `doc_aggs`) and **(b)** optional hierarchical document prefiltering (`RetrievalOptions.docPrefilter`, **off by default**, evaluation-gated) for broad queries.

<a id="schlüsselparameter"></a>

### Key parameters

| Parameter             | Value              | Rationale                                                                                                                                      |
| --------------------- | ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| Title coverage gate   | `≥ 0.5`            | Fraction of title tokens (excluding extension) in the query. Filename titles (“TudosaDenys_Wochenbuch”) resolve, single generic tokens do not. |
| Title margin          | `best ≥ 2× second` | Below this, ambiguity triggers fallback. No OSS defaults available. Empirically fixed in `queryRoute.test.ts`.                                 |
| Corpus summary cosine | `≥ 0.2`            | RAGFlow's post-rerank similarity floor. Rejects unrelated hits while allowing different vocabulary.                                            |
| docPrefilter top-N    | `5`                | LlamaIndex drill-down `top_k`, raised from its brittle `1` default.                                                                            |
| CPU summary guard     | `> 2` windows      | For long documents on CPU, a cache miss sends `doc_summary` to `retrieval` (map-reduce would mean minutes of silence before the first token).  |

<a id="adopt--reject--was-aus-dem-oss-quelltext-übernommen-wurde"></a>

## Adopt / reject — lessons from open-source implementations

| Pattern                                                                       | Source               | Verdict    | Rationale (LokLM constraint)                                                                                                                                                                                                        |
| ----------------------------------------------------------------------------- | -------------------- | ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Explicit route functions behind a thin heuristic dispatcher                   | GraphRAG             | **adopt**  | GraphRAG has four explicit search modes and **zero** routers. Even the MS demo lets users choose. Our dispatcher fills a deliberately omitted layer without upstream pressure for an LLM before retrieval.                          |
| Regex shortcut for counts → typed query without LLM                           | RAGFlow              | **adopt**  | RAGFlow's `is_row_count_question` uses this in production (two-part regex → hardcoded `COUNT(*)`). LokLM's static `documents` schema allows typed Drizzle queries, superior to GraphRAG's LLM counting “top themes”.                |
| Summary as retrieval unit (DocumentSummaryIndex EMBEDDING mode)               | LlamaIndex           | **adopt**  | Almost identical to phase 3, with only the embedder on the hot path. A nullable vector column on `documents` replaces a separate vector store. The `chunks.documentId` FK already encodes `summary_id_to_node_ids`.                 |
| True document prefilter (same filter for BM25 and kNN)                        | RAGFlow              | **adopt**  | `WHERE document_id IN (...)` in the same SQL as tsquery/vector ORDER BY, already implemented by `searchChunks`. Required across new routes because filtering after fetching silently shrinks top-k.                                 |
| Distinct empty filter semantics (explicit → zero hits, inferred → unfiltered) | RAGFlow              | **adopt**  | User pins/filters matching nothing return zero. Inferred misses fall back to unfiltered retrieval because heuristic extraction often misses in DE/EN.                                                                               |
| Pinned document fallback on zero hits                                         | RAGFlow              | **adopt**  | Even when chunks miss the wording, a resolved document still gets a summary answer instead of “no results”.                                                                                                                         |
| Map-reduce over precomputed summaries for corpus answers                      | GraphRAG             | **adapt**  | Keep the idea of answering dataset-wide questions from summaries alone. Replace the cloud-oriented map phase (one LLM call per 12k batch, 32 concurrent, JSON) with embedding preselection and templated answers without LLM calls. |
| Title-first resolution with margin and embedding tiebreaker                   | RAGFlow / LlamaIndex | **adapt**  | RAGFlow never resolves targets from query text. LlamaIndex uses embeddings alone for `top_k=1`. LokLM uses title tokens first, checks the margin, then uses embeddings.                                                             |
| Token budgeting with summaries first                                          | GraphRAG             | **adapt**  | Pure arithmetic, zero runtime cost. Reserve pinned and summary budgets first. Chunks always absorb overflow.                                                                                                                        |
| Hot-path LLM selector (`RouterQueryEngine` + `BaseSelector`)                  | LlamaIndex           | **reject** | Violates regex/heuristics first and no LLM before retrieval. Even a small GGUF call adds seconds on CPU.                                                                                                                            |
| `ValueError` on ambiguity, no default engine                                  | LlamaIndex           | **reject** | Offline desktop routing misses must never surface as errors. Fall back silently to `retrieval`.                                                                                                                                     |
| Multiple selections and LLM answer fusion (`TreeSummarize`)                   | LlamaIndex           | **reject** | Doubles or triples LLM passes per query. Routes are mutually exclusive with deterministic precedence.                                                                                                                               |
| General LLM text-to-SQL aggregation (`use_sql` + retry/repair)                | RAGFlow              | **reject** | Up to three LLM calls before retrieval plus SQL injection safeguards for a static schema. Typed Drizzle queries cover count/list.                                                                                                   |
| LLM choice retriever (`ceil(n_docs/10)` LLM calls/query)                      | LlamaIndex           | **reject** | O(n_docs) LLM calls before retrieval take minutes on CPU. Embedding mode meets the same need.                                                                                                                                       |
| DRIFT-style iterative decomposition (~63 LLM calls/query by default)          | GraphRAG             | **reject** | Orders of magnitude over CPU budget. Our `docPrefilter` already uses the useful idea (top documents via summary embeddings, then chunks within them) without follow-up loops.                                                       |

**Three disagreements and our choices:**

- _Routing:_ LlamaIndex routes every query via LLM, GraphRAG has no router, RAGFlow prefers explicit routing plus a regex shortcut. → **GraphRAG/RAGFlow.**
- _Failure handling:_ LlamaIndex throws, RAGFlow degrades, GraphRAG returns fixed NO_DATA. → **RAGFlow graceful routing fallback and GraphRAG fixed localized refusal for zero-evidence corpus answers.**
- _“Which documents cover X?”:_ RAGFlow counts chunk hits (`doc_aggs`), LlamaIndex/GraphRAG use summary embeddings. → **Prefer summary embeddings (topic ≠ mention frequency), with `doc_aggs` fallback while lazy summaries are missing.**

<a id="hardening-adversariale-review-alle-findings-vor-commit-gefixt"></a>

## Hardening (adversarial review, all findings fixed before commit)

Review from three perspectives, with each finding checked against source, identified issues including:

- **ILIKE escaping:** A handcrafted Postgres array literal swallowed the escape backslash, so a bare `%` topic token matched every document. Fixed with bound `sql` parameters.
- **Pin fallback respects source focus:** Pinned documents outside the `activeDocumentIds` selection no longer become summary targets.
- **Corpus regex SCOPE_TAIL:** Blocks possessive + content auxiliary (“how many documents **does chapter 3 mention**” → `retrieval`).
- **Slice citations before filtering** to mirror the rendered list without phantom citations beyond the cap. **Topic-free counts** say “Auswahl” (selection) instead of “Workspace” under source focus. **tokensPerSec** is null for one-token corpus turns.

## Consequences

**Benefits**

- “Summarize X” and “how many documents on Y” receive correct answers without changing chunk retrieval.
- Corpus answers are exact (typed SQL without an LLM paraphrasing numbers) and cheap (cached summaries beat the old topK-12 latency).
- Regex stays first on the hot path. Each new LLM/embedder interaction has a guard and graceful fallback.
- `routing: false` (like pinning topK) lets evaluations/tests use the plain pipeline.

**Costs**

- **Background summary _generation_ deliberately omitted.** On-demand summaries (Library action / doc_summary route), inline embedding and idle embedding backfill populate the index. Generating summaries for untouched documents needs chat activity checks to avoid monopolizing the only LLM worker. Deferred consistent with SummarizationService's “deliberately NOT at ingest” principle.
- **Lazy summary embeddings** — Before backfill the corpus route uses ILIKE + `doc_aggs`, robust by design but initially weaker at detecting topics.
- **Ambiguous scope nouns limit regex** — “how many notes are in a C major scale” remains a possible musical false positive because “are in” also occurs in the legitimate “how many documents are in this workspace”. Deliberately avoid overtightening.
- More QAService/RetrievalService paths require more tests and auditing.

## Open Questions

- **GPU background summary generation** (idle throttling, chat activity checks) follows once activity coordination exists.
- **docPrefilter default** — Currently off. Evaluate separately (A/B against flat retrieval in the evaluation suite) before considering a change.
- **Opt-in LLM fallback classifier** (flag like `multiQuery`, off in CPU preset) for regex misses. Research covers LlamaIndex selector prompt structure and GBNF-constrained output. Implementation pending.
