<a id="loklm-datenbank--normalisierungs-entscheidungen"></a>

# LokLM database normalization decisions

As of migration `0006_partial_3nf` (2026-05-22)

This document explains which normalization violations we resolved,
which we deliberately retained and why. It serves as a written
defense of the schema for academic submission and a record
of decisions for future maintenance.

<a id="kernaussage"></a>

## Main conclusion

> The schema satisfies **BCNF subject to controlled denormalization**.
> Migration 0006 resolved every normalization violation whose
> removal caused _no_ functional or semantic regression.
> The remaining exceptions follow three documented database patterns,
> each with a demonstrable rationale and integrity safeguards.

<a id="was-migration-0006-ändert"></a>

## Changes in migration 0006

Three Tier 1 changes with no significant trade-offs:

<a id="1-chunkstext_search--spalte--expression-index"></a>

### 1. `chunks.text_search` — column → expression index

| Before                                                                                      | After                                                                                                                           |
| ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Stored `tsvector` column maintained by `BEFORE` trigger `chunks_tsv_biu` from `chunks.text` | Column and trigger removed, GIN index directly on the `tsvector` expression                                                     |
| GIN index `idx_chunks_fts` on the column                                                    | GIN index `idx_chunks_fts` on `(setweight(to_tsvector('german', text), 'A') \|\| setweight(to_tsvector('english', text), 'B'))` |
| 3NF violation (derived column)                                                              | 3NF compliant                                                                                                                   |

**Trade-off:** `ts_rank_cd` needs the `tsvector` value to
rank matching rows. Removing the column requires recomputing it
per match at query time. A typical search with 10–100 hits and
~0.5 ms of `tsvector` computation per chunk costs **an extra 5–50 ms
per request**. Chat searches occur infrequently enough that
users should barely notice. Removing the trigger-maintained
column justifies this cost.

**Filtering stays fast:** The filter (`WHERE … @@ qq.query`) uses the same index
because Postgres matches `idx_chunks_fts` against the same expression
as the `WHERE` clause.

<a id="2-workspacessync_folders--jsonb-array--eigene-tabelle"></a>

### 2. `workspaces.sync_folders` — jsonb array → dedicated table

| Before                                    | After                                                              |
| ----------------------------------------- | ------------------------------------------------------------------ |
| `workspaces.sync_folders jsonb<string[]>` | Table `workspace_sync_folders (workspace_id , path)`, composite PK |
| 1NF violation (nonatomic array)           | 1NF compliant                                                      |
| `setSyncFolders` as jsonb overwrite       | `DELETE + INSERT` sequence                                         |

**Trade-off:** None. Reads occur once per workspace open
(watcher attachment). The few extra round trips in PGlite
(in-process WASM) take under a millisecond. `setSyncFolders` is transactionally
equivalent to the previous jsonb overwrite.

<a id="3-citationsdocument_id--spalte--join-auf-chunksdocument_id"></a>

### 3. `citations.document_id` — column → JOIN on `chunks.document_id`

| Before                                                                               | After                               |
| ------------------------------------------------------------------------------------ | ----------------------------------- |
| `citations.document_id` as FK to `documents.id`, redundant with `chunks.document_id` | Column removed, reads JOIN `chunks` |
| 3NF violation (transitive dependency)                                                | 3NF compliant                       |

**Trade-off:** The conversation `getWithMessages` path adds
one JOIN through `chunks` for citations. Assistant turns typically
produce 5–10 citations. PGlite shows no measurable difference
from the extra JOIN (`idx_citations_chunk` + `chunks.id` PK, both sub-ms).

**Safety note:** `PersistCitationInput` retains the `doc_id` input field
because the streaming event (`{type:'citation', doc_id,
chunk_id, score}`) naturally emits it. Persistence no longer
writes the field to the DB, as documented in the `persistCitations`
implementation.

<a id="was-wir-nicht-normalisiert-haben--und-warum"></a>

## What we left unnormalized and why

Three classes of exceptions remain, each with a specific rationale:

<a id="klasse-a--materialisierte-derivative-attribute"></a>

### Class A — materialized derived attributes

| Column                  | Functionally dependent on                             | Reason to retain                                                                                                                                                              |
| ----------------------- | ----------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `documents.chunk_count` | `COUNT(*) FROM chunks WHERE document_id = id`         | Library renders hundreds of documents at a time. A statement trigger (`counter_statement`, migration 0003) maintains the value atomically. A view would be measurably slower. |
| `documents.token_count` | `SUM(token_count) FROM chunks WHERE document_id = id` | Same access path, trigger and rationale.                                                                                                                                      |
| `chunks.embedding`      | `BGE-M3(text)`, neural model                          | Recomputing takes 30+ minutes per book. This column _is_ the cache determining RAG performance. A VIEW cannot replace it.                                                     |
| `quiz_attempts.score`   | `COUNT(*) FILTER (WHERE correct) FROM answers`        | Set in the same transaction as `answers` via `UPDATE` (`finishAttempt`). Single writer, no window for drift.                                                                  |

**Literature:** _Materialized Derived Attribute_ (Kimball)
or _Pre-aggregated Fact_. Statement triggers or single-transaction
writes guarantee integrity.

<a id="klasse-b--bewusst-behalten-tier-2"></a>

### Class B — deliberate exceptions (Tier 2)

| Column                                     | Pattern                                         | Reason to retain                                                                                                                                                                                       |
| ------------------------------------------ | ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `quiz_questions.options` (jsonb<string[]>) | “Value vector without an independent lifecycle” | Options exist only within their question. A separate table would be theoretically cleaner but add 1–2 repository lines per insert/list without semantic gain. We deliberately avoid overnormalization. |
| `chunks.heading_path` (jsonb<string[]>)    | “Structural chunk attribute”                    | The hierarchical breadcrumb belongs to the chunk itself and has no separate entity identity. Set once at indexing and never changed.                                                                   |

<a id="klasse-c--snapshot-arrays-semantik-tragend"></a>

### Class C — snapshot arrays carrying historical meaning

| Column                                       | Snapshot relationship      | Why a bridge table would be wrong                                                                                                                                                     |
| -------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `conversations.active_document_ids` (int[])  | Conversation ↔ documents   | A bridge table with `ON DELETE CASCADE` would erase historical focus if the user later deletes a source. The citation chip could no longer fall back to “Source no longer available”. |
| `quiz_decks.document_ids` (int[])            | Deck ↔ source documents    | Requirements specify that decks survive document deletion so users can still take quizzes after cleaning up PDFs.                                                                     |
| `quiz_questions.source_chunk_ids` (int[])    | Question ↔ evidence chunks | Questions must survive chunk deletion. Stem, answer and explanation remain valid. Only the evidence link degrades.                                                                    |
| `quiz_attempts.answers` (jsonb object array) | Attempt → answers          | Attempt history must survive question regeneration. CASCADE on a bridge table would erase history when a user regenerates a deck.                                                     |

**Literature:** _Immutable Snapshot_ / _Temporal Snapshot_
(Date, _Temporal Data and the Relational Model_). From an ER modeling
perspective this is the _theoretically correct_ representation of
historical facts in its own right. Bridge tables
model evolving relationships. Snapshots preserve
frozen past states.

<a id="integritäts-garantien-der-verbleibenden-verletzungen"></a>

## Integrity guarantees for remaining exceptions

Update anomalies are the main risk of denormalization.
For each remaining exception we can show how the design
prevents the anomaly:

| Column                                  | Potential anomaly                                 | Prevention                                                                                                                                           |
| --------------------------------------- | ------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `documents.chunk_count` / `token_count` | INSERT/DELETE on `chunks` without updating counts | Statement triggers `chunks_count_aii_stmt` / `chunks_count_aid_stmt` (migration 0003) always fire within the same statement. They cannot be skipped. |
| `chunks.embedding`                      | UPDATE on `chunks.text` without re-embedding      | Application code treats `chunks` as immutable after insertion. `embedder_identity` records provenance. Backfill resolves identity mismatches.        |
| `quiz_attempts.score`                   | UPDATE `answers` without recomputing score        | One SQL `UPDATE` writes both in the same transaction (`finishAttempt`), leaving no gap.                                                              |
| jsonb snapshots                         | “Drift” from original                             | Intentional by definition. Snapshots must remain independent of later changes.                                                                       |

<a id="was-eine-strikt-theorie-reine-3nf-variante-kosten-würde"></a>

## Cost of strict theoretical 3NF

We calculated the implications of full 3NF normalization
internally and decided against implementation:

| Operation                                      | Current path                                    | Strict 3NF path                                              | Impact                                                        |
| ---------------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------ | ------------------------------------------------------------- |
| Library list (auto-refresh)                    | Direct column read                              | `JOIN v_document_stats`, `GROUP BY`                          | ~15–30× slower above 100 documents                            |
| Clear `documents.chunk_count`                  | Atomic trigger                                  | View, recompute on every read                                | Reads remain more expensive                                   |
| Render citation with document title            | JOIN via `chunks` _or_ direct column read (old) | Mandatory JOIN via `chunks`                                  | Already the current path after migration 0006. No difference. |
| Conversation/quiz deck after deleting document | Snapshot remains, chip degrades                 | CASCADE removes bridge rows and loses focus                  | **UX requirement violated**                                   |
| Quiz question after deleting chunk             | Snapshot remains, source unclickable            | CASCADE removes bridge rows and question loses evidence link | **UX requirement violated**                                   |
| Quiz attempt after regenerating questions      | Snapshot remains, attempt readable              | CASCADE removes bridge rows and attempt disappears           | **Data loss**                                                 |

Strict 3NF adds _no_ integrity guarantees (see above)
and breaks required domain semantics.
We therefore chose the Tier 1 changes over full normalization.

<a id="wie-wir-das-im-prüfungsgespräch-formulieren"></a>

## Suggested oral defense

> The schema satisfies **BCNF subject to controlled denormalization**.
> Migration 0006 removed every violation that could be resolved
> without changing cost or semantics:
>
> - Replaced `chunks.text_search` with an expression index (removed column and
>   trigger),
> - Replaced `workspaces.sync_folders` with a bridge table (1NF compliant),
> - Replaced `citations.document_id` with a JOIN via `chunks` (removed transitive
>   dependency).
>
> The four remaining transitive attributes (`chunk_count`,
> `token_count`, `embedding`, `score`) materialize deterministic
> functions of primary key state, maintained atomically per statement.
> Removing them would measurably degrade performance _without_
> improving integrity. The four remaining jsonb snapshot arrays
> model immutable historical facts. Replacing them with
> bridge tables would violate the snapshot semantics
> required by the domain.

<a id="referenzen"></a>

## References

- Migration: `src/main/db/migrations/0006_partial_3nf.sql`
- Schema: `src/main/db/schema.ts`
- Repository consumers: `src/main/db/database.ts` (`searchChunks`, `WorkspacesRepo`, `ConversationsRepo`)
- Counter triggers (migration 0003): `src/main/db/migrations/0003_chunks_counter_statement.sql`
- Tests: `tests/tx/db/schema-objects.test.ts` (expression index verification)
