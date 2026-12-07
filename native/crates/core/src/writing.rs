//! Original WritingService prompt, estimated budget and conservative output cleanup.
//! This is a pure boundary, not a detector or model runner. The caller must use
//! the original language detector on `detection_input`, enforce session/cancel
//! ownership and exact tokenizer admission, and generate without thinking.
use crate::qa::{DEFAULT_CONTEXT_TOKENS, Language, estimate_tokens};
use serde::{Deserialize, Serialize};

pub const MAX_OUTPUT_TOKENS: usize = 2048;
pub const PROMPT_RESERVE_TOKENS: usize = 300;
pub const VERSION: &str = "loklm-original-writing-v1";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Improve,
    Formal,
    Casual,
    Concise,
    Expand,
    Simplify,
}

#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum WritingError {
    #[error("Nothing to rewrite.")]
    Empty,
    #[error("The text is too long for the model context.")]
    TooLong,
    #[error("The model returned nothing.")]
    Failed,
}
impl WritingError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub prompt: String,
    pub max_tokens: usize,
    pub no_think: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct WriteResult {
    pub text: String,
    pub detected: Language,
    pub mode: Mode,
}

// ECMAScript whitespace is intentionally different from Rust `str::trim`.
fn space(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}'|'\u{0020}'|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')
}
pub fn source(text: &str) -> Result<&str, WritingError> {
    let text = text.trim_matches(space);
    if text.is_empty() {
        Err(WritingError::Empty)
    } else {
        Ok(text)
    }
}

/// Preserve original `.slice(0, 2000)` UTF-16 semantics, including a split pair.
/// No lossy conversion or guessed language is supplied by this pure module.
pub fn detection_input(text: &str) -> Result<Vec<u16>, WritingError> {
    Ok(source(text)?.encode_utf16().take(2000).collect())
}

/// Same original detector and English fallback used by WritingService.
/// A runtime caller must check model readiness first (after empty admission),
/// as the original service does, then apply exact tokenizer/session gates.
pub fn prepare_detecting_language(
    text: &str,
    mode: Mode,
    context_tokens: usize,
) -> Result<(Plan, Language), WritingError> {
    let units = detection_input(text)?;
    let language = crate::language::response_language_utf16(&units, Language::En);
    Ok((prepare(text, mode, language, context_tokens)?, language))
}

/// `language` must come from the original detector, not the UI locale.
/// The returned ceiling is only the original estimate, never permission to
/// truncate a prompt or bypass the model's actual tokenizer/context budget.
pub fn prepare(
    text: &str,
    mode: Mode,
    language: Language,
    context_tokens: usize,
) -> Result<Plan, WritingError> {
    let text = source(text)?;
    let context = if context_tokens == 0 {
        DEFAULT_CONTEXT_TOKENS
    } else {
        context_tokens
    };
    let input_tokens = estimate_tokens(text);
    let available = context
        .checked_sub(PROMPT_RESERVE_TOKENS)
        .and_then(|n| n.checked_sub(input_tokens))
        .filter(|&n| n >= 128)
        .ok_or(WritingError::TooLong)?;
    let max_tokens = input_tokens
        .saturating_mul(2)
        .saturating_add(128)
        .clamp(128, MAX_OUTPUT_TOKENS)
        .min(available);
    Ok(Plan {
        prompt: build_prompt(language, mode, text),
        max_tokens,
        no_think: true,
    })
}

pub fn prepare_native_rewrite(
    text: &str,
    mode: Mode,
    context_tokens: usize,
) -> Result<(Plan, Language), WritingError> {
    let (mut plan, language) = prepare_detecting_language(text, mode, context_tokens)?;
    let guidance = match (language, mode) {
        (Language::En, Mode::Concise) => {
            " Make the rewrite visibly shorter when possible. Drop filler or redundant courtesies, retain specific facts and instructions, and preserve the original form of address."
        }
        (Language::De, Mode::Concise) => {
            " Beginne direkt mit der Kernaussage. Streiche Gruß, Dank und einleitende Floskeln, wenn sie keine Sachinformation enthalten. Das Ergebnis muss erkennbar kürzer sein und alle Angaben und Aufträge enthalten. Behalte die Anrede (du, ihr oder Sie) samt Verbformen bei. Bei informellem Plural verwende Formen wie „denkt“ oder „bringt“ und vermeide die förmliche Sie-Anrede."
        }
        (Language::En, Mode::Expand) => {
            " Develop only the ideas already stated, using clearer and more complete sentences. Preserve the form of address. Do not invent facts, reasons, instructions or promises. Check the grammar before returning the text."
        }
        (Language::De, Mode::Expand) => {
            " Gliedere die vorhandenen Angaben in klare, vollständige Sätze. Formuliere etwas ausführlicher, indem du verkürzte Aussagen ausschreibst. Jede Aussage muss durch eine konkrete Aussage in der Vorlage gedeckt sein. Ergänze keine Begründungen, Bewertungen, Inhalte erwähnter Dokumente oder zusätzlichen Aufgaben. Wenn die Vorlage keine Details liefert, genügt eine kleine Erweiterung. Behalte die Anrede (du, ihr oder Sie) samt Verbformen bei. Bei informellem Plural verwende Formen wie „denkt“ oder „bringt“ und vermeide die förmliche Sie-Anrede."
        }
        _ => return Ok((plan, language)),
    };
    plan.prompt = prompt(language, mode, source(text)?, guidance);
    Ok((plan, language))
}

pub fn build_prompt(language: Language, mode: Mode, text: &str) -> String {
    prompt(language, mode, text, "")
}

fn prompt(language: Language, mode: Mode, text: &str, guidance: &str) -> String {
    let instruction = match (language, mode) {
        (Language::En, Mode::Improve) => {
            "Improve the writing below: fix grammar, spelling, and punctuation, and make it clearer and more natural to read."
        }
        (Language::En, Mode::Formal) => {
            "Rewrite the text below in a more formal, professional tone."
        }
        (Language::En, Mode::Casual) => "Rewrite the text below in a more casual, friendly tone.",
        (Language::En, Mode::Concise) => {
            "Rewrite the text below to be more concise — cut redundancy and tighten the wording while keeping every key point."
        }
        (Language::En, Mode::Expand) => {
            "Rewrite the text below with more detail and elaboration, developing the ideas more fully."
        }
        (Language::En, Mode::Simplify) => {
            "Rewrite the text below in simpler, plainer language that is easier to read, avoiding jargon and long sentences."
        }
        (Language::De, Mode::Improve) => {
            "Verbessere den folgenden Text: korrigiere Grammatik, Rechtschreibung und Zeichensetzung und mache ihn klarer und natürlicher zu lesen."
        }
        (Language::De, Mode::Formal) => {
            "Schreibe den folgenden Text in einem förmlicheren, professionelleren Ton um."
        }
        (Language::De, Mode::Casual) => {
            "Schreibe den folgenden Text in einem lockereren, freundlicheren Ton um."
        }
        (Language::De, Mode::Concise) => {
            "Schreibe den folgenden Text knapper — entferne Redundanz und straffe die Formulierung, bewahre dabei jeden Kernpunkt."
        }
        (Language::De, Mode::Expand) => {
            "Schreibe den folgenden Text ausführlicher und detaillierter und entwickle die Gedanken vollständiger."
        }
        (Language::De, Mode::Simplify) => {
            "Schreibe den folgenden Text in einfacherer, klarerer Sprache um, die leichter zu lesen ist; vermeide Fachjargon und lange Sätze."
        }
    };
    match language {
        Language::En => format!(
            "{instruction}{guidance} Keep the original meaning and write in the same language as the input (English). Output only the rewritten text — no preamble, no explanation, no quotation marks.\n\nText:\n{text}\n\nRewritten text:"
        ),
        Language::De => format!(
            "{instruction}{guidance} Bewahre die ursprüngliche Bedeutung und schreibe in derselben Sprache wie die Eingabe (Deutsch). Gib nur den umgeschriebenen Text aus — keine Einleitung, keine Erklärung, keine Anführungszeichen.\n\nText:\n{text}\n\nUmgeschriebener Text:"
        ),
    }
}

/// Mirrors cleanOutput after generateRaw's separate think-stripping boundary.
/// Does not remove arbitrary preambles, Markdown, HTML, or embedded quotes.
pub fn clean_output(raw: &str) -> &str {
    let mut value = raw.trim_matches(space);
    for label in ["rewritten text", "umgeschriebener text"] {
        if value
            .get(..label.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(label))
            && let Some(rest) = value[label.len()..]
                .trim_start_matches(space)
                .strip_prefix(':')
        {
            value = rest.trim_matches(space);
            break;
        }
    }
    if let Some(first) = value.chars().next() {
        let close = match first {
            '"' => Some('"'),
            '“' => Some('”'),
            '„' => Some('“'),
            '\'' => Some('\''),
            _ => None,
        };
        if let Some(last) = close
            && value.len() >= first.len_utf8() + last.len_utf8()
            && value.ends_with(last)
        {
            let inner = &value[first.len_utf8()..value.len() - last.len_utf8()];
            if !inner.contains(first) {
                value = inner.trim_matches(space);
            }
        }
    }
    value
}

pub fn finish(raw: &str, language: Language, mode: Mode) -> Result<WriteResult, WritingError> {
    let text = clean_output(raw);
    if text.is_empty() {
        return Err(WritingError::Failed);
    }
    Ok(WriteResult {
        text: text.into(),
        detected: language,
        mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_guidance_keeps_detected_language_and_targets_concise_and_expand() {
        let cases = [
            (
                "Please remember the meeting on Tuesday. Bring the project report.",
                Mode::Concise,
                Language::En,
                "visibly shorter",
            ),
            (
                "Denkt bitte an das Treffen am Dienstag. Bringt den Projektbericht mit.",
                Mode::Concise,
                Language::De,
                "du, ihr oder Sie",
            ),
            (
                "Denkt bitte an das Treffen am Dienstag. Bringt den Projektbericht mit.",
                Mode::Expand,
                Language::De,
                "Jede Aussage muss durch eine konkrete Aussage in der Vorlage gedeckt sein",
            ),
        ];
        for (text, mode, language, clause) in cases {
            let (original, _) = prepare_detecting_language(text, mode, 8192).unwrap();
            let (native, detected) = prepare_native_rewrite(text, mode, 8192).unwrap();
            assert_eq!(detected, language);
            assert_eq!(native.max_tokens, original.max_tokens);
            assert!(native.no_think);
            assert!(native.prompt.contains(clause));
            assert!(native.prompt.contains(text));
            assert!(!original.prompt.contains(clause));
        }
    }
}
