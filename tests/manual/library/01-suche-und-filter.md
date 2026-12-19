<a id="01---suche-und-filter-library"></a>

# 01 - Library search and filters

<a id="test-info"></a>

## Test information

| Field               | Value                        |
| ------------------- | ---------------------------- |
| Status              | Completed                    |
| Result              | Passed                       |
| Area                | Library / Search             |
| Work package        | AP-6                         |
| Priority            | High                         |
| Date                | 2026-06-10                   |
| Tester              | max.mustermann@example.com   |
| Operating system    | Windows 11 Home (10.0.26200) |
| App version / Build | 0.3.1                        |

<a id="ziel"></a>

## Goal

Verify that Library search (AP-6) returns results with the document name, page number or heading and a highlighted excerpt. Check the type, date and size filters, sorting by relevance, filename or import date, and whether clicking a result opens the source at the correct location in SourceViewer (AP-8).

This manual scenario covers the full end-to-end flow because the project-wide Playwright E2E harness was broken at the time of the test. Electron 42 rejected Playwright's injected `--remote-debugging-port=0` (separate infrastructure ticket, see spec §7). Transactional, integration and component tests automate coverage of the logic.

<a id="vorbedingung"></a>

## Prerequisites

- The app is built and running. The user is logged in and the vault is unlocked.
- The active workspace contains an M2/M3 test corpus with at least one **PDF** with page numbers and one **Markdown** file with headings. Optionally include **text**, **code** and **DOCX** files to test the type filter.
- All documents are fully indexed (status “ready”).

<a id="testdaten"></a>

## Test data

| Field                 | Value                                                                 |
| --------------------- | --------------------------------------------------------------------- |
| Search term (matches) | A word in several documents, e.g. “Datenschutz” (data protection)     |
| Search term (German)  | A German word from the Markdown file                                  |
| Expected result       | At least one document with the term highlighted in the excerpt        |
| Location              | PDF results show a page number, Markdown results a heading breadcrumb |

<a id="schritte"></a>

## Steps

1. Open the Library route.
2. Enter a term that occurs in several documents in the search field.
3. Watch the results appear automatically as you type (debounced).
4. Check each result for a document name, location (PDF page number or Markdown heading) and excerpt with the term **highlighted** (`<mark>`).
5. Enable the “PDF” type filter and check that only PDFs appear. Then try “Markdown” alongside it or on its own.
6. Test the date filter, e.g. “Letzte 30 Tage” (Last 30 days), and size filter, e.g. “< 1 MB”.
7. Sort by “Dateiname” (Filename), then “Importdatum” (Import date), checking the order each time.
8. Click a result.
9. Verify that SourceViewer opens the right document at the correct page or chunk.
10. Close SourceViewer (Esc) and clear the search field.
11. Verify that the normal document list (browse view) returns with no search term.

<a id="erwartet"></a>

## Expected results

1. The Library opens without an error message.
2. The input appears correctly in the search field.
3. Results appear, or “keine Treffer” (no matches) appears if there are none.
4. Each result shows a name, location and excerpt with the term highlighted.
5. The type filter restricts results to the selected document types.
6. Date and size filters narrow results appropriately.
7. Filename sorting is alphabetical and import date sorting puts the newest first.
8. The result is clickable.
9. SourceViewer opens the correct document at the right location.
10. SourceViewer closes cleanly.
11. Clearing the search term restores the normal document list.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                           | Result |
| ----------------------------------------------- | ------ |
| Library accessible?                             | OK     |
| Results appear while typing?                    | OK     |
| Name and location (page/heading) visible?       | OK     |
| Search term highlighted in excerpt?             | OK     |
| Type filter works?                              | OK     |
| Date filter works?                              | OK     |
| Size filter works?                              | OK     |
| Filename sorting correct?                       | OK     |
| Import date sorting correct?                    | OK     |
| Click opens SourceViewer at the right location? | OK     |
| Empty search field restores browse view?        | OK     |
| Any error messages?                             | No     |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots:
- Known issues:
- Documents tested (types):
- Search response time:
