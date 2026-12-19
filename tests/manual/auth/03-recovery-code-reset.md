<a id="03---recovery-code-reset"></a>

# 03 - Password reset with a recovery code

<a id="test-info"></a>

## Test information

| Field               | Value                      |
| ------------------- | -------------------------- |
| Status              | Not run                    |
| Result              | Pending                    |
| Area                | Authentication / Recovery  |
| Work package        | AP-2.1                     |
| Priority            | High                       |
| Date                |                            |
| Tester              | max.mustermann@example.com |
| Operating system    |                            |
| App version / Build |                            |

<a id="ziel"></a>

## Goal

Verify that a user can recover access with a valid recovery code and set a new password.

<a id="vorbedingung"></a>

## Prerequisites

- The app is installed and running.
- The database is reachable.
- A valid test user exists.
- A valid recovery code has been generated for the test user.
- The user is logged out.
- The tester is on the login or recovery page.

<a id="testdaten"></a>

## Test data

| Field                        | Value                                                                                                                                      |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Email                        | testuser@example.com                                                                                                                       |
| Recovery code (German words) | erzogen erdloch krebs muffel hinfort fasching grill neubau atelier anmachen jacht kentern mickrig liege ausufern flapsig erkunden befugnis |
| New password                 | NeuesTest12345!                                                                                                                            |
| Confirm new password         | NeuesTest12345!                                                                                                                            |

<a id="schritte"></a>

## Steps

1. Open the login page.
2. Select “Passwort vergessen” (Forgot password) or “Recovery-Code verwenden” (Use recovery code).
3. Enter the test user's email address.
4. Enter the valid recovery code.
5. Enter a new password.
6. Enter the new password again to confirm.
7. Submit the reset.
8. Go to the login page.
9. Log in with the email address and new password.
10. Check whether the user area appears.

<a id="erwartet"></a>

## Expected results

1. The login page appears.
2. The recovery page opens.
3. The app accepts the email address.
4. The app accepts the recovery code.
5. The new password meets the requirements.
6. Both passwords match.
7. The app changes the password and displays a success message.
8. The login page is accessible.
9. Login with the new password succeeds.
10. The user area or signed-in home page appears.

<a id="ergebnis-nach-durchführung"></a>

## Results after execution

| Check                                 | Result  |
| ------------------------------------- | ------- |
| Recovery page accessible?             | Pending |
| Email address accepted?               | Pending |
| Recovery code accepted?               | Pending |
| New password accepted?                | Pending |
| Password change successful?           | Pending |
| Success message visible?              | Pending |
| Login possible with the new password? | Pending |
| User area visible?                    | Pending |
| Old recovery code invalid afterward?  | Pending |
| Any error messages?                   | Pending |

<a id="notizen"></a>

## Notes

- Observations:
- Screenshots:
- Known issues:
- Recovery code used:
- Security note:
