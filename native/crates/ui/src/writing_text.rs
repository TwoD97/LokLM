//! Original `src/renderer/src/i18n/dict_writing.ts` strings for the native
//! Writing view. The original `useT` resolved `writing.*` keys in the UI
//! language (`basic.language`, German by default) and fell back to English.
//! The two native-only keys describe behaviour the original did not have.

/// Every original `writing.*` key, in dictionary order.
pub const ORIGINAL_KEYS: [&str; 25] = [
    "writing.waiting",
    "writing.copyFailed",
    "writing.title",
    "writing.subtitle",
    "writing.modeLabel",
    "writing.mode.improve",
    "writing.mode.formal",
    "writing.mode.casual",
    "writing.mode.concise",
    "writing.mode.expand",
    "writing.mode.simplify",
    "writing.sourceLabel",
    "writing.sourcePlaceholder",
    "writing.resultLabel",
    "writing.rewrite",
    "writing.rewriting",
    "writing.copy",
    "writing.outputEmpty",
    "writing.meta",
    "writing.langDe",
    "writing.langEn",
    "writing.errorModelLoading",
    "writing.errorTooLong",
    "writing.errorEmpty",
    "writing.errorGeneric",
];

/// Keys that exist only in the native view.
pub const NATIVE_KEYS: [&str; 2] = ["writing.native.errorModelUnavailable", "writing.native.copied"];

/// Original UI language normalization: `en` or the German default.
pub fn language(value: &str) -> &'static str {
    if value == "en" { "en" } else { "de" }
}

fn original(language: &str, key: &str) -> Option<&'static str> {
    Some(match (language, key) {
        ("en", "writing.waiting") => {
            "Waiting for the model or rewriting. Your text stays here until this finishes."
        }
        ("en", "writing.copyFailed") => "Could not copy. Select the result to copy it manually.",
        ("en", "writing.title") => "Write",
        ("en", "writing.subtitle") => {
            "Improve and rephrase text in the same language with your selected model."
        }
        ("en", "writing.modeLabel") => "Rewrite style",
        ("en", "writing.mode.improve") => "Improve",
        ("en", "writing.mode.formal") => "Formal",
        ("en", "writing.mode.casual") => "Casual",
        ("en", "writing.mode.concise") => "Concise",
        ("en", "writing.mode.expand") => "Expand",
        ("en", "writing.mode.simplify") => "Simplify",
        ("en", "writing.sourceLabel") => "Your text",
        ("en", "writing.sourcePlaceholder") => "Type or paste text to improve…",
        ("en", "writing.resultLabel") => "Rewrite",
        ("en", "writing.rewrite") => "Rewrite",
        ("en", "writing.rewriting") => "Rewriting…",
        ("en", "writing.copy") => "Copy",
        ("en", "writing.outputEmpty") => "The rewritten text appears here.",
        ("en", "writing.meta") => "{mode} · {lang} · {s} s",
        ("en", "writing.langDe") => "German",
        ("en", "writing.langEn") => "English",
        ("en", "writing.errorModelLoading") => {
            "The language model is still loading — try again in a moment."
        }
        ("en", "writing.errorTooLong") => "The text is too long. Shorten it and try again.",
        ("en", "writing.errorEmpty") => "Enter some text to rewrite.",
        ("en", "writing.errorGeneric") => "Could not rewrite the text. Try again.",
        ("de", "writing.waiting") => {
            "Warten auf das Modell oder Umschreiben. Dein Text bleibt bis zum Abschluss erhalten."
        }
        ("de", "writing.copyFailed") => {
            "Kopieren fehlgeschlagen. Markiere das Ergebnis, um es manuell zu kopieren."
        }
        ("de", "writing.title") => "Schreiben",
        ("de", "writing.subtitle") => {
            "Text mit deinem ausgewählten Modell in derselben Sprache verbessern und umformulieren."
        }
        ("de", "writing.modeLabel") => "Umschreibstil",
        ("de", "writing.mode.improve") => "Verbessern",
        ("de", "writing.mode.formal") => "Förmlich",
        ("de", "writing.mode.casual") => "Locker",
        ("de", "writing.mode.concise") => "Knapper",
        ("de", "writing.mode.expand") => "Ausführlicher",
        ("de", "writing.mode.simplify") => "Vereinfachen",
        ("de", "writing.sourceLabel") => "Dein Text",
        ("de", "writing.sourcePlaceholder") => "Text zum Verbessern eingeben oder einfügen…",
        ("de", "writing.resultLabel") => "Umschrift",
        ("de", "writing.rewrite") => "Umschreiben",
        ("de", "writing.rewriting") => "Wird umgeschrieben…",
        ("de", "writing.copy") => "Kopieren",
        ("de", "writing.outputEmpty") => "Der umgeschriebene Text erscheint hier.",
        ("de", "writing.meta") => "{mode} · {lang} · {s} s",
        ("de", "writing.langDe") => "Deutsch",
        ("de", "writing.langEn") => "Englisch",
        ("de", "writing.errorModelLoading") => {
            "Das Sprachmodell wird noch geladen — bitte gleich erneut versuchen."
        }
        ("de", "writing.errorTooLong") => "Der Text ist zu lang. Kürze ihn und versuche es erneut.",
        ("de", "writing.errorEmpty") => "Gib einen Text zum Umschreiben ein.",
        ("de", "writing.errorGeneric") => {
            "Der Text konnte nicht umgeschrieben werden. Bitte erneut versuchen."
        }
        _ => return None,
    })
}

fn native(language: &str, key: &str) -> Option<&'static str> {
    Some(match (language, key) {
        // The native preview does not load a parked model on demand, so the
        // original "still loading" wording would be untrue here.
        ("en", "writing.native.errorModelUnavailable") => {
            "Load the generation model in Settings, then try again. Your text is preserved."
        }
        ("de", "writing.native.errorModelUnavailable") => {
            "Lade zuerst das Generierungsmodell in den Einstellungen und versuche es dann erneut. Dein Text bleibt erhalten."
        }
        ("en", "writing.native.copied") => "Copied",
        ("de", "writing.native.copied") => "Kopiert",
        _ => return None,
    })
}

/// Resolve a key like the original `useT`: the UI language first, then English.
/// Unknown keys return the key itself, which is what the original rendered.
pub fn text(language: &str, key: &str) -> &'static str {
    let language = self::language(language);
    original(language, key)
        .or_else(|| native(language, key))
        .or_else(|| original("en", key))
        .or_else(|| native("en", key))
        .or_else(|| {
            ORIGINAL_KEYS
                .iter()
                .chain(NATIVE_KEYS.iter())
                .find(|k| **k == key)
                .copied()
        })
        .unwrap_or("")
}

/// Original `{name}` interpolation for `writing.meta`.
pub fn meta(language: &str, mode_label: &str, language_label: &str, seconds: f64) -> String {
    let mut time = format!("{seconds:.1}");
    if language == "de" {
        time = time.replace('.', ",");
    }
    text(language, "writing.meta")
        .replace("{mode}", mode_label)
        .replace("{lang}", language_label)
        .replace("{s}", &time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_language_falls_back_to_german_and_unknown_keys_to_english_or_empty() {
        assert_eq!(language("EN"), "de");
        assert_eq!(text("fr", "writing.title"), "Schreiben");
        assert_eq!(text("en", "writing.nothing"), "");
        assert_eq!(text("de", "writing.native.copied"), "Kopiert");
        assert_eq!(meta("de", "Knapper", "Deutsch", 1.26), "Knapper · Deutsch · 1,3 s");
        assert_eq!(meta("en", "Expand", "English", 0.0), "Expand · English · 0.0 s");
    }
}
