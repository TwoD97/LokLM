<a id="evidence--wikipedia-survival-rag-eval-session-2026-06-13"></a>

# Evidence — Wikipedia survival RAG evaluation (session 2026-06-13)

We built and measured the corpus during this session. All figures come from actual runs on Intel i9-9900K + RTX 5090 (32 GB VRAM).

<a id="korpus-konstruktion"></a>

## Corpus construction

- English Wikipedia via `prop=extracts&explaintext=1` (MediaWiki action API) provides clean plain text without OCR or PDF/HTML parsing. License CC BY-SA 4.0.
- A small plain-text slice represents the target audience’s #1 Tier 1 dataset (Kiwix Wikipedia ZIM) without requiring the full 110 GB ZIM. Its license matches the committed `xquad-de`.
- 50 articles cover 5 survival/reference topics (10 each), first-aid, water-food, disease-sanitation, wilderness-navigation and rebuild-tech.
- We removed trailing sections (References/External links/See also/…) and normalized whitespace.
- `fixed-512-64` (512-character windows, overlap 64) yielded **2939 chunks** (haystack).
- Scripts include `tests/evals/synth/fetch-wikipedia-corpus.ts`, `prep-gen-batches.ts`, `assemble-wiki-dataset.ts` and `inspect-dataset.ts`. Provenance in `tests/evals/data/corpora/wikipedia-survival/manifest.json`.

<a id="fragen-generierung-multi-agent"></a>

## Multi-agent question generation

- Agents generated and adversarially verified **1255 focused factual questions**.
- For each batch (≈15 chunks), 1 generator (Opus) writes candidates with exact `answerSpan`. Then 1 **independent** adversarial verifier checks each question against its source for grounding, self-containment, clarity and substance beyond title trivia, rejecting doubtful cases.
- 1322 candidates → **1255 retained** (~5% rejected), with 112 verifier/generator agents across topics.
- Retained counts were first-aid 192, water-food 258, disease-sanitation 267, wilderness-navigation 251 and rebuild-tech 287.
- The schema matches `xquad-de` / `focused-260q` with `{chunkId, question, intent:'focused',
requiredChunkIds:[chunkId], meta:{theme}}`. The judge scores directly against chunk text, so no gold answer string is needed.
- Dataset `tests/evals/data/datasets/wikipedia-survival-1255q-2026-06-13T11-42-44.json`.

<a id="korpus-statistik"></a>

## Corpus statistics

- 2939 chunks total with **869 referenced** by questions and **2070 distractors** retained in the haystack as in xquad-de.
- Assembly validation found 0 bad lines, **0 unknown IDs** and 0 duplicates. Integrity checks found 0 dangling required references and 0 missing chunkId values.

<a id="validierung"></a>

## Validation

- The real `evalRunner` loaded and scored the dataset without errors (fake-stub smoke test, `evals:run`, n=1255).
- Manual cross-topic sampling found all sampled questions grounded, specific and self-contained (e.g. typhoid vaccine strain Ty21a, severe sepsis definition, net metering, triple bowline, CO₂ leavening).

<a id="retrieval-ergebnisse-real--gpu-placement"></a>

## Retrieval results (real models, GPU placement)

The full run covers all 1255 questions and 2939 chunks with bge-m3 (Q4_K_M) and bge-reranker-v2-m3 (Q4_K_M, pool=50 dense candidates). Recall assumes one relevant result (gold = 1 chunk).

| Metric    | dense (bge-m3, no reranking) | dense + rerank (bge-reranker-v2-m3) |
| --------- | ---------------------------: | ----------------------------------: |
| recall@1  |                        0.552 |                           **0.844** |
| recall@5  |                        0.714 |                           **0.894** |
| recall@10 |                        0.758 |                           **0.894** |
| MRR       |                        0.623 |                           **0.867** |
| nDCG@10   |                        0.656 |                           **0.874** |

Preliminary validation (250 stride-sampled questions, dense without reranking) agrees with the full run at recall@1 0.544, recall@5 0.688, recall@10 0.744, MRR 0.615 and nDCG@10 0.646.

### Interpretation

- Random recall@1 ≈ 1/2939 ≈ 0.0003. Dense bge-m3 reaches 0.552, indicating precise, grounded retrieval targets.
- Reranking raises recall@1 from 0.552 → 0.844 (+0.292). Reranked recall@5 = recall@10 = 0.894 marks the **dense top-50 ceiling** because reranking can only reorder those candidates. Dense retrieval includes the gold chunk in the top 50 for 89.4% of questions and reranking promotes it to first for 84.4% of all questions.
- Most of the ~11% misses are genuinely difficult. Overlapping 512-character chunks share answer text, making the gold chunk compete with neighbors (a single-relevant scoring artifact).

## Timing + Caveats

- GPU warm-up took 3.6 s, embedding 2939 chunks **48.7 s**, querying and reranking 1255 questions **1052 s** (~17.5 min serially, 1255 query embeddings and 1255 reranking calls).
- `EmbedderBridge.embedBatch` embeds **serially** because node-llama-cpp lacks a batch API. CPU bge-m3 takes ≈ 1.5 s/chunk, exceeding 70 min for 2939 chunks with thermal throttling under sustained load (i9-9900K). This matters for users with large CPU libraries.
- **GPU placement checks correctness and quality.** Production defaults to CPU embedding. Representative CPU timings need a separate `evals:sweep --no-llm` run.

<a id="offene-erweiterungen"></a>

## Open extensions

- German corpus (requires a separate `TOPICS_DE` title list).
- Broad/summary intents (schema and judge already support both, see adaptive-topk).
- A reranking pool > 50 should raise the recall ceiling further.
