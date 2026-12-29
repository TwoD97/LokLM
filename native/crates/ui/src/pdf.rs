//! Pure citation and page helpers shared by the reader and host-side tests.
use crate::answer_parts;
use serde_json::Value;
use std::collections::HashMap;
use std::ops::Range;

pub fn same_citation(expected: &Value, source: &Value) -> bool {
    ["document_id", "chunk_id"].iter().all(|key| {
        expected[*key].as_i64().is_some_and(|id| id > 0) && expected[*key] == source[*key]
    }) && expected["text"]
        .as_str()
        .is_none_or(|text| source["text"] == text)
}

pub fn current_reply(request: &Value, response: &Value, workspace: &Value) -> bool {
    request["workspace"].is_u64()
        && request["workspace"] == *workspace
        && response["workspace"] == *workspace
        && request["revision"].is_string()
        && request["revision"] == response["revision"]
        && ["document_id", "chunk_id", "page", "offset"]
            .iter()
            .all(|key| request[*key].is_u64() && response[*key] == request[*key])
}

pub fn page_range(source: &Value) -> Option<(u32, u32)> {
    let number = |key: &str| u32::try_from(source[key].as_u64()?).ok().filter(|n| *n > 0);
    let start = number("page_from")?;
    Some((start, number("page_to").unwrap_or(start).max(start)))
}

pub fn is_pdf(source: &Value, doc: &Value) -> bool {
    source["chunk_id"].as_i64().is_some_and(|id| id > 0)
        && doc["id"].as_i64().is_some_and(|id| id > 0)
        && source["document_id"] == doc["id"]
        && (doc["mime_type"] == "application/pdf"
            || doc["source_path"]
                .as_str()
                .is_some_and(|p| p.to_ascii_lowercase().ends_with(".pdf")))
}

// A failed preview may only know the last indexed passage. Keep the physical
// page count for this revision, including trailing pages without any text.
pub fn page_limits(reply: &Value, known: Option<u32>, cited_end: u32) -> (Option<u32>, u32) {
    let positive = |value: &Value| u32::try_from(value.as_u64()?).ok().filter(|n| *n > 0);
    let count = positive(&reply["preview"]["count"]).or(known);
    let last = count.unwrap_or_else(|| positive(&reply["last"]).unwrap_or(0).max(cited_end));
    (count, last)
}

pub fn page_input(value: &str, last: u32) -> Option<u32> {
    value
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=last).contains(n))
}

pub fn citation_context(answer: &str, citations: &[Value], hits: &[Value], id: i64) -> Vec<String> {
    if answer.len() > 262144 || citations.len() > 256 {
        return vec![];
    }
    let parts = answer_parts::segments(answer, citations, hits);
    let mut snippets = Vec::new();
    let mut previous = "";
    for part in &parts {
        if part.chunk_id.is_none() && !part.text.trim().is_empty() {
            previous = part.text.trim();
        } else if part.chunk_id == Some(id) && !previous.is_empty() {
            let from = previous.char_indices().rev().nth(511).map_or(0, |(i, _)| i);
            snippets.push(previous[from..].to_string());
            if snippets.len() == 8 {
                break;
            }
        }
    }
    if snippets.is_empty() {
        snippets.push(answer.chars().take(2048).collect());
    }
    snippets
}

fn words(text: &str) -> Vec<(usize, String)> {
    let mut cursor = 0;
    text.split_inclusive(|c: char| !c.is_alphanumeric())
        .filter_map(|s| {
            let start = cursor;
            cursor += s.len();
            let word = s.trim_end_matches(|c: char| !c.is_alphanumeric());
            (!word.is_empty()).then(|| (start, word.to_lowercase()))
        })
        .take(16384)
        .collect()
}

/// Longest contiguous runs per snippet. Require three words (or the entire
/// short quote), ignore case and punctuation, retain original UTF-8 boundaries.
pub fn highlights(text: &str, snippets: &[String]) -> Vec<Range<usize>> {
    let tokens = words(text);
    let mut spans = Vec::new();
    for snippet in snippets.iter().take(8) {
        let query = words(snippet);
        if query.is_empty() {
            continue;
        }
        let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
        for (j, (_, word)) in query.iter().enumerate() {
            positions.entry(word).or_default().push(j);
        }
        let mut runs = vec![(0, 0); query.len() + 1];
        let mut best = 0;
        let mut ends = Vec::new();
        for (i, (_, word)) in tokens.iter().enumerate() {
            let Some(indices) = positions.get(word.as_str()) else {
                continue;
            };
            for &j in indices.iter().rev() {
                let (prev, length) = runs[j];
                let size = if prev == i { length + 1 } else { 1 };
                runs[j + 1] = (i + 1, size);
                if size > best {
                    best = size;
                    ends.clear();
                }
                // Keep repeated exact quotes navigable without generating an
                // unbounded number of marks for a common search term.
                if size == best && ends.len() < 64 && (ends.is_empty() || size == query.len()) {
                    ends.push(i + 1);
                }
            }
        }
        if best < query.len().min(3) {
            continue;
        }
        for end in ends {
            let start = tokens[end - best].0;
            let tail = tokens[end - 1].0;
            let stop = tail
                + text[tail..]
                    .find(|c: char| !c.is_alphanumeric())
                    .unwrap_or(text.len() - tail);
            if stop - start >= 5 {
                spans.push(start..stop);
            }
        }
    }
    spans.sort_by_key(|s| s.start);
    let mut merged: Vec<Range<usize>> = vec![];
    for span in spans {
        if let Some(last) = merged.last_mut()
            && span.start <= last.end
        {
            last.end = last.end.max(span.end);
        } else {
            merged.push(span);
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stale_replies_and_reused_chunk_ids_are_rejected() {
        let request = json!({"workspace":3,"revision":"original","document_id":1,"chunk_id":4,"page":8,"offset":0});
        assert!(current_reply(&request, &request, &json!(3)));
        assert!(!current_reply(&request, &request, &json!(9)));
        for key in [
            "workspace",
            "revision",
            "document_id",
            "chunk_id",
            "page",
            "offset",
        ] {
            let mut other = request.clone();
            other[key] = json!(22);
            assert!(!current_reply(&request, &other, &json!(3)));
        }
        let hit = json!({"document_id":1,"chunk_id":4,"text":"original"});
        assert!(same_citation(&hit, &hit));
        assert!(!same_citation(
            &hit,
            &json!({"document_id":1,"chunk_id":4,"text":"changed"})
        ));
        assert!(!same_citation(&Value::Null, &Value::Null));
    }

    #[test]
    fn saved_answer_matches_ignore_gaps_and_empty_queries() {
        let snippets = citation_context("one two three", &[], &[], 4);
        let found = highlights("One, TWO\nthree!", &snippets);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0], 0..14);
        assert!(highlights("one thing two three", &snippets).is_empty());
        assert!(highlights("one thing two three", &["…".into()]).is_empty());
    }

    #[test]
    fn repeated_quotes_are_navigable_without_duplicate_or_unbounded_marks() {
        let query = vec!["green river".to_owned(); 2];
        let text = "Green river, green river!";
        assert_eq!(highlights(text, &query), [0..11, 13..24]);
        assert_eq!(highlights(&"green river ".repeat(100), &query).len(), 64);
    }

    #[test]
    fn preview_bounds_survive_failures_and_override_incorrect_index_ranges() {
        let indexed = json!({"last":7,"preview":{"error":"runtime"}});
        assert_eq!(page_limits(&indexed, None, 4), (None, 7));
        assert_eq!(page_limits(&indexed, Some(12), 4), (Some(12), 12));
        for error in ["range", "render"] {
            let failed = json!({"last":99,"preview":{"count":12,"error":error}});
            assert_eq!(page_limits(&failed, None, 99), (Some(12), 12));
        }
        for bad in [json!(0), json!(-1), json!(4294967296u64), Value::Null] {
            let malformed = json!({"preview":{"count":bad}});
            assert_eq!(page_limits(&malformed, None, 4), (None, 4));
        }
    }

    #[test]
    fn scoped_pdf_and_spanning_page_bounds() {
        let mut source = json!({"chunk_id":4,"document_id":8,"page_from":17,"page_to":20});
        assert!(is_pdf(&source, &json!({"id":8,"source_path":"A.PDF"})));
        assert!(!is_pdf(
            &source,
            &json!({"id":9,"mime_type":"application/pdf"})
        ));
        assert!(!is_pdf(&Value::Null, &Value::Null));
        assert_eq!(page_range(&source), Some((17, 20)));
        source["page_to"] = json!(4);
        assert_eq!(page_range(&source), Some((17, 17)));
        source["page_from"] = json!(0);
        assert_eq!(page_range(&source), None);
        for bad in ["0", "-1", "1.5", "21", "4294967296"] {
            assert_eq!(page_input(bad, 20), None);
        }
        assert_eq!(page_input(" 20 ", 20), Some(20));
    }

    #[test]
    fn unicode_verified_marker_context_and_disjoint_matches() {
        let prefix = "👋 Über den grünen Fluss ";
        let marker = "[doc:8, chunk:4]";
        let start = prefix.encode_utf16().count();
        let citations =
            [json!({"documentId":8,"chunkId":4,"start":start,"end":start+marker.len()})];
        let hits = [json!({"document_id":8,"chunk_id":4})];
        let mut snippets =
            citation_context(&format!("{prefix}{marker} ignored"), &citations, &hits, 4);
        assert_eq!(snippets, [prefix.trim()]);
        snippets.push("den grünen Fluss".into());
        snippets.push("other quoted phrase".into());
        let text = "🙂 ÜBER den\ngrünen Fluss. Noch mehr. Other quoted phrase!";
        let matched: Vec<_> = highlights(text, &snippets)
            .into_iter()
            .map(|r| &text[r])
            .collect();
        assert_eq!(matched, ["ÜBER den\ngrünen Fluss", "Other quoted phrase"]);
        assert!(highlights("den grünen Baum", &snippets).is_empty());
    }
}
