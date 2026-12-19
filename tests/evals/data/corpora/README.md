<a id="eval-corpora"></a>

# Evaluation corpora

These larger, real-world corpora supply both the search space and the ground truth for RAG evaluations. Alongside the short hand-written texts in `sample-docs/` and synthetic distractors in `libraries/`, they provide reference texts from external sources with clear licenses. They approximate the Kiwix ZIMs, manuals and reference works a LokLM user might load.

<a id="wikipedia-survival--offline-survivalreferenz-wissen"></a>

## `wikipedia-survival/` — offline survival and reference material

This curated plain-text subset of English Wikipedia covers survival and practical skills (first aid, water and food, disease and sanitation, wilderness navigation, and technology for rebuilding). It represents the LokLM audience's top Tier 1 dataset (Kiwix Wikipedia ZIM) as clean plain text without the full 110 GB ZIM.

- **License** — CC BY-SA 4.0 (Wikipedia contributors). This matches the license of the `xquad-de` dataset already in the repository.
- **Retrieval** — The MediaWiki action API with `prop=extracts&explaintext=1` avoids OCR, PDF parsing and HTML clutter. Trailing sections such as References and External links are removed.
- **Provenance** — For attribution, `manifest.json` and `chunks.json.source` record each article's title, pageid, URL and retrieval time.

<a id="dateien"></a>

### Files

```
wikipedia-survival/
  <docId>.txt        one cleaned plain-text article (docId = title-slug)
  chunks.json        { source, chunker, byTheme, articles, chunks[] }
  manifest.json      provenance only (source + byTheme + articles)
```

`chunks.json.chunks` contains the entire search space (all chunks from all articles, 512/64-character windows, `fixed-512-64`). Questions in the final dataset reference only some chunks. The others remain as distractors, following the `xquad-de` convention.

<a id="aktueller-build--datasetswikipedia-survival-1255q-json"></a>

### Current build → `datasets/wikipedia-survival-1255q-*.json`

|                                     |                                                                                                        |
| ----------------------------------- | ------------------------------------------------------------------------------------------------------ |
| articles                            | 50 (10 per topic, `--max-articles 10`)                                                                 |
| chunks (haystack)                   | 2939                                                                                                   |
| questions (focused, agent-verified) | 1255                                                                                                   |
| referenced chunks / distractors     | 869 / 2070                                                                                             |
| topics                              | first-aid 192 , water-food 258 , disease-sanitation 267 , wilderness-navigation 251 , rebuild-tech 287 |

A multi-agent workflow used one generator and one independent adversarial verifier per chunk batch (Opus). Across all topics, verification retained 1255 of 1322 candidates (about 5% rejected). Each question is self-contained, factual and verified against its source chunk. The judge scores against the chunk text directly, so no separate gold answer is needed.

<a id="pipeline-regenerieren"></a>

## Regenerating the dataset

```bash
# 1. Build the corpus (all topics, up to 10 articles each)
tsx tests/evals/synth/fetch-wikipedia-corpus.ts --max-articles 10

# 2. Sample good chunks and write generation batches
tsx tests/evals/synth/prep-gen-batches.ts --per-theme 200 --batch-size 15

# 3. Generate questions and verify them adversarially (multi-agent workflow,
#    one run per topic — see index.json for batch paths)

# 4. Verified JSONL + corpus → dataset.json
tsx tests/evals/synth/assemble-wiki-dataset.ts

# 5. Spot check and integrity check
tsx tests/evals/synth/inspect-dataset.ts tests/evals/data/datasets/wikipedia-survival-<N>q-<stamp>.json
```

Only step 3 is nondeterministic (LLM agents). Question generation runs in parallel, one agent per chunk batch. An independent adversarial verification stage checks each question against its source chunk for grounding, self-containment and clarity, discarding doubtful cases. Output goes to `tests/evals/data/staging/wiki-gen/<theme>/verified/`.
