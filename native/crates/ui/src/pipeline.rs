//! Pure display rules for live frames and restored assistant messages.
use serde_json::Value;

pub fn stage(row: &Value, german: bool) -> &'static str {
    let labels = match row["stage"].as_str() {
        Some("route") => ("Choosing an answer path", "Antwortweg auswählen"),
        Some("contextualize") => ("Adding conversation context", "Gesprächskontext ergänzen"),
        Some("expand_queries") => ("Expanding the search", "Suche erweitern"),
        Some("retrieve") => ("Finding passages", "Textstellen suchen"),
        Some("rerank") => ("Reranking results", "Treffer neu bewerten"),
        Some("summarize") => ("Summarizing the document", "Dokument zusammenfassen"),
        Some("corpus") => ("Checking the document list", "Dokumentliste prüfen"),
        Some("evidence") => ("Checking evidence", "Belege prüfen"),
        Some("prefill") => ("Preparing the answer", "Antwort vorbereiten"),
        _ => ("Processing", "Verarbeitung"),
    };
    if german { labels.1 } else { labels.0 }
}

pub fn detail(row: &Value, german: bool) -> String {
    let labels = match row["detail"].as_str().unwrap_or_default() {
        "corpus" => ("Document list", "Dokumentliste"),
        "summary" => ("Summary", "Zusammenfassung"),
        "retrieval" => ("Passage search", "Textsuche"),
        "history" => ("Used earlier messages", "Frühere Nachrichten verwendet"),
        "unchanged" => ("Original question", "Ursprüngliche Frage"),
        "2 questions" => ("2 questions", "2 Fragen"),
        "3 questions" => ("3 questions", "3 Fragen"),
        "4 questions" => ("4 questions", "4 Fragen"),
        "5 questions" => ("5 questions", "5 Fragen"),
        "original-only" => ("No extra paraphrases", "Keine weiteren Umformulierungen"),
        "2 variants" => ("2 variants", "2 Varianten"),
        "3 variants" => ("3 variants", "3 Varianten"),
        "code-no-rank" => ("Code search without reranking", "Codesuche ohne Neubewertung"),
        "lexical" => ("Keyword search", "Stichwortsuche"),
        "hybrid" => ("Hybrid search", "Kombinierte Suche"),
        "rank-policy" => ("Local reranking skipped by policy", "Lokale Neubewertung gemäß Einstellung übersprungen"),
        "rank-off" => ("Reranking off", "Neubewertung aus"),
        "rank-unloaded" => ("Reranker not loaded", "Modell zur Neubewertung nicht geladen"),
        "rank-unavailable" => ("Reranker unavailable", "Neubewertung nicht verfügbar"),
        "no-matches" => ("No matching passages", "Keine passenden Textstellen"),
        "retrieval-fallback" => ("Using search results", "Suchtreffer verwendet"),
        "bundled" => ("Local model", "Lokales Modell"),
        "ollama" => ("Ollama", "Ollama"),
        "bundled-fallback" => ("Local fallback model", "Lokales Ersatzmodell"),
        "excerpts" => ("Source excerpts", "Quellenauszüge"),
        // Preserve Electron's bounded per-turn notes as plain text.
        other => return other.to_owned(),
    };
    if german { labels.1 } else { labels.0 }.to_owned()
}

fn duration(ms: f64, german: bool) -> String {
    if ms < 1000.0 { return format!("{ms:.0} ms"); }
    let text = format!("{:.2} s", ms / 1000.0);
    if german { text.replace('.', ",") } else { text }
}

pub fn time(row: &Value, live: bool, german: bool) -> String {
    if row["status"] == "running" {
        return match (live, german) {
            (true, _) => "…",
            (_, true) => "Unvollständig",
            _ => "Incomplete",
        }.into();
    }
    row["durationMs"].as_f64().map(|ms| duration(ms, german)).unwrap_or_default()
}

pub fn summary(rows: &[Value], live: bool, german: bool) -> String {
    let running = rows.iter().find(|row| row["status"] == "running");
    if live && let Some(row) = running.or_else(|| rows.last()) {
        return format!("{}…", stage(row, german));
    }
    if running.is_some() {
        return if german { "Unvollständig" } else { "Incomplete" }.into();
    }
    let total = rows.iter().filter_map(|row| row["durationMs"].as_f64()).sum();
    format!("{} · {}", if german { "Fertig" } else { "Done" }, duration(total, german))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn live_and_interrupted_stages_are_distinct_from_completed_timings() {
        let mut rows = vec![
            json!({"stage":"retrieve","status":"done","durationMs":250}),
            json!({"stage":"prefill","status":"running"}),
        ];
        assert_eq!(summary(&rows, true, true), "Antwort vorbereiten…");
        assert_eq!(summary(&rows, false, false), "Incomplete");
        assert_eq!(time(&rows[1], false, true), "Unvollständig");
        rows[1] = json!({"stage":"prefill","status":"done","durationMs":1000});
        assert_eq!(summary(&rows, false, false), "Done · 1.25 s");
        assert_eq!(summary(&rows, false, true), "Fertig · 1,25 s");
        assert_eq!(time(&rows[0], false, true), "250 ms");
    }

    #[test]
    fn expansion_counts_and_evidence_are_localized_without_claiming_success() {
        assert_eq!(detail(&json!({"detail":"2 questions"}), true), "2 Fragen");
        assert_eq!(detail(&json!({"detail":"3 variants"}), true), "3 Varianten");
        assert_eq!(detail(&json!({"detail":"original-only"}), false), "No extra paraphrases");
        let row = json!({"stage":"evidence","status":"running"});
        assert_eq!(stage(&row, true), "Belege prüfen");
        assert_eq!(time(&row, false, false), "Incomplete");
    }

    #[test]
    fn provider_fallback_and_skipped_stages_keep_their_actual_reason() {
        assert_eq!(detail(&json!({"detail":"rank-unloaded"}), false), "Reranker not loaded");
        assert_eq!(detail(&json!({"detail":"rank-off"}), true), "Neubewertung aus");
        assert_eq!(detail(&json!({"detail":"bundled-fallback"}), true), "Lokales Ersatzmodell");
        assert_eq!(detail(&json!({"detail":"4 candidates"}), false), "4 candidates");
    }
}
