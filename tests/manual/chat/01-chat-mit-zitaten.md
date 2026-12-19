# 04 - Chat with citations

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Chat / Sources             |
| Work package        | AP-?                       |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

## Goal

Verify that a user can send a chat message, receive a response and follow the displayed citations or sources.

## Prerequisites

- The app is installed and running.
- The database is reachable if chat history is stored.
- The user is logged in.
- The chat area is accessible.
- Relevant sources or documents are available for the test question.
- Internet access is available if external sources are used.

## Test data

The German question asks what the test documentation says about manual test scenarios.

| Field           | Value                                                                |
| --------------- | -------------------------------------------------------------------- |
| Test question   | Was steht in der Testdokumentation zu manuellen Testszenarien?       |
| Expected source | Testdokumentation                                                    |
| User account    | testuser@example.com                                                 |
| Requirement     | The answer should include at least one citation or source reference. |

## Steps

1. Open the chat area.
2. Type the test question into the input field.
3. Send the message.
4. Wait until the full answer appears.
5. Check whether the content addresses the question.
6. Check for at least one citation or source reference.
7. Click the citation or source reference.
8. Check whether the corresponding source opens or is highlighted.
9. Return to the chat.
10. Check whether the chat remains usable.

## Expected results

1. The chat area opens without errors.
2. The input field displays the test question correctly.
3. The message is sent and appears in the chat history.
4. The answer loads completely.
5. The answer addresses the question.
6. At least one citation or source reference is visible.
7. The citation or source reference is clickable.
8. The relevant source opens, appears or is highlighted.
9. The user can return to the chat.
10. The chat remains functional.

## Results after execution

| Check                          | Result  |
| ------------------------------ | ------- |
| Chat area accessible?          | Pending |
| Message can be sent?           | Pending |
| Answer loads completely?       | Pending |
| Answer addresses the question? | Pending |
| Citation/source visible?       | Pending |
| Citation/source clickable?     | Pending |
| Correct source opens?          | Pending |
| Can return to chat?            | Pending |
| Any error messages?            | Pending |

## Notes

- Observations:
- Screenshots:
- Known issues:
- Source/document tested:
- Response time:
