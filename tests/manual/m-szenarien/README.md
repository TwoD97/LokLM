<a id="m-szenarien"></a>

# M scenarios

This directory contains the manual scenarios from the M list. Each has a separate Markdown file following the shared format of the existing scenarios (see [../README.md](../README.md)).

<a id="trennung-anlegen--ausführen"></a>

## Preparing and running scenarios

- **Scenario outlines** (AP-T.3b) are complete in this directory. The instructions can still show `Status: Not run` / `Result: Pending` until someone records a run.
- **Execution and logging** (AP-T.3, Sprint 7) use a built version of the app. Fill in the status, date, tester, build, operating system and checklist table in each file.

<a id="übersicht-der-szenarien"></a>

## Scenario overview

| No. | Scenario                                                           | File                                                                                   | Status  |
| --- | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------- | ------- |
| M3  | Import Markdown and ask in English (bilingual)                     | [M03-markdown-import-englische-frage.md](M03-markdown-import-englische-frage.md)       | Not run |
| M4  | Import source code and ask a technical question about the codebase | [M04-quellcode-import-technische-frage.md](M04-quellcode-import-technische-frage.md)   | Not run |
| M8  | Delete a workspace and cascade deletion to all data                | [M08-workspace-loeschen-kaskade.md](M08-workspace-loeschen-kaskade.md)                 | Not run |
| M9  | Restart the app and verify snapshot decryption                     | [M09-neustart-snapshot-entschluesselung.md](M09-neustart-snapshot-entschluesselung.md) | Not run |
| M10 | Rename the model file to trigger fallback synthesis                | [M10-modell-umbenennen-fallback.md](M10-modell-umbenennen-fallback.md)                 | Not run |
| M11 | Index a 100+ page PDF and measure performance                      | [M11-grosses-pdf-performance.md](M11-grosses-pdf-performance.md)                       | Not run |

> The remaining scenarios (M1, M2, M5, M6, M7) belong in the topic directories (`auth/`, `chat/` and others).

<a id="status-werte"></a>

## Status values

Change `Not run` to `Passed` or `Failed` after executing each test in Sprint 7. Update both this table **and** the corresponding scenario file.
