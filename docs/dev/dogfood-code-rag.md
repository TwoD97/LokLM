<a id="dogfood-loklm-codebase-als-code-rag-testkorpus-standard--pro"></a>

# Dogfooding: LokLM as a code RAG test corpus (Standard + Pro)

Index our repository as a Codebase workspace and test the code RAG pipeline
with real questions. Lite lacks codebase indexing
(`isCodebaseIndexingEnabled()` in `src/main/services/tier/TierMarker.ts`), but the retrieval
fixes (BM25 bridge, floor, trace) apply to the shared pipeline.

## Setup

1. **Emulate a tier:** `pnpm dev --standard` or `pnpm dev --pro` (sets `LOKLM_TIER`).
   Since 0.6.5 the English translation variant uses the **resident LLM**
   (Standard + Pro, no MADLAD VRAM) and appears in the trace under `variants`.
   Exceptions include Lite (iGPU latency), CPU preset (no extra LLM pass) and Codebase
   workspaces with multi-query expansion enabled (line 1 already contains the translation).
2. **Enable tracing:** Set `LOKLM_RETRIEVAL_TRACE=1` in the environment to write one
   JSON line per retrieval to `<logs>/retrieval.log` (queries, variants,
   candidate IDs, scores, floor drops, final top K, never chunk text).
3. **Create a workspace:** Choose Codebase and add the LokLM repository
   as a sync folder. **Important:** Rebuild existing indexes before testing
   (reindex/resync). Only post-fix breadcrumbs contain repository-relative
   paths. Older indexes contain filenames alone, breaking role penalties.
4. After each question check `retrieval.log` for top-K files, their roles and
   whether the floor discarded candidates.

<a id="erwartung-pro-frage"></a>

## Expected results per question

Score whether the **target file reaches top K** (retrieval) and the **answer correctly
names the file/class** (generation). Beware self-reference. Evaluation/test files
(`tests/evals/code/debugQuery.ts`, fixtures) contain many questions verbatim.
The role fix should demote them as `eval`/`test`. If they
still win, check in `retrieval.log` that `heading_path[0]` is actually the relative path.

<a id="fragenkatalog-chat-deutsch--der-produktions-normalfall"></a>

## Chat questions (German, typical production usage)

Submit the German text exactly. Plain-language questions without identifiers test the bridge, lay boost and code quota.

| #   | German prompt                                                    | English meaning                                                | Expected file                                   |
| --- | ---------------------------------------------------------------- | -------------------------------------------------------------- | ----------------------------------------------- |
| 1   | Was macht die auth klasse?                                       | What does the auth class do?                                   | `src/main/services/auth/AuthService.ts`         |
| 2   | Wie kommen Benutzer in die App und was passiert bei Inaktivität? | How do users enter the app and what happens during inactivity? | `AuthService.ts`                                |
| 3   | Wie findet die App die richtigen Stellen in meinen Dateien?      | How does the app find relevant passages in my files?           | `retrieval/RetrievalService.ts`                 |
| 4   | Welche Klasse zerlegt Dokumente in Chunks?                       | Which class splits documents into chunks?                      | `documents/DocumentService.ts` (+ `chunker.ts`) |
| 5   | Wo sind Datenbankschema und Migrationen definiert?               | Where are the database schema and migrations defined?          | `db/sqlite/schema.sql.ts` / `WorkspaceDb.ts`    |
| 6   | Wie funktioniert die Volltextsuche?                              | How does full-text search work?                                | `db/sqlite/WorkspaceDb.ts`                      |
| 7   | Welche Klasse speichert die Einstellungen?                       | Which class saves settings?                                    | `settings/SettingsService.ts`                   |
| 8   | Woher weiß die App, welche Edition installiert ist?              | How does the app know which edition is installed?              | `tier/TierMarker.ts`                            |
| 9   | Wie wird ein Ordner synchron gehalten?                           | How is a folder kept in sync?                                  | `documents/FolderSyncService.ts`                |
| 10  | Wie übersetzt die App offline?                                   | How does the app translate offline?                            | `translation/TranslationService.ts`             |

Identifier questions test symbol boosting and identifier preservation during expansion.

| #   | German prompt                                           | English meaning                                      | Expected file                         |
| --- | ------------------------------------------------------- | ---------------------------------------------------- | ------------------------------------- |
| 11  | Was macht RetrievalService.search Schritt für Schritt?  | What does RetrievalService.search do step by step?   | `RetrievalService.ts`                 |
| 12  | Wie funktioniert readTierMarker?                        | How does readTierMarker work?                        | `TierMarker.ts`                       |
| 13  | Wo wird isCodebaseIndexingEnabled konsumiert?           | Where is isCodebaseIndexingEnabled used?             | `TierMarker.ts` + callers             |
| 14  | Was macht fuseRrf mit den beiden Trefferlisten?         | What does fuseRrf do with the two hit lists?         | `retrieval/rrf.ts`                    |
| 15  | Warum ist effectiveRerank in Codebase-Workspaces false? | Why is effectiveRerank false in Codebase workspaces? | `RetrievalService.ts` (Fix A comment) |

Role/routing questions test fileRole demotion and test intent.

| #   | German prompt                                   | English meaning                                          | Expected result                                      |
| --- | ----------------------------------------------- | -------------------------------------------------------- | ---------------------------------------------------- |
| 16  | Wie wird die Retrieval-Heuristik getestet?      | How is the retrieval heuristic tested?                   | Test intent → `heuristics` tests over implementation |
| 17  | Wie funktioniert die auth klasse?               | How does the auth class work? (Exact evaluation string!) | `AuthService.ts` must beat `debugQuery.ts`           |
| 18  | Zeig mir die Architektur der Retrieval-Pipeline | Show me the retrieval pipeline architecture              | Documentation intent → ADRs/docs may win             |

Database compound nouns test bridge robustness.

| #   | German prompt                                      | English meaning                                | Expected file                     |
| --- | -------------------------------------------------- | ---------------------------------------------- | --------------------------------- |
| 19  | Wo wird das Datenbankschema angelegt?              | Where is the database schema created?          | `schema.sql.ts`                   |
| 20  | Gibt es eine Schemamigration für alte Datenbanken? | Is there a schema migration for old databases? | `WorkspaceDb.ts` (guarded ALTERs) |
| 21  | Welche Tabelle speichert die Sync-Ordner?          | Which table stores sync folders?               | `schema.sql.ts` (`sync_folders`)  |

<a id="messbarer-regressionstest-ohne-app"></a>

## Measurable regression test (without the app)

```powershell
# 1. Build the corpus (file traversal only, no model). Include tests/ to capture
# the self-reference trap (debugQuery.ts fixtures):
pnpm exec tsx tests/evals/code/buildCorpus.ts --roots src,tests,docs

# 2. EN baseline + DE set (loads Qwen3 embedder, first run builds vector cache):
pnpm exec tsx tests/evals/code/run.ts --embedder-path models/Qwen3-Embedding-0.6B-Q8_0.gguf
pnpm exec tsx tests/evals/code/run.ts --embedder-path models/Qwen3-Embedding-0.6B-Q8_0.gguf --queries loklm-de.json

# 3. Single-query trace (requires the vector cache from step 2):
pnpm exec tsx tests/evals/code/debugQuery.ts "was macht die auth klasse"

# Quick wiring check without a model: --fake
pnpm exec tsx tests/evals/code/run.ts --fake --queries loklm-de.json
```

The German set (`tests/evals/data/code-queries/loklm-de.json`, 16 targets × 5
phrasings) provides the first German-to-code recall measurement.
None existed before these fixes.
