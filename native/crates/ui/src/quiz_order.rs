//! Original renderer ordering, including JavaScript number coercion. The one
//! intentional divergence clamps rand()==1 to the last valid index.
pub fn shuffle<T: Clone>(input: &[T], seed: f64) -> Vec<T> {
    let mut state = if seed.is_finite() {
        seed.trunc().rem_euclid(4_294_967_296.0) as u32
    } else {
        0
    };
    let mut output = input.to_vec();
    for i in (1..output.len()).rev() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let j = ((f64::from(state) / f64::from(u32::MAX)) * (i + 1) as f64).floor() as usize;
        output.swap(i, j.min(i));
    }
    output
}
pub fn options(length: usize, attempt: i64, question: i64) -> Vec<usize> {
    // Keep these as two f64 operations, just like original JS multiplication
    // followed by addition (large safe IDs can produce an inexact seed).
    shuffle(
        &(0..length).collect::<Vec<_>>(),
        attempt as f64 * 31.0 + question as f64,
    )
}
/// Practice can only advance, so it must start at the first unanswered card
/// even if Test navigation already skipped ahead before the first pick.
pub fn mode_cursor(mode: &str, cursor: usize, answered: usize) -> Option<usize> {
    match (mode, answered) {
        ("practice", 0) => Some(0),
        ("test", 0) => Some(cursor),
        _ => None,
    }
}

/// Translate displayed choices back to stored indices in runner order.
/// Duplicate stems are legitimate when merging overlapping decks.
pub fn submission(
    attempt: i64,
    questions: impl Iterator<Item = (i64, usize)>,
    picks: &std::collections::BTreeMap<i64, usize>,
) -> Option<Vec<(i64, usize)>> {
    let answers = questions
        .map(|(id, count)| {
            let display = *picks.get(&id)?;
            Some((id, *options(count, attempt, id).get(display)?))
        })
        .collect::<Option<Vec<_>>>()?;
    (!answers.is_empty() && answers.len() == picks.len()).then_some(answers)
}

/// Match v0.7.4 quizPresentation.ts and keep the result within the name field.
pub fn default_quiz_name(title: &str) -> String {
    let title = match title.rsplit_once('.') {
        Some((base, ext))
            if !base.is_empty()
                && matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "pdf" | "docx" | "doc" | "md" | "markdown" | "txt" | "text" | "json"
                        | "html" | "htm" | "rtf" | "odt" | "epub" | "pptx" | "ppt" | "csv"
                        | "xlsx" | "xls"
                ) => base,
        _ => title,
    };
    let mut length = 0;
    title
        .chars()
        .take_while(|c| {
            length += c.len_utf16();
            length <= 128
        })
        .collect()
}

pub fn score_tone(percent: i64) -> &'static str {
    if percent >= 80 {
        "good"
    } else if percent >= 50 {
        "mid"
    } else {
        "low"
    }
}
pub fn duration(start: i64, end: Option<i64>) -> String {
    let Some(end) = end else {
        return "—".into();
    };
    let secs = end.saturating_sub(start).max(0);
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    #[test]
    fn document_name_preserves_version_suffixes_and_whole_characters() {
        assert_eq!(default_quiz_name("Lecture.v1.PDF"), "Lecture.v1");
        assert_eq!(default_quiz_name("Biology Ch.3"), "Biology Ch.3");
        assert_eq!(default_quiz_name(".md"), ".md");
        let prefix = "A".repeat(127);
        assert_eq!(default_quiz_name(&format!("{prefix}🌍.docx")), prefix);
    }

    #[test]
    fn practice_after_skipping_test_cards_starts_at_zero() {
        assert_eq!(mode_cursor("practice", 42, 0), Some(0));
        assert_eq!(mode_cursor("test", 42, 0), Some(42));
        assert_eq!(mode_cursor("practice", 42, 1), None);
        assert_eq!(mode_cursor("test", 0, 1), None);
    }
    #[test]
    fn large_merged_submission_preserves_keys_and_retry_order() {
        let ids = shuffle(&(1..=57).collect::<Vec<i64>>(), 91.0);
        let questions = || ids.iter().map(|&id| (id, 4));
        let mut picks = ids
            .iter()
            .map(|&id| {
                let key = id as usize % 4;
                (
                    id,
                    options(4, 91, id).iter().position(|&i| i == key).unwrap(),
                )
            })
            .collect();
        let expected = ids.iter().map(|&id| (id, id as usize % 4)).collect();
        let receipt = submission(91, questions(), &picks);
        assert_eq!(receipt, Some(expected));
        assert_eq!(submission(91, questions(), &picks), receipt);
        picks.insert(17, 4);
        assert_eq!(submission(91, questions(), &picks), None);
        picks.remove(&17);
        assert_eq!(submission(91, questions(), &picks), None);
    }
    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../docs/migration/evidence/quiz-ui-reference-20261201/fixture.json"
        ))
        .unwrap()
    }
    #[test]
    fn ordinary_original_helpers_match_and_permutations_preserve_membership() {
        let mut count = 0;
        for row in fixture()["records"].as_array().unwrap() {
            let id = row["id"].as_str().unwrap();
            if row["referenceDefect"] == true {
                continue;
            }
            if id.starts_with("shuffle-") {
                let input: Vec<i64> = serde_json::from_value(row["input"].clone()).unwrap();
                let actual = shuffle(&input, row["seed"].as_f64().unwrap());
                assert_eq!(json!(actual), row["result"], "{id}");
                let mut sorted = actual;
                sorted.sort();
                let mut original = input;
                original.sort();
                assert_eq!(sorted, original);
            } else if id.starts_with("options-") {
                let actual = options(
                    4,
                    row["attemptId"].as_i64().unwrap(),
                    row["questionId"].as_i64().unwrap(),
                );
                assert_eq!(json!(actual), row["result"], "{id}");
                let mut sorted = actual;
                sorted.sort();
                assert_eq!(sorted, [0, 1, 2, 3]);
            } else if id.starts_with("tone-") {
                assert_eq!(
                    score_tone(row["pct"].as_i64().unwrap()),
                    row["result"].as_str().unwrap()
                );
            } else if id.starts_with("duration-") {
                assert_eq!(
                    duration(
                        row["startedAt"].as_i64().unwrap(),
                        row["finishedAt"].as_i64()
                    ),
                    row["result"].as_str().unwrap()
                );
            }
            count += 1;
        }
        assert_eq!(count, 31);
    }
    #[test]
    fn original_endpoint_failure_is_preserved_and_only_invalid_index_is_clamped() {
        let captured = fixture();
        let row = captured["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["referenceDefect"] == true)
            .unwrap();
        assert_eq!(row["seed"], 653637408);
        assert_eq!(row["result"], json!([12, 13, 11, null, 14]));
        let actual = shuffle(&[11, 12, 13, 14], 653637408.0);
        assert_eq!(actual, [12, 13, 11, 14]);
        let mut sorted = actual;
        sorted.sort();
        assert_eq!(sorted, [11, 12, 13, 14]);
        assert!(shuffle::<u8>(&[], 1.0).is_empty());
        assert_eq!(shuffle(&[7], 1.0), [7]);
    }
}
