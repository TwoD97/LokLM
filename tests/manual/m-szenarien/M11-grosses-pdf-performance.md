<a id="m11---100-seiten-pdf--indexierung--performance-dokumentiert"></a>

# M11 - Document indexing and performance for a PDF of 100+ pages

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Import / Performance       |
| Work package        | AP-T.3 (M11)               |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that the app imports and indexes a **large PDF (100+ pages)** while remaining stable and usable. Record **performance** including import duration, indexing duration and time to the first response.

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The user is logged in.
- A workspace exists and is active.
- A PDF of **at least 100 pages** is ready.
- The device specifications (RAM, CPU, GPU/VRAM) are available to record because performance depends on hardware.

<a id="testdaten"></a>

## Test data

| Field               | Value                                            |
| ------------------- | ------------------------------------------------ |
| File to import      | `gross.pdf` (≥ 100 pages)                        |
| Page count          | (record actual page count)                       |
| File size           | (record in MB)                                   |
| Chunk configuration | Default (size 2000 / overlap 200) unless changed |
| Test question       | A question answered in the PDF                   |
| Hardware profile    | (HW-1 / HW-2 / …)                                |

<a id="schritte"></a>

## Steps

1. Open the active workspace.
2. Start the import and choose the large PDF. **Record the start time.**
3. Watch for progress indicators such as a page or chunk counter.
4. Wait for indexing to finish. **Record the end time.**
5. Check that the interface remains responsive during import.
6. After completion, check that the document appears fully indexed.
7. Ask a question answered in the PDF. **Record the response time.**
8. Check that the answer is correct and cites the PDF.
9. Optionally monitor approximate memory and CPU usage during import in Task Manager.
10. Record all measurements under Notes.

<a id="erwartet"></a>

## Expected results

1. The workspace opens without errors.
2. The app accepts the large PDF and the start time is recorded.
3. Progress is visible without an apparent freeze or lack of feedback.
4. Indexing succeeds and the end time is recorded.
5. The interface remains usable or clearly indicates loading during import.
6. The document appears fully indexed.
7. The question can be asked and the response time is recorded.
8. The answer is correct and cites the PDF.
9. There is no crash, “Out of Memory” error or data corruption.
10. Import duration, indexing duration and response time are documented.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                | Result  |
| ------------------------------------ | ------- |
| 100+ page PDF imported successfully? | Pending |
| Progress visible?                    | Pending |
| Interface usable during import?      | Pending |
| Indexing complete?                   | Pending |
| Answer correct and PDF cited?        | Pending |
| No crash or out-of-memory error?     | Pending |
| Performance documented?              | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots (progress, completed indexing and answer with citation):
- Known issues:

### Performance measurements

- Page count / file size:
- Import duration (start → indexing complete):
- Time to first response:
- Hardware (RAM / CPU / GPU+VRAM):
- Approximate peak RAM/CPU usage:
