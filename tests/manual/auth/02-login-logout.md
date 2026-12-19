<a id="02---login-und-logout"></a>

# 02 - Login and logout

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Authentication             |
| Work package        | AP-2.1                     |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that an existing user can log in and out successfully.

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The database is reachable.
- A valid test user exists.
- The user is logged out.
- The tester is on the home or login page.

<a id="testdaten"></a>

## Test data

| Field    | Value                      |
| -------- | -------------------------- |
| Email    | max.mustermann@example.com |
| Password | Test12345!                 |

<a id="schritte"></a>

## Steps

1. Open the login page.
2. Enter a valid email address.
3. Enter the correct password.
4. Click “Login”.
5. Check whether the user area or signed-in home page appears.
6. Click “Logout”.

<a id="erwartet"></a>

## Expected results

1. The login page appears.
2. The app accepts the email address.
3. The password is masked during entry.
4. Login succeeds.
5. The user area or signed-in home page appears.
6. The app logs the user out and redirects to the login or home page.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                  | Result  |
| -------------------------------------- | ------- |
| Login page accessible?                 | Pending |
| Login succeeds with valid credentials? | Pending |
| User area visible?                     | Pending |
| Logout successful?                     | Pending |
| Correct redirect after logout?         | Pending |
| Any error messages?                    | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots:
- Known issues:
