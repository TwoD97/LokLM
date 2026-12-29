<a id="m8---workspace-löschen--kaskadierendes-löschen-aller-zugehörigen-daten"></a>

# M8 - Cascading deletion of a workspace and all associated data

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Workspace / Database       |
| Work package        | AP-T.3 (M8)                |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that deleting a workspace **cascades to all its data**, removing documents, chunks, conversations and messages (`ON DELETE CASCADE`) and the associated files in local storage (`%APPDATA%/LokLM/files/`).

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The user is logged in.
- A **test workspace** exists that can safely be deleted.
- This workspace contains at least one imported document with chunks.
- It contains at least one conversation with messages.
- At least one **second** workspace must remain intact as a control to confirm that deletion affects only the selected workspace.

<a id="testdaten"></a>

## Test data

| Field               | Value                                         |
| ------------------- | --------------------------------------------- |
| Workspace to delete | `Test-Workspace-Löschen`                      |
| Contents            | ≥ 1 document, ≥ 1 conversation with messages  |
| Control workspace   | `Behalten-Workspace` (must remain unaffected) |
| File storage path   | `%APPDATA%/LokLM/files/`                      |

<a id="schritte"></a>

## Steps

1. Select the test workspace to delete.
2. Record the document count, existing conversations and imported files.
3. Optionally open `%APPDATA%/LokLM/files/` and note the associated files.
4. Select the workspace deletion action.
5. Confirm the prompt.
6. Wait for deletion to finish.
7. Check the workspace list.
8. Switch to the control workspace and check its contents.
9. Check `%APPDATA%/LokLM/files/` again.

<a id="erwartet"></a>

## Expected results

1. The test workspace is selectable.
2. Its contents are visible and countable before deletion.
3. The associated files exist in storage before deletion.
4. A confirmation prompt appears before permanent deletion.
5. After confirmation, deletion proceeds without errors.
6. The deleted workspace disappears from the list.
7. The workspace's documents, chunks, conversations and messages are gone.
8. The control workspace and its data remain **unchanged**.
9. The deleted workspace's files are gone from `%APPDATA%/LokLM/files/`.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                           | Result  |
| ------------------------------- | ------- |
| Confirmation prompt appeared?   | Pending |
| Workspace removed from list?    | Pending |
| Documents/chunks removed?       | Pending |
| Conversations/messages removed? | Pending |
| Files removed from `files/`?    | Pending |
| Control workspace unchanged?    | Pending |
| Any error messages?             | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots (the workspace list and `files/` directory before and after deletion):
- Known issues:
- Contents before deletion (document/conversation/file counts):
