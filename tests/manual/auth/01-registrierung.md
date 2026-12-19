# 01 - Registration

## Test information

| Field               | Value          |
| ------------------- | -------------- |
| Status              | Not run        |
| Result              | Pending        |
| Area                | Authentication |
| Work package        | AP-2.1         |
| Priority            | High           |
| Date                |                |
| Tester              |                |
| Operating system    |                |
| App version / Build |                |

## Goal

Verify that a new user can register successfully.

## Prerequisites

- The app is installed and running.
- The database is reachable.
- No account uses the test email address yet.
- The tester is on the home page.

## Test data

| Field            | Value                      |
| ---------------- | -------------------------- |
| Email            | max.mustermann@example.com |
| Username         | Max Mustermann             |
| Password         | Test12345!                 |
| Confirm password | Test12345!                 |

## Steps

1. Click “Registrieren” (Register).
2. Enter a valid email address.
3. Enter a username.
4. Enter a valid password.
5. Enter the password again to confirm.
6. Submit the registration.

## Expected results

1. The registration page opens.
2. The app accepts the email address.
3. The app accepts the username.
4. The password meets the requirements.
5. Both passwords match.
6. The app creates the account and displays a success message.

## Results after execution

| Check                       | Result  |
| --------------------------- | ------- |
| Registration successful?    | Pending |
| Success message visible?    | Pending |
| User saved in the database? | Pending |
| Correct redirect?           | Pending |
| Any error messages?         | Pending |

## Notes

- Observations:
- Screenshots:
- Known issues:
