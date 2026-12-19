<a id="m10---modell-datei-umbenennen--fallback-synthese"></a>

# M10 - Rename the model file to trigger fallback synthesis

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Robustness / Model         |
| Work package        | AP-T.3 (M10)               |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that a **missing model file** (simulated by renaming the GGUF file in the model directory) triggers **deterministic fallback synthesis** without crashing. The model badge should show “nicht geladen” (not loaded). Answers should display the top chunks formatted with `[doc:X, chunk:Y]` markers without natural-language generation.

<a id="vorbedingung"></a>

## Prerequisites

- The app is **closed** so the model file is free.
- A workspace contains at least one indexed document for retrieval.
- The model directory `%APPDATA%/LokLM/models/` (userData/models/) is known and contains the LLM GGUF file.
- The original filename is recorded for restoration.

<a id="testdaten"></a>

## Test data

| Field             | Value                                       |
| ----------------- | ------------------------------------------- |
| Model directory   | `%APPDATA%/LokLM/models/`                   |
| Original filename | `<llm-modell>.gguf`                         |
| Renamed to        | `<llm-modell>.gguf.bak`                     |
| Test question     | A question answered in the indexed document |

<a id="schritte"></a>

## Steps

1. Close the app if open.
2. Open `%APPDATA%/LokLM/models/`.
3. Record the original name and rename the LLM GGUF file, e.g. by appending `.bak`.
4. Start the app and log in.
5. Check the model badge or status.
6. Check settings for a hint about the expected model path.
7. Ask a question answered in the indexed document.
8. Check the response for the top chunks with `[doc:X, chunk:Y]` markers.
9. Verify that the app **does not crash** and remains usable.
10. **Clean up** by closing the app, restoring the original model filename, restarting and checking for “geladen” (loaded).

<a id="erwartet"></a>

## Expected results

1. The app is closed and the file is unlocked.
2. The model directory is accessible.
3. Renaming succeeds.
4. The app starts normally despite the missing file and login succeeds.
5. The badge shows “nicht geladen” (not loaded).
6. Settings indicate where to put the model file.
7. The question can be sent.
8. The answer uses deterministic fallback synthesis (top chunks with `[doc:X, chunk:Y]` markers) without natural-language generation.
9. The app remains stable and usable.
10. After restoring the name and restarting, the badge shows “geladen” (loaded) again and chat resumes natural-language answers.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                                 | Result  |
| ----------------------------------------------------- | ------- |
| App starts without the model file?                    | Pending |
| Badge shows “nicht geladen”?                          | Pending |
| Model path hint in settings?                          | Pending |
| Fallback synthesis with `[doc:X, chunk:Y]` markers?   | Pending |
| App usable without crashing?                          | Pending |
| Status returns to “geladen” after restoring the name? | Pending |
| Any error messages?                                   | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots (model badge, fallback answer and settings hint):
- Known issues:
- Original filename for restoration:

**Important** — Restore the original model filename after the test.
