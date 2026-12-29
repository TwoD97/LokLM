//! Retrieval-only variants. Never substitute them for the generation prompt.
use crate::{Error, Result};
use regex::Regex;
use std::sync::LazyLock;

pub fn lean(external: bool, memory: Option<u64>) -> bool {
    !external && memory.is_some_and(|bytes| bytes > 0 && bytes <= 4608 * 1024 * 1024)
}

pub fn prompt(query: &str, code: bool) -> String {
    if code {
        format!("The user searches a source-code codebase. Produce 2 variants of the query:\nLine 1: an English translation of the query (if it already is English, a close paraphrase).\nLine 2: the same question using likely code identifier forms (camelCase/PascalCase names, e.g. \"auth klasse\" -> \"AuthService authentication class\").\nCopy any existing code identifiers (camelCase, snake_case, dotted.paths) EXACTLY unchanged. Output strictly two lines, no preamble.\n\nQuery: {query}\n\nVariants:")
    } else {
        format!("Produce 2 paraphrases of the user's search query that retain the original meaning but use different vocabulary so a keyword index can find them. Copy any technical identifiers (camelCase, snake_case, dotted.paths) EXACTLY unchanged. Output strictly two lines, one paraphrase per line, no preamble.\n\nQuery: {query}\n\nParaphrases:")
    }
}

fn normalize(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn identifiers(query: &str) -> Vec<&str> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z_][A-Za-z0-9_.]+[A-Za-z0-9_]").unwrap());
    static SYMBOL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[_.]|[a-z][A-Z]|^[A-Z][a-z].*[A-Z]").unwrap());
    static ABBREV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Za-z]\.)+[A-Za-z]$").unwrap());
    WORD.find_iter(query).map(|m| m.as_str())
        .filter(|s| SYMBOL.is_match(s) && !ABBREV.is_match(s))
        .collect()
}

fn preserves(required: &[&str], line: &str) -> bool {
    if required.is_empty() { return true; }
    let present = identifiers(line);
    required.iter().all(|id| present.contains(id))
}

fn variants(query: &str, result: Result<String>) -> Result<Vec<String>> {
    let mut out = vec![query.to_owned()];
    let raw = match result {
        Err(Error::Revoked) => return Err(Error::Revoked),
        Err(_) => return Ok(out),
        Ok(raw) => raw,
    };
    let required = identifiers(query);
    let mut seen = vec![normalize(query)];
    for line in raw.lines() {
        let line = line.trim_start_matches(|c: char| c.is_whitespace() || c.is_ascii_digit() || "-*.".contains(c)).trim();
        if !(4..240).contains(&line.encode_utf16().count()) || line.chars().any(char::is_control) {
            continue;
        }
        let key = normalize(line);
        if !seen.contains(&key) && preserves(&required, line) {
            seen.push(key);
            out.push(line.to_owned());
            if out.len() == 3 { break; }
        }
    }
    Ok(out)
}

pub enum Progress {
    Start,
    Done(&'static str),
}

/// No generator means lean or unavailable. Decomposition still takes precedence.
/// The optional English bridge is a separate pass outside the expansion row.
pub fn expand(
    query: &str,
    code: bool,
    summary: bool,
    mut generate: Option<impl FnMut(&str) -> Result<String>>,
    mut progress: impl FnMut(Progress),
) -> Result<(String, Vec<String>)> {
    let parts = crate::query_router::split_questions(query);
    let question = parts.join(" ");
    let mut queries = if parts.len() > 1 {
        progress(Progress::Start);
        let queries: Vec<_> = parts.into_iter().map(str::to_owned).collect();
        progress(Progress::Done(match queries.len() {
            2 => "2 questions", 3 => "3 questions", 4 => "4 questions", _ => "5 questions",
        }));
        queries
    } else if !summary && let Some(run) = &mut generate {
        progress(Progress::Start);
        let queries = variants(&question, run(&prompt(&question, code)))?;
        progress(Progress::Done(match queries.len() {
            3 => "3 variants", 2 => "2 variants", _ => "original-only",
        }));
        queries
    } else {
        vec![question.clone()]
    };
    if !(code && queries.len() > 1) && let Some(run) = generate.as_mut()
        && crate::language::iso_language_utf16(&question.encode_utf16().collect::<Vec<_>>())
            .is_some_and(|lang| lang != "en")
    {
        let prompt = format!("Translate this search query to English. Keep any code identifiers (camelCase, snake_case, dotted.paths) EXACTLY unchanged. Output ONLY the translation, one line, no preamble.\n\nQuery: {question}\n\nTranslation:");
        match run(&prompt) {
            Err(Error::Revoked) => return Err(Error::Revoked),
            Ok(raw) => append_translation(&question, &mut queries, &raw),
            Err(_) => (),
        }
    }
    Ok((question, queries))
}

fn append_translation(question: &str, queries: &mut Vec<String>, raw: &str) {
    let Some(line) = raw.lines().map(str::trim).find(|s| s.encode_utf16().count() > 3) else { return; };
    let key = normalize(line);
    if line.encode_utf16().count() < 240 && key.encode_utf16().count() > 3
        && !line.chars().any(char::is_control)
        && preserves(&identifiers(question), line)
        && queries.iter().all(|q| normalize(q) != key)
    {
        queries.push(line.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query_router::split_questions;

    #[test]
    fn split_excludes_answer_constraints_without_dropping_real_topics() {
        assert_eq!(split_questions("Where is Dresden? Answer briefly. Use bullet points."), ["Where is Dresden?"]);
        assert_eq!(split_questions("Wo liegt Dresden? Wo liegt Berlin? Antworte kurz!"), ["Wo liegt Dresden?", "Wo liegt Berlin?"]);
        let long = "Where is Dresden? ".repeat(6);
        assert_eq!(split_questions(&long), [long.trim()]);
    }

    #[test]
    fn variants_preserve_symbols_deduplicate_and_bound_passes() {
        let q = "Find z.B. auth.Token and newUser";
        let raw = "Find Z.B. AUTH.token   and newUser\nLost newUser\n1. Locate auth.Token newUser\n* locate  AUTH.token newUser\n- auth.Token for newUser\nextra auth.Token newUser";
        assert_eq!(variants(q, Ok(raw.into())).unwrap(), [q, "Locate auth.Token newUser", "auth.Token for newUser"]);
        assert_eq!(variants(q, Ok("Locate auth.Token2 newUser\nLocate auth.Token NewUser".into())).unwrap(), [q]);
        assert_eq!(variants(q, Err(Error::Invalid("synthetic".into()))).unwrap(), [q]);
        assert!(matches!(variants(q, Err(Error::Revoked)), Err(Error::Revoked)));
    }

    #[test]
    fn progress_only_describes_real_work_and_cancellation_does_not_finish() {
        let absent: Option<fn(&str) -> Result<String>> = None;
        let mut events = vec![];
        let mut report = |event| match event {
            Progress::Start => events.push("start"),
            Progress::Done(detail) => events.push(detail),
        };
        expand("Where is Dresden?", false, false, absent, &mut report).unwrap();
        let panic_generator = |_: &str| -> Result<String> { panic!("unexpected expansion") };
        expand("Where is Dresden?", false, true, Some(panic_generator), &mut report).unwrap();
        let (_, split) = expand("Where is Dresden? Where is Berlin?", false, false, absent, &mut report).unwrap();
        assert_eq!(split.len(), 2);
        let cancelled = |_: &str| Err(Error::Revoked);
        assert!(matches!(expand("Find Dresden", true, false, Some(cancelled), &mut report), Err(Error::Revoked)));
        assert_eq!(events, ["start", "2 questions", "start"]);
    }

    #[test]
    fn translation_must_be_unique_and_preserve_identifiers() {
        let q = "Wo steht auth.Token?";
        let mut queries = vec![q.to_owned()];
        append_translation(q, &mut queries, "Where is the token?");
        append_translation(q, &mut queries, "Where is auth.TokenCache?");
        append_translation(q, &mut queries, "Where is auth.token?");
        append_translation(q, &mut queries, "Where is auth.Token?\nExtra output");
        append_translation(q, &mut queries, "WHERE is auth.Token?");
        assert_eq!(queries, [q, "Where is auth.Token?"]);
    }

    #[test]
    fn external_selection_never_inherits_local_memory_limits() {
        let edge = 4608 * 1024 * 1024_u64;
        assert!(lean(false, Some(edge)));
        assert!(!lean(false, Some(edge + 1)));
        assert!(!lean(true, Some(edge)));
        assert!(!lean(false, None));
    }
}
