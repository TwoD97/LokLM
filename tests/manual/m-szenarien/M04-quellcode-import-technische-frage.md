<a id="m4---quellcode-datei-importieren--technische-frage-zur-codebase"></a>

# M4 - Import source code and ask a technical question about the codebase

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Import / Chat              |
| Work package        | AP-T.3 (M4)                |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that the app imports and indexes a **source file** and correctly answers a **technical question about the codebase** with a citation. This tests text ingestion with encoding detection and the use of code as a knowledge source.

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The user is logged in.
- A workspace exists and is active.
- A source file contains clearly identifiable code, such as a `.ts` or `.py` file with a clearly named function.
- The language model is loaded.

<a id="testdaten"></a>

## Test data

The German question asks what the function does and which parameters it expects.

| Field           | Value                                                                |
| --------------- | -------------------------------------------------------------------- |
| File to import  | `beispiel.ts` (or another source file)                               |
| Example content | A function with a unique name and clear purpose                      |
| Test question   | “Was macht die Funktion `<name>` und welche Parameter erwartet sie?” |
| Expected source | `beispiel.ts`                                                        |
| Requirement     | The answer should reflect the actual code.                           |

<a id="schritte"></a>

## Steps

1. Open the active workspace.
2. Start the import and choose the source file.
3. Wait for import and indexing to finish.
4. Switch to chat.
5. Enter the technical question about the imported file.
6. Send the message.
7. Wait for the complete answer.
8. Check whether the answer describes the code correctly.
9. Check whether the citation points to the imported source file.
10. Click the citation and verify the location.

<a id="erwartet"></a>

## Expected results

1. The workspace opens without errors.
2. The app accepts the source file for import.
3. Import succeeds and the file appears as indexed.
4. Chat is usable.
5. The technical question displays correctly.
6. The message is sent and appears in the history.
7. The answer loads completely.
8. The answer describes the code accurately without hallucinations.
9. At least one citation references the source file.
10. Clicking the citation opens or highlights the relevant passage.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                 | Result  |
| ------------------------------------- | ------- |
| Source file imported successfully?    | Pending |
| Indexing complete?                    | Pending |
| Answer describes the code correctly?  | Pending |
| Citation references the right file?   | Pending |
| Citation clickable and passage opens? | Pending |
| Any error messages?                   | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots:
- Known issues:
- File / function used:
- Response time:
