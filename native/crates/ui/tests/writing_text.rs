//! The native Writing strings must equal the captured original `dict_writing.ts`.
use loklm_ui::writing_text::{NATIVE_KEYS, ORIGINAL_KEYS, meta, text};
use serde_json::Value;
use std::collections::BTreeSet;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/writing-dictionary.json")).unwrap()
}

#[test]
fn every_original_writing_string_matches_the_captured_dictionary_in_both_languages() {
    let original = fixture();
    assert_eq!(original["schemaVersion"], 1);
    for language in ["en", "de"] {
        let entries = original["dictionary"][language].as_object().unwrap();
        let keys: BTreeSet<&str> = entries.keys().map(String::as_str).collect();
        assert_eq!(keys, ORIGINAL_KEYS.iter().copied().collect::<BTreeSet<_>>(), "{language}");
        for (key, value) in entries {
            assert_eq!(text(language, key), value.as_str().unwrap(), "{language} {key}");
        }
    }
    // Native-only keys never shadow an original key and resolve in both languages.
    for key in NATIVE_KEYS {
        assert!(!ORIGINAL_KEYS.contains(&key));
        assert!(!text("en", key).is_empty() && !text("de", key).is_empty(), "{key}");
        assert_ne!(text("en", key), text("de", key), "{key}");
    }
    // Original `t('writing.meta', {mode, lang, s})` with toFixed(1).
    assert_eq!(meta("en", "Improve", "English", 2.349), "Improve · English · 2.3 s");
}
