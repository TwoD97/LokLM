<a id="m9---app-schließen--neu-starten--snapshot-wird-korrekt-entschlüsselt"></a>

# M9 - Close and restart the app to verify snapshot decryption

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Persistence / Encryption   |
| Work package        | AP-T.3 (M9)                |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that the app creates an **encrypted snapshot** (AES-256-GCM) of the local database on exit and **decrypts it correctly** after login on the next launch, preserving all workspaces, documents and conversations unchanged.

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The user is logged in.
- Verifiable data exists, including at least one workspace with documents and one conversation with messages.
- The login password is known. The app derives the snapshot key from it.

<a id="testdaten"></a>

## Test data

| Field          | Value                                                        |
| -------------- | ------------------------------------------------------------ |
| User account   | max.mustermann@example.com                                   |
| Password       | (test account login password)                                |
| Data to verify | Workspace name, document title and most recent chat response |
| Snapshot path  | `%APPDATA%/LokLM/pgdata/` (unpacked cluster)                 |

<a id="schritte"></a>

## Steps

1. Record the workspace name, a document title and the last chat message.
2. Exit normally by closing the window or choosing Quit from the menu.
3. Wait briefly for the process to exit completely.
4. Restart the app.
5. Log in with the correct password.
6. Wait for the interface to load.
7. Check the recorded workspace, document and conversation.
8. Open an existing conversation and verify that the history is complete.
9. Optionally run a negative test. Exit, restart and try an **incorrect** password. Expect a generic login error.

<a id="erwartet"></a>

## Expected results

1. The data is available to record before exit.
2. The app closes without errors.
3. The process exits completely.
4. The app restarts at the login screen.
5. The correct password grants access.
6. The interface loads without errors.
7. All recorded data remains unchanged, indicating correct snapshot decryption.
8. The entire conversation history remains intact.
9. In the negative test, decryption fails and a **generic** login error appears without data loss or disclosure of the cause.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                      | Result  |
| ------------------------------------------ | ------- |
| App exits cleanly?                         | Pending |
| Restart reaches login screen?              | Pending |
| Login succeeds with correct password?      | Pending |
| Workspaces/documents preserved?            | Pending |
| Conversation history complete?             | Pending |
| Incorrect password produces generic error? | Pending |
| Any error messages?                        | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots (data before and after restart):
- Known issues:
- Recorded data (workspace / document / last message):
- Startup time after restart (decryption + loading):
