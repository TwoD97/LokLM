//! Bilingual literal routing and retrieval breadth from the original QA router.

/// Use recent user turns only when they materially strengthen the scoped BM25
/// signal. The returned string is for retrieval, not the conversation prompt.
pub fn contextualize(
    history: &[crate::qa::HistoryMessage],
    query: &str,
    mut score: impl FnMut(&str) -> crate::Result<f64>,
) -> crate::Result<String> {
    use std::sync::LazyLock;
    static DEFINITIONS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(was (ist|sind|war|waren)|wer (ist|sind|war)|what(?:'s| is| are| was| were)|who(?:'s| is| are)|define|definiere)\b").unwrap()
    });
    static COMPARISONS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(untersch(eid|ied)\w*|vergleich\w*|verglichen|gegen[üu]ber|gegenteil|difference|differs?|different|compared?|comparison|contrast)\b").unwrap()
    });
    let query = query.trim();
    if DEFINITIONS.is_match(query) && !COMPARISONS.is_match(query) {
        return Ok(query.to_owned());
    }
    // Keep the entire current question inside both native search limits.
    // Skip an oversized historical turn instead of losing the follow-up at
    // the FTS cutoff or sending an invalid request to the reranker.
    use crate::retrieval::{MAX_TERMS, lexical_terms};
    let mut remaining_bytes = 4096usize.saturating_sub(query.len());
    let mut remaining_terms = MAX_TERMS.saturating_sub(lexical_terms(query).count());
    let mut subjects = Vec::new();
    for turn in history
        .iter()
        .rev()
        .filter(|turn| matches!(turn.role, crate::qa::Role::User))
        .take(2)
    {
        let subject = turn.content.trim();
        if subject.is_empty()
            || subject == query
            || subjects.contains(&subject)
            || subject.len() + 1 > remaining_bytes
        {
            continue;
        }
        let cost = lexical_terms(subject).count();
        if cost == 0 || cost > remaining_terms {
            continue;
        }
        remaining_terms -= cost;
        remaining_bytes -= subject.len() + 1;
        subjects.push(subject);
    }
    if subjects.is_empty() {
        return Ok(query.to_owned());
    }
    let enriched = subjects
        .into_iter()
        .rev()
        .chain([query])
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ");
    let bare = score(query)?;
    let anchored = score(&enriched)?;
    Ok(if anchored > bare.max(1e-6) * 2.0 {
        enriched
    } else {
        query.to_owned()
    })
}

#[test]
fn scoped_signal_uses_only_recent_user_anchors_and_keeps_standalone_questions() {
    use crate::qa::{HistoryMessage, Role};
    let history = [
        HistoryMessage {
            role: Role::User,
            content: "When is the lantern event?".into(),
        },
        HistoryMessage {
            role: Role::Assistant,
            content: "Unverified station".into(),
        },
    ];
    let score = |query: &str| Ok(if query.contains("lantern") { 3.0 } else { 0.0 });
    assert_eq!(
        contextualize(&history, "And the cost?", score).unwrap(),
        "When is the lantern event? And the cost?"
    );
    assert_eq!(
        contextualize(&history, "What is Berlin?", score).unwrap(),
        "What is Berlin?"
    );
    assert_eq!(
        contextualize(&history, "And the cost?", |_| Ok(0.0)).unwrap(),
        "And the cost?"
    );
}

const TITLE_STOPWORDS: &[&str] = &[
    "the",
    "a",
    "an",
    "and",
    "or",
    "of",
    "to",
    "in",
    "on",
    "for",
    "with",
    "is",
    "are",
    "was",
    "were",
    "be",
    "by",
    "at",
    "as",
    "it",
    "der",
    "die",
    "das",
    "den",
    "dem",
    "des",
    "ein",
    "eine",
    "einer",
    "eines",
    "und",
    "oder",
    "von",
    "zu",
    "im",
    "auf",
    "für",
    "mit",
    "ist",
    "sind",
    "wie",
    "was",
    "wo",
    "wann",
    "warum",
    "wer",
    "welche",
    "welcher",
    "welchem",
    "welchen",
    "welches",
    "es",
    "dass",
    "bei",
    "am",
    "zur",
    "zum",
    "nach",
    "auch",
    "nicht",
    "sich",
    "kann",
    "soll",
    "funktioniert",
    "funktionieren",
    "gibt",
];
const SUMMARY_INTENT_TOKENS: &[&str] = &[
    "summarize",
    "summarise",
    "summary",
    "overview",
    "recap",
    "tldr",
    "tl",
    "dr",
    "zusammenfassung",
    "zusammenfassungen",
    "zusammenfassen",
    "kurzfassung",
    "überblick",
    "übersicht",
    "fasse",
    "fass",
    "fasst",
    "fassen",
    "zusammen",
];
const CORPUS_FILLER_TOKENS: &[&str] = &[
    "how",
    "many",
    "number",
    "which",
    "what",
    "list",
    "documents",
    "document",
    "docs",
    "doc",
    "files",
    "file",
    "sources",
    "source",
    "pdfs",
    "pdf",
    "notes",
    "note",
    "do",
    "i",
    "have",
    "got",
    "my",
    "me",
    "all",
    "there",
    "cover",
    "covers",
    "covering",
    "about",
    "regarding",
    "concerning",
    "topic",
    "wie",
    "viele",
    "wieviele",
    "anzahl",
    "welche",
    "welchem",
    "welcher",
    "welches",
    "welchen",
    "liste",
    "zeig",
    "zeige",
    "zeigt",
    "dokumente",
    "dokumenten",
    "dokument",
    "dateien",
    "datei",
    "quellen",
    "quelle",
    "unterlagen",
    "notizen",
    "alle",
    "aller",
    "allen",
    "habe",
    "hab",
    "ich",
    "mir",
    "mich",
    "mein",
    "meine",
    "meiner",
    "meinen",
    "gibt",
    "es",
    "zum",
    "zur",
    "thema",
    "über",
    "ueber",
    "behandeln",
    "behandelt",
    "decken",
    "deckt",
    "ab",
    "gehen",
    "geht",
    "handeln",
    "handelt",
    "steht",
    "stehen",
    "enthalten",
    "enthält",
];
const SUMMARY_PATTERNS: &[&str] = &[
    r"(?-u:\b)summari[sz]e(?-u:\b)",
    r"(?-u:\b)summary(?-u:\b)",
    r"(?-u:\b)tl;?dr(?-u:\b)",
    r"(?-u:\b)overview(?-u:\b)",
    r"(?-u:\b)recap(?-u:\b)",
    r"(?-u:\b)in (a |one )?(few|short) (words|sentences)(?-u:\b)",
    r"zusammenfass",
    r"kurzfassung",
    r"überblick",
    r"übersicht",
    r"(?-u:\b)fass(e|t|en)?(?-u:\b)[^.?!\n]{0,40}(?-u:\b)zusammen(?-u:\b)",
];
const BROAD_PATTERNS: &[&str] = &[
    r"(?-u:\b)list (all|every|each|the)(?-u:\b)",
    r"(?-u:\b)enumerate(?-u:\b)",
    r"(?-u:\b)what are (all|the)(?-u:\b)",
    r"(?-u:\b)which (ones|of|are)(?-u:\b)",
    r"(?-u:\b)every(?-u:\b)",
    r"(?-u:\b)each of(?-u:\b)",
    r"\bboth (documents|sources|files)\b",
    r"\bbeide[nr]? (dokumente[n]?|quellen|dateien)\b",
    r"(?-u:\b)compare(?-u:\b)",
    r"(?-u:\b)contrast(?-u:\b)",
    r"(?-u:\b)differences? between(?-u:\b)",
    r"(?-u:\b)similarit(y|ies)(?-u:\b)",
    r"(?-u:\b)(versus|vs\.?)(?-u:\b)",
    r"(?-u:\b)alle(?-u:\b)",
    r"sämtliche",
    r"(?-u:\b)jede[rs]?(?-u:\b)",
    r"(?-u:\b)welche(?-u:\b)",
    r"(?-u:\b)nenne(?-u:\b)",
    r"(?-u:\b)zähl(e|en)?(?-u:\b)[^.?!\n]{0,40}(?-u:\b)auf(?-u:\b)",
    r"(?-u:\b)vergleich",
    r"(?-u:\b)unterschied",
    r"gegenüber",
];

use crate::qa::{self, Language};
use regex::{Regex, RegexSet};
use std::{collections::BTreeSet, sync::LazyLock};

static SUMMARY: LazyLock<RegexSet> = LazyLock::new(|| {
    RegexSet::new(
        SUMMARY_PATTERNS
            .iter()
            .map(|pattern| format!("(?i){pattern}")),
    )
    .expect("summary patterns")
});
static BROAD: LazyLock<RegexSet> = LazyLock::new(|| {
    RegexSet::new(
        BROAD_PATTERNS
            .iter()
            .map(|pattern| format!("(?i){pattern}")),
    )
    .expect("broad patterns")
});
static TITLE_EXTENSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\.[a-z]{1,8}$").expect("title extension"));
const SCOPE: &str = r"(?:documents?|docs?|files?|sources?|pdfs?|notes?|dokumente?n?|dateien?|quellen?|unterlagen|notizen)(?-u:\b)";
const EN: &str = r"(?:(?:of|my|the|all|these|those|such)\s+){0,3}";
const DE: &str = r"(?:(?:der|die|den|des|von|an|meiner|meine|meinen|alle|aller|dieser|diesen)\s+){0,3}";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CorpusIntent {
    Count,
    List,
}

static CORPUS: LazyLock<Vec<(CorpusIntent, Regex)>> = LazyLock::new(|| {
    [
        (
            CorpusIntent::Count,
            format!(r"(?i)(?-u:\b)(?:how many|number of)\s+{EN}{SCOPE}"),
        ),
        (
            CorpusIntent::Count,
            format!(r"(?i)(?-u:\b)(?:wie ?viele|anzahl)\s+{DE}{SCOPE}"),
        ),
        (
            CorpusIntent::List,
            format!(r"(?i)(?-u:\b)(?:which|list)\s+{EN}{SCOPE}"),
        ),
        (
            CorpusIntent::List,
            format!(r"(?i)(?-u:\b)what\s+{EN}{SCOPE}[^.?!\n]{{0,30}}(?-u:\b)do i have(?-u:\b)"),
        ),
        (
            CorpusIntent::List,
            format!(r"(?i)(?-u:\b)(?:welche[mrns]?|liste)\s+{DE}{SCOPE}"),
        ),
        (
            CorpusIntent::List,
            format!(r"(?i)(?-u:\b)zeig(?:e|t)?\s+(?:mir\s+)?{DE}{SCOPE}"),
        ),
    ]
    .into_iter()
    .map(|(intent, pattern)| (intent, Regex::new(&pattern).expect("corpus pattern")))
    .collect()
});
static BAD_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:['’]|\s+(?:does|did|cited)(?-u:\b))").expect("scope tail")
});

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, 'ä' | 'ö' | 'ü' | 'ß')))
        .filter(|part| !part.is_empty() && !TITLE_STOPWORDS.contains(part))
        .map(str::to_owned)
        .collect()
}

pub fn top_k(query: &str, codebase: bool) -> usize {
    if SUMMARY.is_match(query) {
        12
    } else if codebase || BROAD.is_match(query) {
        8
    } else {
        3
    }
}

pub fn summary_intent(query: &str) -> bool {
    !compound(query) && SUMMARY.is_match(query)
}

fn response_directive(text: &str) -> bool {
    static DIRECTIVES: std::sync::LazyLock<RegexSet> = std::sync::LazyLock::new(|| RegexSet::new([
        r"(?i)^(?:please\s+)?(?:answer|reply|respond)\s+(?:briefly|concisely|in\s+(?:(?:one|a|two|three|\d+)\s+)?(?:(?:short|brief|complete)\s+)?(?:sentences?|paragraphs?|bullet points|plain text|English|German))(?:\s+only)?$",
        r"(?i)^(?:bitte\s+)?(?:antworte|antworten Sie)\s+(?:kurz|knapp|auf\s+(?:Deutsch|Englisch)|in\s+(?:(?:einem|einen|zwei|drei|\d+)\s+)?(?:(?:kurzen|knappen|vollständigen)\s+)?(?:Satz|Sätzen|Absatz|Absätzen|Stichpunkten))$",
        r"(?i)^(?:please\s+)?use\s+(?:ISO(?:[- ]8601)?\s+dates?|bullet points|plain text)$",
        r"(?i)^(?:bitte\s+)?(?:verwende|nutze)\s+(?:ISO(?:[- ]8601)?[- ]?(?:Daten|Datumsangaben)|Stichpunkte|Klartext)$",
        r"(?i)^(?:please\s+)?(?:cite|support|substantiate)\s+(?:both|all|each|every)\s+(?:claims?|statements?|values?|limits?|results?|figures?|facts?)(?:\s+with\s+(?:sources|citations|evidence))?$",
        r"(?i)^(?:please\s+)?cite\s+both\s+(?:documents|sources|files)$",
        r"(?i)^(?:bitte\s+)?(?:belege|belegen Sie)\s+das\s+mit\s+beiden\s+(?:Dokumenten|Quellen|Dateien)$",
        r"(?i)^(?:bitte\s+)?(?:belege|belegen Sie|zitiere|zitieren Sie)\s+(?:beide|alle|jede|jeden|jedes)\s+(?:Angaben?|Aussagen?|Werte?|Grenzen?|Ergebnis(?:se)?)(?:\s+mit\s+(?:Quellen|Belegen|Quellenangaben))?$",
        r"(?i)^(?:please\s+)?(?:(?:briefly|concisely)\s+)?(?:explain|summarize|summarise)\s+(?:the|your)\s+(?:evidence|reasoning|rationale)(?:\s+and\s+(?:(?:the|your)\s+)?(?:evidence|reasoning|rationale))?(?:\s+(?:briefly|concisely))?$",
        r"(?i)^(?:bitte\s+)?(?:(?:kurz|knapp)\s+)?(?:erkläre|erläutere|erklären Sie|erläutern Sie)\s+(?:(?:kurz|knapp)\s+)?(?:die\s+(?:Belege|Begründung|Evidenz)|(?:deine|Ihre)\s+Begründung|den\s+Gedankengang)(?:\s+(?:kurz|knapp))?$",
    ]).unwrap());
    let mut clauses = text.split(['.', '!']).map(str::trim).filter(|s| !s.is_empty()).peekable();
    clauses.peek().is_some() && clauses.all(|clause| DIRECTIVES.is_match(clause))
}

/// Retrieval only. Generation always receives the entire user message.
pub fn split_questions(query: &str) -> Vec<&str> {
    let query = query.trim();
    if query.contains('?') {
        let mut parts = Vec::new();
        let mut last_start = 0;
        let mut offset = 0;
        for segment in query.split_inclusive('?') {
            let start = offset;
            offset += segment.len();
            let part = segment.trim();
            if part.encode_utf16().count() >= 10 && !tokens(part).is_empty() {
                last_start = start;
                parts.push(part);
                if parts.len() > 6 {
                    return vec![query];
                }
            } else if let Some(previous) = parts.last_mut()
                && !part.trim_matches('?').is_empty()
            {
                // Keep a short follow-up with its nearest subject even when
                // prior questions or a formatting tail trigger decomposition.
                *previous = query[last_start..offset].trim();
            }
        }
        if parts.len() > 1 {
            if response_directive(parts.last().unwrap()) {
                parts.pop();
            }
            if parts.len() <= 5 && parts.iter().map(|p| p.len()).sum::<usize>() + parts.len() - 1 <= 4096 {
                return parts;
            }
        }
    }
    vec![query]
}

fn compound(query: &str) -> bool {
    split_questions(query).len() > 1
}

pub fn corpus_intent(query: &str) -> Option<(CorpusIntent, Vec<String>)> {
    let parts = split_questions(query);
    let &[query] = parts.as_slice() else {
        return None;
    };
    // A workspace qualifier describes scope, not a document topic.
    static WORKSPACE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:in (?:this|my|the)|in diesem|in meinem|im) workspace\b").unwrap()
    });
    CORPUS
        .iter()
        .find(|(_, pattern)| {
            pattern
                .find_iter(query)
                .any(|found| !BAD_TAIL.is_match(&query[found.end()..]))
        })
        .map(|(intent, _)| {
            (
                *intent,
                tokens(&WORKSPACE.replace_all(query, " "))
                    .into_iter()
                    .filter(|token| !CORPUS_FILLER_TOKENS.contains(&token.as_str()))
                    .collect(),
            )
        })
}

pub fn summary_target(
    query: &str,
    candidates: impl IntoIterator<Item = (i64, String)>,
    focus: &[i64],
    pinned: Option<i64>,
) -> Option<i64> {
    if let [only] = focus {
        return Some(*only);
    }
    let query: BTreeSet<_> = tokens(query)
        .into_iter()
        .filter(|part| !SUMMARY_INTENT_TOKENS.contains(&part.as_str()))
        .collect();
    let mut scores = Vec::new();
    for (id, title) in candidates {
        if !focus.is_empty() && !focus.contains(&id) {
            continue;
        }
        let title: BTreeSet<_> = tokens(&TITLE_EXTENSION.replace(&title, ""))
            .into_iter()
            .collect();
        let hits = title.intersection(&query).count();
        if hits > 0 {
            scores.push((id, hits as f64 / title.len() as f64));
        }
    }
    scores.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if let Some(&(id, score)) = scores.first()
        && score >= 0.5
    {
        if scores
            .get(1)
            .is_some_and(|runner_up| score < 2. * runner_up.1)
        {
            return None;
        }
        return Some(id);
    }
    pinned.filter(|id| focus.is_empty() || focus.contains(id))
}

pub const CORPUS_LIMIT: usize = 20;
pub struct CorpusDocument {
    pub id: i64,
    pub title: String,
    pub first_chunk: Option<i64>,
    pub chunk_hits: usize,
}

pub fn render_corpus(
    language: Language,
    intent: CorpusIntent,
    theme: &[String],
    docs: &[CorpusDocument],
    scoped: bool,
) -> String {
    if docs.is_empty() {
        return qa::refusal(language).into();
    }
    let n = docs.len();
    let theme = theme.join(" ");
    let mut lines: Vec<_> = docs
        .iter()
        .take(CORPUS_LIMIT)
        .map(|doc| {
            let marker = doc
                .first_chunk
                .map(|chunk| format!(" [doc:{}, chunk:{chunk}]", doc.id))
                .unwrap_or_default();
            let title = qa::citation_literal(&doc.title)
                .replace("~~~", "～～～")
                .replace("$$", "＄＄");
            format!("- {title}{marker}")
        })
        .collect();
    let lead = match language {
        Language::De => {
            let noun = if n == 1 { "Dokument" } else { "Dokumente" };
            let scope = if scoped {
                "in deiner aktuellen Quellen-Auswahl"
            } else {
                "in diesem Workspace"
            };
            match (intent, theme.is_empty(), scoped, n) {
                (CorpusIntent::Count, true, _, _) => {
                    format!("Du hast insgesamt **{n}** {noun} {scope}:")
                }
                (CorpusIntent::Count, false, _, _) => {
                    format!("Du hast **{n}** {noun} zum Thema „{theme}“:")
                }
                (CorpusIntent::List, true, true, _) => {
                    format!("Deine {noun} in der aktuellen Quellen-Auswahl:")
                }
                (CorpusIntent::List, true, false, _) => {
                    format!("Deine {noun} in diesem Workspace:")
                }
                (CorpusIntent::List, false, _, 1) => {
                    format!("Dieses Dokument behandelt „{theme}“:")
                }
                (CorpusIntent::List, false, _, _) => {
                    format!("Diese Dokumente behandeln „{theme}“:")
                }
            }
        }
        Language::En => {
            let noun = if n == 1 { "document" } else { "documents" };
            let scope = if scoped {
                "in your current source selection"
            } else {
                "in this workspace"
            };
            match (intent, theme.is_empty(), n) {
                (CorpusIntent::Count, true, _) => format!("You have **{n}** {noun} {scope}:"),
                (CorpusIntent::Count, false, _) => {
                    format!("You have **{n}** {noun} about “{theme}”:")
                }
                (CorpusIntent::List, true, _) => format!(
                    "Your {noun} {}:",
                    if scoped {
                        "in the current source selection"
                    } else {
                        scope
                    }
                ),
                (CorpusIntent::List, false, 1) => format!("This document covers “{theme}”:"),
                (CorpusIntent::List, false, _) => format!("These documents cover “{theme}”:"),
            }
        }
    };
    if n > CORPUS_LIMIT {
        lines.push(format!(
            "- … {} {}",
            if matches!(language, Language::De) {
                "und"
            } else {
                "and"
            },
            if matches!(language, Language::De) {
                format!("{} weitere", n - CORPUS_LIMIT)
            } else {
                format!("{} more", n - CORPUS_LIMIT)
            }
        ));
    }
    format!("{lead}\n\n{}", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_themes_exclude_scope_and_response_instructions() {
        for query in [
            "What is the number of documents in this workspace?",
            "How many documents do I have? Answer in one short sentence.",
            "Wieviele Dokumente gibt es? Antworte knapp.",
        ] {
            assert_eq!(corpus_intent(query), Some((CorpusIntent::Count, vec![])));
        }
        assert_eq!(corpus_intent("Liste alle Dokumente"), Some((CorpusIntent::List, vec![])));
        assert_eq!(
            corpus_intent("Wieviele Dokumente gibt es zum Thema Optik?"),
            Some((CorpusIntent::Count, vec!["optik".into()]))
        );
        assert_eq!(
            corpus_intent("Which documents cover workspace settings? Answer briefly."),
            Some((CorpusIntent::List, vec!["workspace".into(), "settings".into()]))
        );
    }

    #[test]
    fn short_follow_up_survives_decomposition_after_two_anchors() {
        assert_eq!(
            split_questions("When is the lantern event? And cost? Answer briefly."),
            ["When is the lantern event? And cost?"]
        );
        let history = ["Was ist ein Interpreter?", "Was ist ein Compiler?"].map(|question| {
            qa::HistoryMessage { role: qa::Role::User, content: question.into() }
        });
        for query in ["Vorteile?", "genauer?", "Was ist das Unterscheidungsmerkmal?"] {
            let enriched = contextualize(&history, query, |q| {
                Ok(if q.contains("Interpreter") { 4.0 } else { 1.0 })
            }).unwrap();
            let parts = split_questions(&enriched);
            assert!(parts[0].contains("Interpreter"));
            assert!(parts.join(" ").contains("Compiler"));
            assert!(parts.last().unwrap().ends_with(query));
        }
    }

    #[test]
    fn citation_requests_widen_breadth_without_adding_a_search_arm() {
        for (question, tail) in [
            ("When does the Dresden cargo arrive?", "Cite both documents."),
            ("Wann kommt die Fracht an?", "Belege das mit beiden Quellen."),
        ] {
            let query = format!("{question} {tail}");
            assert_eq!(top_k(&query, false), 8);
            assert_eq!(split_questions(&query), [question]);
        }
        assert_eq!(split_questions("Which policy applies? Cite both documents about Graz.").len(), 2);
    }

    #[test]
    fn corpus_titles_cannot_hide_or_create_markers_across_rows() {
        let docs = ["~~~", "<!--", "[doc:9, chunk:8]"].into_iter().zip(1_i64..)
            .map(|(title, id)| CorpusDocument {
                id, title: title.into(), first_chunk: Some(id + 10), chunk_hits: 1,
            }).collect::<Vec<_>>();
        let answer = render_corpus(Language::En, CorpusIntent::List, &[], &docs, false);
        let ids = crate::citation_markers::extract_citation_markers(&answer)
            .into_iter().map(|m| (m.document_id, m.chunk_id)).collect::<Vec<_>>();
        assert_eq!(ids, [(1, 11), (2, 12), (3, 13)]);
    }

    #[test]
    fn corpus_gate_preserves_content_questions_and_named_breadth() {
        assert_eq!(
            corpus_intent("How many documents do I have?"),
            Some((CorpusIntent::Count, vec![]))
        );
        assert_eq!(
            corpus_intent("Welche Dokumente behandeln Strom?"),
            Some((CorpusIntent::List, vec!["strom".into()]))
        );
        assert!(corpus_intent("How many sources does Chapter 3 mention?").is_none());
        assert!(
            corpus_intent("How many documents do I have? What is the source material?").is_none()
        );
        assert!(summary_intent("Fasse bitte Kapitel 3 zusammen"));
        assert_eq!(top_k("Compare the methods", false), 8);
        assert_eq!(top_k("How does it work?", true), 8);
    }
}
