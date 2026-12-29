//! Pure checks shared with the locked desktop form. No storage or key derivation.
use unicode_normalization::UnicodeNormalization;

pub const WORDS: usize = 18;

pub fn dictionary(language: &str) -> Option<&'static str> {
    match language {
        "de" => Some(include_str!("recovery-words-de.txt")),
        "en" => Some(include_str!("recovery-words.txt")),
        _ => None,
    }
}

pub fn normalize(text: &str) -> String {
    text.nfc()
        .collect::<String>()
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '\u{feff}')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhraseError {
    Count(usize),
    Unknown(usize),
    Language,
}

pub fn check(normalized: &str, language: &str) -> Result<(), PhraseError> {
    let list = dictionary(language).ok_or(PhraseError::Language)?;
    let count = normalized.split_whitespace().count();
    if count != WORDS {
        return Err(PhraseError::Count(count));
    }
    for (index, word) in normalized.split_whitespace().enumerate() {
        if !list.lines().any(|entry| entry == word) {
            return Err(PhraseError::Unknown(index + 1));
        }
    }
    Ok(())
}

pub fn password_classes(password: &str) -> [bool; 4] {
    [
        password.chars().any(|c| c.is_ascii_uppercase()),
        password.chars().any(|c| c.is_ascii_lowercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
}

pub fn strong(password: &str) -> bool {
    let classes = password_classes(password);
    password.len() <= 4096 && password.chars().count() >= 10
        && classes.iter().filter(|&&b| b).count() >= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_checks_language_count_and_first_unknown_position() {
        let phrase = normalize(&"\u{feff}AALEN\t\n".repeat(WORDS));
        assert_eq!(check(&phrase, "de"), Ok(()));
        assert_eq!(check(&phrase, "en"), Err(PhraseError::Unknown(1)));
        assert_eq!(check(&phrase, "fr"), Err(PhraseError::Language));
        assert_eq!(check("", "en"), Err(PhraseError::Count(0)));
        assert_eq!(check(&"able ".repeat(19), "en"), Err(PhraseError::Count(19)));
        let bad = "able ".repeat(16) + "invalid-word invalid-word";
        assert_eq!(check(&bad, "en"), Err(PhraseError::Unknown(17)));
        assert_eq!(normalize("A\u{308}"), "ä");
    }

    #[test]
    fn recovery_respects_native_password_boundaries() {
        assert!(strong("Abcdefghi1"));
        assert!(!strong("Abcdefgh1"));
        assert!(!strong("abcdefghij1"));
        assert!(!strong(&("Ab1".to_string() + &"x".repeat(4094))));
    }
}
