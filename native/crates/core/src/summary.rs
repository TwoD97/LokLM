use crate::{
    Error, Result,
    qa::{self, Depth, Language},
    session::Ticket,
};

pub const OUTPUT_TOKENS: usize = 512;

#[derive(Clone, Copy)]
enum Mode {
    Whole,
    Partial,
    Reduce,
}

fn prompt(language: Language, title: &str, body: &str, mode: Mode) -> String {
    match (language, mode) {
        (Language::En, Mode::Reduce) => format!(
            "Below are summaries of consecutive sections of one document. Combine them into a single coherent overview in English, removing repetition and preserving every key point. Write 5–10 sentences. Use only what the section summaries contain. Do not start with a preamble like \"This document\".\n\nTitle: {title}\n\nSection summaries:\n{body}\n\nCombined summary:"
        ),
        (Language::De, Mode::Reduce) => format!(
            "Unten stehen Zusammenfassungen aufeinanderfolgender Abschnitte eines Dokuments. Füge sie zu einem einzigen, zusammenhängenden Überblick auf Deutsch zusammen, entferne Wiederholungen und bewahre jeden Kernpunkt. Schreibe 5–10 Sätze. Nutze nur, was in den Abschnittszusammenfassungen steht. Beginne nicht mit einer Floskel wie „Dieses Dokument\".\n\nTitel: {title}\n\nAbschnittszusammenfassungen:\n{body}\n\nKombinierte Zusammenfassung:"
        ),
        (Language::En, mode) => {
            let (subject, label) = if matches!(mode, Mode::Partial) {
                ("excerpt of a larger document", "Excerpt")
            } else {
                ("document", "Document")
            };
            format!(
                "Summarize the {subject} below into a clear, faithful overview a student can use to grasp it quickly. Cover the main topics, key facts, and conclusions. Use only the text provided — add no outside information. Write 5–10 sentences in English. Do not start with a preamble like \"This document\".\n\nTitle: {title}\n\n{label}:\n{body}\n\nSummary:"
            )
        }
        (Language::De, mode) => {
            let (subject, label) = if matches!(mode, Mode::Partial) {
                ("den folgenden Auszug eines größeren Dokuments", "Auszug")
            } else {
                ("das folgende Dokument", "Dokument")
            };
            format!(
                "Fasse {subject} zu einem klaren, getreuen Überblick zusammen, mit dem ein Studierender es schnell erfassen kann. Erfasse die Hauptthemen, wichtigsten Fakten und Schlussfolgerungen. Nutze ausschließlich den bereitgestellten Text — füge kein externes Wissen hinzu. Schreibe 5–10 Sätze auf Deutsch. Beginne nicht mit einer Floskel wie „Dieses Dokument\".\n\nTitel: {title}\n\n{label}:\n{body}\n\nZusammenfassung:"
            )
        }
    }
}

fn windows<'a>(
    items: impl IntoIterator<Item = (&'a str, usize)>,
    budget: usize,
    ticket: &Ticket,
) -> Result<Vec<String>> {
    let mut windows = Vec::new();
    let mut parts = Vec::new();
    let mut used = 0;
    for (text, stored_tokens) in items {
        ticket.check()?;
        if text.is_empty() {
            continue;
        }
        let tokens = stored_tokens.max(qa::estimate_tokens(text));
        let units = text.encode_utf16().count();
        let limit = (units.saturating_mul(budget) / tokens.max(1)).clamp(2, budget * 4);
        let mut start = 0;
        while start < text.len() {
            ticket.check()?;
            let rest = &text[start..];
            let mut size = 0;
            let mut end = rest.len();
            for (index, c) in rest.char_indices() {
                if size + c.len_utf16() > limit {
                    end = index;
                    break;
                }
                size += c.len_utf16();
            }
            if end < rest.len()
                && let Some((boundary, whitespace)) = rest[..end]
                    .char_indices()
                    .rev()
                    .find(|&(_, c)| c.is_whitespace())
                && rest[..boundary].encode_utf16().count() >= limit / 2
            {
                end = boundary + whitespace.len_utf8();
            }
            let part = &rest[..end];
            let cost = qa::estimate_tokens(part).max(
                tokens
                    .saturating_mul(part.encode_utf16().count())
                    .div_ceil(units),
            );
            if !parts.is_empty() && (tokens > budget || used + 1 + cost > budget) {
                windows.push(parts.join("\n\n"));
                parts.clear();
                used = 0;
            }
            if tokens > budget {
                windows.push(part.to_owned());
            } else {
                used += usize::from(!parts.is_empty()) + cost;
                parts.push(part);
            }
            start += end;
        }
    }
    if !parts.is_empty() {
        windows.push(parts.join("\n\n"));
    }
    Ok(windows)
}

pub fn summarize(
    title: &str,
    chunks: &[(String, usize)],
    ticket: &Ticket,
    mut generate: impl FnMut(&str) -> Result<String>,
) -> Result<String> {
    let mut slice = Vec::new();
    for (text, _) in chunks {
        if !slice.is_empty() && slice.len() < 2000 {
            slice.push(b' ' as u16);
        }
        slice.extend(text.encode_utf16().take(2000 - slice.len()));
        if slice.len() == 2000 {
            break;
        }
    }
    let language = crate::language::response_language_utf16(&slice, Language::En);
    let framing = [Mode::Whole, Mode::Partial, Mode::Reduce]
        .into_iter()
        .map(|mode| qa::estimate_tokens(&prompt(language, title, "", mode)))
        .max()
        .unwrap_or_default();
    let system = [Language::En, Language::De]
        .into_iter()
        .map(|language| qa::estimate_tokens(qa::system_prompt(language, Depth::Thorough, true)))
        .max()
        .unwrap_or_default();
    let budget = 8192usize
        .saturating_sub(OUTPUT_TOKENS + 400.max(framing + system + qa::CONTEXT_PACK_MARGIN_TOKENS));
    if budget < 128 {
        return Err(Error::Invalid("Summary context is too small".into()));
    }
    let mut call = |body: &str, mode| {
        ticket.check()?;
        let text = generate(&prompt(language, title, body, mode))?;
        ticket.check()?;
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("The model returned an empty summary".into()));
        }
        Ok(text.to_owned())
    };
    let bodies = windows(
        chunks.iter().map(|(text, tokens)| (text.as_str(), *tokens)),
        budget,
        ticket,
    )?;
    if let [body] = bodies.as_slice() {
        return call(body, Mode::Whole);
    }
    if bodies.is_empty() {
        return Err(Error::Invalid("no_content: No indexed text".into()));
    }
    let mut partials = bodies
        .iter()
        .map(|body| call(body, Mode::Partial))
        .collect::<Result<Vec<_>>>()?;
    for _ in 0..=8 {
        let groups = windows(
            partials.iter().map(|text| (text.as_str(), 0)),
            budget,
            ticket,
        )?;
        if let [body] = groups.as_slice() {
            return call(body, Mode::Reduce);
        }
        if groups.len() >= partials.len() {
            break;
        }
        partials = groups
            .iter()
            .map(|body| call(body, Mode::Reduce))
            .collect::<Result<Vec<_>>>()?;
    }
    Err(Error::Invalid(
        "Summary sections did not condense enough".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Sessions;

    #[test]
    fn splits_large_passages_and_reduces_their_nonempty_summaries() {
        let session = Sessions::default();
        session.publish(session.epoch()).unwrap();
        let ticket = session.ticket().unwrap();
        let passage = "The library opens on Tuesday and closes on Friday. ".repeat(1200);
        let mut partials = 0;
        let result = summarize("Reference", &[(passage, 20_000)], &ticket, |prompt| {
            assert!(qa::estimate_tokens(prompt) + OUTPUT_TOKENS < 8192);
            if prompt.ends_with("Combined summary:") {
                assert!(partials > 1);
                return Ok("The library opens on Tuesday.".into());
            }
            assert!(prompt.contains("Excerpt:"));
            partials += 1;
            Ok("The library is open Tuesday through Friday.".into())
        })
        .unwrap();
        assert_eq!(result, "The library opens on Tuesday.");
    }
}
