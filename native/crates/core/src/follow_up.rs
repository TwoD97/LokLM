//! Retrieval-only follow-ups. The answer prompt and stored message retain the original question.
use crate::{
    Error, Result,
    qa::{HistoryMessage, Role},
    query_router,
    session::Ticket,
};
use regex::Regex;
use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};

const MAX_TURNS: usize = 6;
const MAX_TURN_CHARS: usize = 600;
const MAX_OUTPUT_CHARS: usize = 400;
const TIMEOUT: Duration = Duration::from_secs(5);

static META: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(genauer|ausf[üu]hrlicher|detaillierter|pr[äa]ziser|mehr|weiter|warum|wieso|weshalb|",
        r"und|erkl[äa]r\w*|zusammenfass\w*|fasse|k[üu]rzer|einfacher|nochmal|beispiel\w*|",
        r"more|elaborate|continue|go ?on|expand|why|details?|in more detail|tell me more|again|",
        r"summar(y|ise|ize)|recap|simpler|shorter|examples?)\b",
    )).unwrap()
});

fn prompt(history: &[HistoryMessage], query: &str) -> String {
    let mut turns = history
        .iter()
        .rev()
        .filter(|m| m.role == Role::User)
        .take(MAX_TURNS)
        .collect::<Vec<_>>();
    turns.reverse();
    let mut lines = String::new();
    for turn in turns {
        lines.push_str("User: ");
        // Match JS string length without splitting a surrogate pair.
        let mut units = 0;
        for c in turn.content.chars() {
            units += c.len_utf16();
            if units > MAX_TURN_CHARS {
                lines.push('…');
                break;
            }
            lines.push(c);
        }
        lines.push('\n');
    }
    format!(
        "You are rewriting a follow-up question into a standalone search query for a document-retrieval system.\n\
        Use the conversation to resolve pronouns and \"more / also / again\" references. Keep the user's language. \
        Output ONLY the rewritten query on a single line — no quotes, no preamble, no explanation. \
        If the question is already standalone, return it unchanged.\n\n\
        Conversation:\n{lines}\nFollow-up question: {query}\n\nStandalone query:"
    )
}

// A conservative approximation of names. Exempt question words and ordinary
// German nouns that refer to the conversation itself, e.g. "erste Stadt".
static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(I|My|We|You|What|Who|How|Which|When|Why|Where|And|Tell|Compare|Is|Does|Do|Can|The|It|Its|",
        r"Was|Wer|Wie|Welch(e|er|es|em|en)|Wann|Wo|Und|Von|Vergleiche|Ist|Der|Die|Das|Er|Sie|Es|",
        r"Stadt|Gespräch|Unterhaltung|Konversation|Frage|Fragen|Städte|Zweite|Erste)$",
    )).unwrap()
});

fn preserves_literals(query: &str, candidate: &str) -> bool {
    static LITERAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#""[^"]+"|“[^”]+”|„[^“]+“|«[^»]+»|'[^']+'|`[^`]+`|"#,
            r"\b[\w-]*\d[\w-]*(?:[.,:/]\d+)*\b|\b\w+[._]\w+\b|\b\p{Lu}[\w-]*\b",
        ))
        .unwrap()
    });
    LITERAL.find_iter(query).all(|m| {
        let s = m.as_str();
        GENERIC.is_match(s)
            || candidate.match_indices(s).any(|(i, _)| {
                !candidate[..i].ends_with(char::is_alphanumeric)
                    && !candidate[i + s.len()..].starts_with(char::is_alphanumeric)
            })
    })
}

fn clean<'a>(raw: &'a str, query: &str, input: &str) -> Option<&'a str> {
    static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"(?i)^(query|search|standalone query|rewritten|user question|follow[- ]?up|here is.*?):\s*"
    ).unwrap()
    });
    fn unwrap_line(line: &str) -> &str {
        let line = line.trim();
        for ch in ['`', '\'', '"'] {
            if let Some(inner) = line.strip_prefix(ch).and_then(|s| s.strip_suffix(ch)) {
                return inner.trim();
            }
        }
        line
    }
    let line = unwrap_line(raw.lines().find(|line| !line.trim().is_empty())?);
    let line = unwrap_line(PREFIX.find(line).map_or(line, |m| &line[m.end()..]));
    if line.encode_utf16().count() > MAX_OUTPUT_CHARS
        || line.contains(['<', '>'])
        || line.contains("[doc:")
        || !preserves_literals(query, line)
    {
        return None;
    }
    // Require a lexical anchor in the actual questions, excluding the instructions.
    if query.trim() == line {
        return Some(line);
    }
    let questions = input.split_once("Conversation:\n")?.1;
    let words = |c: char| !c.is_alphanumeric();
    let known = questions.to_lowercase();
    let terms = known.split(words).collect::<std::collections::HashSet<_>>();
    let mut grounded = false;
    for word in line.split(words).filter(|s| !s.is_empty()) {
        let lower = word.to_lowercase();
        if terms.contains(lower.as_str()) {
            grounded |= lower.chars().count() >= 3
                && !matches!(
                    lower.as_str(),
                    "the"
                        | "what"
                        | "was"
                        | "who"
                        | "its"
                        | "and"
                        | "der"
                        | "die"
                        | "das"
                        | "wie"
                        | "wer"
                        | "ist"
                        | "und"
                        | "user"
                        | "query"
                        | "standalone"
                        | "follow"
                        | "question"
                );
        } else if word.chars().any(char::is_numeric)
            || (word.starts_with(char::is_uppercase) && !GENERIC.is_match(word))
        {
            // Do not introduce a new number or a name absent from this conversation.
            return None;
        }
    }
    grounded.then_some(line)
}

/// Pass a generator only for a ready, non-lean model. A child deadline bounds
/// speculative work without cancelling the answer on a slow provider.
pub fn contextualize(
    history: &[HistoryMessage],
    query: &str,
    ticket: &Ticket,
    generate: Option<impl FnOnce(&str, usize, &Ticket) -> Result<String>>,
    score: impl FnMut(&str) -> Result<f64>,
) -> Result<String> {
    ticket.check()?;
    let Some(last) = history.iter().rev().find(|m| m.role == Role::User) else {
        return Ok(query.to_owned());
    };
    if let Some(generate) = generate {
        let last = last.content.trim();
        if query.split_whitespace().count() <= 3
            && let Some(meta) = META.find(query.trim())
            && !last.is_empty()
            && last.len() <= 4096
            && preserves_literals(&query.trim()[meta.end()..], last)
        {
            return Ok(last.to_owned());
        }
        let input = prompt(history, query);
        let child = ticket.clone().with_deadline(Instant::now() + TIMEOUT);
        let result = generate(&input, 96, &child);
        let rewrite = checked_output(ticket, &child, result, query, &input)?;
        // A relative "first" inside a sliding window can point to the wrong
        // subject. Keep older messages out of the model prompt. For an explicit
        // reference to the start, anchor retrieval to the original user turn
        // if the rewrite failed or the first turn was outside that window.
        if (rewrite.is_none()
            || history.iter().filter(|m| m.role == Role::User).count() > MAX_TURNS)
            && let Some(anchor) = first_reference(history, query)
        {
            return Ok(anchor);
        }
        if let Some(rewrite) = rewrite {
            return Ok(rewrite);
        }
    }
    let result = query_router::contextualize(history, query, score);
    ticket.check()?;
    result
}

fn first_reference(history: &[HistoryMessage], query: &str) -> Option<String> {
    static FIRST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(first\b.{0,80}\bI (asked|mentioned)|",
            r"erste[snmr]?\b.{0,80}\bich\b.{0,80}\b(gefragt|erwähnt))\b"
        ))
        .unwrap()
    });
    // At the storage limit the beginning may already have been dropped.
    if history.len() >= 512 || !FIRST.is_match(query) {
        return None;
    }
    let first = history
        .iter()
        .find(|m| m.role == Role::User)?
        .content
        .trim();
    if first.is_empty()
        || first.encode_utf16().count() + 1 + query.encode_utf16().count() > MAX_OUTPUT_CHARS
    {
        return None;
    }
    Some(format!("{first} {query}"))
}

fn checked_output(
    ticket: &Ticket,
    child: &Ticket,
    result: Result<String>,
    query: &str,
    input: &str,
) -> Result<Option<String>> {
    ticket.check()?;
    if child.check().is_err() {
        return Ok(None);
    }
    match result {
        Err(Error::Revoked) => Err(Error::Revoked),
        Ok(raw) => Ok(clean(&raw, query, input).map(str::to_owned)),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Sessions;

    fn session() -> (Sessions, Ticket) {
        let sessions = Sessions::default();
        sessions.publish(0).unwrap();
        let ticket = sessions.ticket().unwrap();
        (sessions, ticket)
    }

    fn user(content: &str) -> HistoryMessage {
        HistoryMessage {
            role: Role::User,
            content: content.into(),
        }
    }

    #[test]
    fn only_six_recent_user_turns_clipped_on_utf16_boundaries() {
        let mut history = vec![
            user("outside"),
            user(&format!("{}😀hidden", "a".repeat(599))),
        ];
        for word in ["two", "three", "four", "five", "six"] {
            history.push(user(word));
            history.push(HistoryMessage {
                role: Role::Assistant,
                content: "poison".into(),
            });
        }
        let input = prompt(&history, "now?");
        assert_eq!(input.matches("User: ").count(), 6);
        for omitted in ["outside", "poison", "😀", "hidden"] {
            assert!(!input.contains(omitted));
        }
        assert!(input.contains("…\nUser: two\nUser: three\nUser: four\nUser: five\nUser: six\n\nFollow-up question: now?"));
    }

    #[test]
    fn timeouts_only_retire_the_child_but_cancel_and_lock_propagate() {
        let (_, ticket) = session();
        let expired = ticket.clone().with_deadline(Instant::now());
        for result in [Ok("stale".into()), Err(Error::Revoked)] {
            assert_eq!(
                checked_output(&ticket, &expired, result, "", "").unwrap(),
                None
            );
            ticket.check().unwrap();
        }
        for lock in [true, false] {
            let (sessions, ticket) = session();
            let result = contextualize(
                &[user("Vienna")],
                "Its code?",
                &ticket,
                Some(|_: &str, _, child: &Ticket| {
                    if lock {
                        sessions.revoke()
                    } else {
                        ticket.cancel()
                    }
                    assert!(child.check().is_err());
                    Ok("Vienna code?".into())
                }),
                |_| panic!("no retrieval after revocation"),
            );
            assert!(matches!(result, Err(Error::Revoked)));
        }
    }

    #[test]
    fn invalid_rewrites_and_unavailable_models_use_scoped_signal() {
        let (_, ticket) = session();
        let history = [user("Vienna train")];
        let query = "And does Mira Keller use platform 6 for \"blue sky\"?";
        let score = |s: &str| Ok(if s.starts_with("Vienna") { 9.0 } else { 1.0 });
        let expected = format!("Vienna train {query}");
        #[allow(clippy::type_complexity)]
        let absent: Option<fn(&str, usize, &Ticket) -> Result<String>> = None;
        assert_eq!(
            contextualize(&history, query, &ticket, absent, score).unwrap(),
            expected
        );
        for bad in [
            "",
            "  \n",
            "!!!",
            "Vienna Mira Keller 60 \"blue sky\"",
            "Vienna Mina Keller 6 \"blue sky\"",
            "Vienna Mira Keller 6 blue sky",
            "Vienna Mira Keller 6 \"blue sky\" 47",
            &format!("{query}{}", "x".repeat(400)),
        ] {
            let result = contextualize(
                &history,
                query,
                &ticket,
                Some(|_: &str, _, _: &Ticket| Ok(bad.into())),
                score,
            )
            .unwrap();
            assert_eq!(result, expected, "{bad}");
        }
        let error = |_: &str, _, _: &Ticket| Err(Error::Invalid("offline".into()));
        assert_eq!(
            contextualize(&history, query, &ticket, Some(error), score).unwrap(),
            expected
        );
        assert!(
            clean(
                "unrelated gibberish",
                "its code?",
                &prompt(&history, "its code?")
            )
            .is_none()
        );
    }

    #[test]
    fn short_meta_anchors_but_named_topic_changes_survive() {
        let (_, ticket) = session();
        let history = [user("What is the Vienna code?")];
        for query in ["Tell me more", "Ausführlicher bitte", "Go on", "Warum?"] {
            let never = |_: &str, _, _: &Ticket| -> Result<String> { panic!() };
            assert_eq!(
                contextualize(&history, query, &ticket, Some(never), |_| panic!()).unwrap(),
                history[0].content
            );
        }
        let query = "Und Berlin?";
        let result = contextualize(
            &history,
            query,
            &ticket,
            Some(|_: &str, _, _: &Ticket| Ok(query.into())),
            |_| panic!(),
        );
        assert_eq!(result.unwrap(), query);
        let input = prompt(&history, "And its code?");
        assert!(clean("What is the Berlin code?", "And its code?", &input).is_none());
        assert!(clean("Berlin train code?", "And its code?", &input).is_none());
    }

    #[test]
    fn first_reference_survives_a_sliding_window_or_failed_rewrite() {
        let (_, ticket) = session();
        let history = [
            "Vienna", "Hamburg", "Dresden", "Tallinn", "Porto", "Lyon", "Graz", "Bremen",
        ]
        .map(user);
        for question in [
            "The first city I asked about?",
            "Die erste Stadt, nach der ich gefragt habe?",
        ] {
            let result = contextualize(
                &history,
                question,
                &ticket,
                Some(|input: &str, _, _: &Ticket| {
                    assert!(!input.contains("Vienna"));
                    Ok("Dresden".into())
                }),
                |_| panic!(),
            )
            .unwrap();
            assert_eq!(result, format!("Vienna {question}"));
            let failed = contextualize(
                &history[..6],
                question,
                &ticket,
                Some(|_: &str, _, _: &Ticket| Ok(String::new())),
                |_| panic!(),
            )
            .unwrap();
            assert_eq!(failed, result);
        }
        assert!(first_reference(&history, "What was the first train in Bremen?").is_none());
    }

    #[test]
    fn no_user_history_skips_the_model() {
        let (_, ticket) = session();
        let history = [HistoryMessage {
            role: Role::Assistant,
            content: "poison".into(),
        }];
        let never = |_: &str, _, _: &Ticket| -> Result<String> { panic!() };
        for prior in [&history[..], &[]] {
            assert_eq!(
                contextualize(prior, "Why?", &ticket, Some(never), |_| panic!()).unwrap(),
                "Why?"
            );
        }
    }
}
