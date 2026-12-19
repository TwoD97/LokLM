<a id="m3---markdown-datei-importieren--englische-frage-bilingual"></a>

# M3 - Import Markdown and ask a question in English (bilingual)

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Import / Chat              |
| Work package        | AP-T.3 (M3)                |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that the app imports and indexes a **German** Markdown file and retrieves relevant content with citations for an **English** question. This checks **bilingual retrieval** using German-English full-text and vector search.

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The user is logged in.
- A workspace exists and is active.
- A Markdown test file contains clearly identifiable **German** content, such as a short passage on a specific topic.
- The language model is loaded (status badge “geladen”) so it produces a natural-language answer instead of fallback synthesis.

<a id="testdaten"></a>

## Test data

| Field              | Value                                                                   |
| ------------------ | ----------------------------------------------------------------------- |
| File to import     | `test-bilingual.md` (German content)                                    |
| Example content    | A paragraph containing a clearly verifiable German statement            |
| Test question (EN) | An English question answered only in the German `.md` file              |
| Expected source    | `test-bilingual.md`                                                     |
| Requirement        | The answer must be correct across languages (EN question, DE document). |

<a id="schritte"></a>

## Steps

1. Open the active workspace.
2. Start the import and choose `test-bilingual.md`.
3. Wait for import and indexing to finish.
4. Switch to chat.
5. Type the test question **in English**.
6. Send the message.
7. Wait for the complete answer.
8. Check that the answer matches the German source.
9. Check that at least one citation references `test-bilingual.md`.
10. Click the citation and check that the correct passage opens.

<a id="erwartet"></a>

## Expected results

1. The workspace opens without errors.
2. The app accepts the Markdown file for import.
3. Import succeeds and the file appears as indexed.
4. Chat is usable.
5. The English question appears correctly in the input field.
6. The message is sent and appears in the history.
7. The answer loads completely.
8. The answer is factually correct despite the different languages of the question (EN) and document (DE).
9. At least one citation references `test-bilingual.md`.
10. Clicking the citation opens or highlights the relevant passage.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                  | Result  |
| -------------------------------------- | ------- |
| Markdown import successful?            | Pending |
| Indexing complete?                     | Pending |
| Answer correct across languages?       | Pending |
| Source points to the right `.md` file? | Pending |
| Citation clickable and passage opens?  | Pending |
| Any error messages?                    | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots:
- Known issues:
- Question used (EN) / document passage (DE):
- Response time:
