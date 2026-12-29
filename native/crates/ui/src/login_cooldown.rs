//! Login feedback mirrors v0.7.4 LoginView and useAuthForm.
pub fn can_submit(password: &str, busy: bool, remaining_ms: u64) -> bool {
    !busy && !password.is_empty() && remaining_ms == 0
}

pub fn retry_ms(error: &str) -> Option<u64> {
    error
        .strip_prefix("Invalid input: Login cooldown ")?
        .parse()
        .ok()
        .filter(|ms| (1..=300_000).contains(ms))
}

pub fn format_cooldown(ms: u64) -> String {
    let seconds = ms.div_ceil(1000);
    match (seconds / 60, seconds % 60) {
        (0, s) => format!("{s}s"),
        (m, 0) => format!("{m}m"),
        (m, s) => format!("{m}m {s}s"),
    }
}

pub fn feedback(error: &str, remaining_ms: u64, german: bool) -> String {
    if remaining_ms > 0 {
        let time = format_cooldown(remaining_ms);
        return if german {
            format!("Zu viele Fehlversuche. Bitte noch {time} warten.")
        } else {
            format!("Too many failed attempts. Please wait {time} longer.")
        };
    }
    match (error, german) {
        ("Invalid input: Invalid credentials", true) => "Konto oder Passwort falsch.".into(),
        ("Invalid input: Invalid credentials", false) => "Account or password incorrect.".into(),
        ("Authentication failed or encrypted data is damaged", true) => {
            "Anmeldung fehlgeschlagen oder verschlüsselte Daten beschädigt.".into()
        }
        ("", _) => String::new(),
        _ => loklm_ui::errors::backend(error, german),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_wait_is_bounded_and_separate_from_recovery_seconds() {
        assert_eq!(retry_ms("Invalid input: Login cooldown 300000"), Some(300_000));
        assert_eq!(retry_ms("Invalid input: Login cooldown 1"), Some(1));
        for value in ["0", "300001", "xyz", "-1"] {
            assert_eq!(retry_ms(&format!("Invalid input: Login cooldown {value}")), None);
        }
        assert_eq!(retry_ms("Invalid input: Recovery cooldown 30"), None);
    }

    #[test]
    fn bilingual_login_feedback_prioritizes_the_live_wait() {
        let rejected = "Invalid input: Invalid credentials";
        assert_eq!(feedback(rejected, 0, true), "Konto oder Passwort falsch.");
        assert_eq!(feedback(rejected, 0, false), "Account or password incorrect.");
        assert_eq!(
            feedback(rejected, 60_001, true),
            "Zu viele Fehlversuche. Bitte noch 1m 1s warten."
        );
        assert_eq!(
            feedback(rejected, 1, false),
            "Too many failed attempts. Please wait 1s longer."
        );
        assert_eq!(feedback("", 0, true), "");
    }
}
