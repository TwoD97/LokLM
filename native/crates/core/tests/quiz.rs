use loklm_core::qa;
use loklm_core::quiz::{self, QuizError, RejectionReason};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FIXTURE: &[u8] =
    include_bytes!("../../../../docs/migration/evidence/quiz-reference-20261201/fixture.json");

fn fixture() -> Value {
    assert_eq!(
        hex::encode(Sha256::digest(FIXTURE)),
        "68e267137b61539f5f7c277c86021897a1739981387b9bff833a7feebcdc8ec9"
    );
    serde_json::from_slice(FIXTURE).unwrap()
}

fn row<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows.as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap()
}

fn grounded_prompt_from_reference(prompt: &str) -> String {
    prompt
        .replace(
            "- Test understanding or application, NOT trivial recall.",
            "- Ask about one fact explicitly stated in the source per question. If the source only says when something happened, ask when it happened. Do not infer its purpose or who participated.",
        )
        .replace(
            "- Teste Verständnis oder Anwendung, NICHT triviales Auswendiglernen.",
            "- Frage nach genau einer ausdrücklich genannten Tatsache pro Frage. Wenn die Quelle nur sagt, wann etwas stattfand, frage nach dem Zeitpunkt. Leite daraus keinen Zweck und keine zusätzlichen Beteiligten ab.",
        )
        .replace("all plausible, exactly ONE correct.", "all plausible and of the same kind, exactly ONE correct.")
        .replace("alle plausibel, genau EINE richtig.", "alle plausibel und vom gleichen Typ, genau EINE richtig.")
        .replace(
            "- The explanation must justify the correct answer using the material.",
            "- Explain why the correct answer is right in one short, complete English sentence using your own words. Do not quote another language or explain the distractors.",
        )
        .replace(
            "- Die Erklärung muss begründen, warum die richtige Antwort stimmt, und sich auf das Material stützen.",
            "- Begründe die richtige Antwort in einem kurzen, vollständigen deutschen Satz mit eigenen Worten. Übernimm keine fremdsprachigen Zitate und erkläre keine falschen Optionen.",
        )
}

#[test]
fn captured_plans_schema_normalization_and_grounded_prompt_delta_match() {
    let original = fixture();
    assert_eq!(original["modelExecution"], false);
    assert_eq!(original["databaseExecution"], false);
    assert_eq!(original["plans"].as_array().unwrap().len(), 15);
    for row in original["plans"].as_array().unwrap() {
        let docs: Vec<quiz::Document> = serde_json::from_value(row["input"].clone()).unwrap();
        let plan = quiz::plan_quiz(&docs).unwrap();
        assert_eq!(
            serde_json::to_value(plan).unwrap(),
            row["result"],
            "{}",
            row["id"]
        );
    }
    assert_eq!(original["prompts"].as_array().unwrap().len(), 4);
    for row in original["prompts"].as_array().unwrap() {
        let input = serde_json::from_value(row["input"].clone()).unwrap();
        assert_eq!(
            quiz::build_prompt(&input).unwrap(),
            grounded_prompt_from_reference(row["prompt"].as_str().unwrap())
        );
    }
    assert_eq!(quiz::question_list_schema(), original["questionSchema"]);
    assert_eq!(quiz::MAX_OUTPUT_TOKENS, 2624);
    assert_eq!(original["normalization"].as_array().unwrap().len(), 12);
    for row in original["normalization"].as_array().unwrap() {
        assert_eq!(
            quiz::normalize_for_compare(row["input"].as_str().unwrap()),
            row["result"]
        );
    }
}

#[test]
fn captured_parser_retains_valid_outputs_and_rejects_fabricated_citations() {
    let original = fixture();
    assert_eq!(original["parsing"].as_array().unwrap().len(), 25);
    for row in original["parsing"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        let allowed: Vec<i64> = serde_json::from_value(row["allowed"].clone()).unwrap();
        let result = quiz::parse_and_validate(row["raw"].as_str().unwrap(), &allowed).unwrap();
        if matches!(id, "missing-ids-fallback" | "wrong-ids-fallback") {
            // These are actual captured ORIGINAL observations, not native goals.
            assert_eq!(row["referenceDefect"], true);
            assert_eq!(row["result"][0]["sourceChunkIds"], json!([2]));
            assert!(result.questions.is_empty(), "{id}");
            assert_eq!(
                result.rejected[0].reason,
                RejectionReason::NoAllowedCitation
            );
        } else {
            assert_eq!(
                serde_json::to_value(result.questions).unwrap(),
                row["result"],
                "{id}"
            );
        }
    }
    let truncated = row(&original["parsing"], "truncated-tail");
    let result = quiz::parse_and_validate(truncated["raw"].as_str().unwrap(), &[1, 2]).unwrap();
    assert!(result.truncated_tail);
    assert_eq!(result.questions.len(), 1);
    let malformed = row(&original["parsing"], "malformed-balanced-stops");
    let result = quiz::parse_and_validate(malformed["raw"].as_str().unwrap(), &[1, 2]).unwrap();
    assert_eq!(result.questions.len(), 1);
    assert_eq!(result.rejected[0].reason, RejectionReason::MalformedJson);
}

#[test]
fn captured_unit_call_preparation_dedup_and_ceiling_match_without_a_provider() {
    let original = fixture();
    assert_eq!(original["unitGeneration"].as_array().unwrap().len(), 7);
    for row in original["unitGeneration"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        let input = &row["input"];
        let unit: quiz::Unit = serde_json::from_value(input["unit"].clone()).unwrap();
        let language = serde_json::from_value(input["language"].clone()).unwrap();
        let stems: Vec<String> = serde_json::from_value(input["acceptedStems"].clone()).unwrap();
        let prepared = quiz::prepare_unit(language, &unit).unwrap();
        let calls = row["calls"].as_array().unwrap();
        if let Some(prepared) = prepared {
            assert_eq!(calls.len(), 1, "{id}");
            assert_eq!(
                prepared.prompt,
                grounded_prompt_from_reference(calls[0]["prompt"].as_str().unwrap()),
                "{id}"
            );
            assert_eq!(
                prepared.max_tokens,
                calls[0]["options"]["maxTokens"].as_u64().unwrap() as usize
            );
            assert_eq!(
                prepared.no_think,
                calls[0]["options"]["noThink"].as_bool().unwrap()
            );
            assert_eq!(prepared.json_schema, calls[0]["options"]["jsonSchema"]);
        } else {
            assert_eq!(id, "empty-no-call");
            assert!(calls.is_empty());
        }
        let result =
            quiz::parse_unit_questions(row["raw"].as_str().unwrap(), &unit, &stems).unwrap();
        assert_eq!(
            serde_json::to_value(result.questions).unwrap(),
            row["result"],
            "{id}"
        );
    }
}

#[test]
fn rejects_mutated_source_identifiers_in_stems_without_restricting_distractors() {
    let source = row(&fixture()["unitGeneration"], "valid")["input"]["unit"].clone();
    let mut unit: quiz::Unit = serde_json::from_value(source).unwrap();
    unit.chunks[0].text = "Das BETA-62-Projekt beginnt am Mittwoch.".into();
    let candidate = |stem| {
        json!({
            "stem": stem,
            "options": ["BETA-62", "BETA-2", "BETA-4", "BETA-99"],
            "correct_index": 0,
            "explanation": "Die Quelle benennt BETA-62.",
            "source_chunk_ids": [unit.chunks[0].id],
        })
    };
    let raw = json!([
        candidate("Welche Kennung hat das BETA-2-Projekt?"),
        candidate("Welche Kennung hat das BETA-62-Projekt?"),
    ]);
    let result = quiz::parse_unit_questions(&raw.to_string(), &unit, &[]).unwrap();
    assert_eq!(result.questions.len(), 1);
    assert_eq!(result.questions[0].question.options[1], "BETA-2");
    assert_eq!(result.rejected.len(), 1);
    assert_eq!(result.rejected[0].object_index, 0);
    assert_eq!(
        result.rejected[0].reason,
        RejectionReason::UnsupportedStemIdentifier
    );
}

#[test]
fn completed_attempt_scoring_matches_valid_capture_and_closes_original_defects() {
    let original = fixture();
    assert_eq!(original["scoring"].as_array().unwrap().len(), 8);
    for row in original["scoring"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        let questions: Vec<quiz::ScorableQuestion> =
            serde_json::from_value(row["questions"].clone()).unwrap();
        let decoded: std::result::Result<Vec<quiz::SubmittedAnswer>, _> =
            serde_json::from_value(row["answers"].clone());
        if id == "index-fraction" {
            // Typed API rejects the fractional transport field before scoring.
            assert!(row["error"].is_string());
            assert!(decoded.is_err());
            continue;
        }
        let actual = quiz::score_answers(&questions, &decoded.unwrap());
        match id {
            "partial" | "empty" => {
                assert_eq!(row["referenceDefect"], true);
                assert!(row["result"].is_object());
                assert_eq!(actual, Err(QuizError::IncompleteAttempt));
            }
            "duplicate-inflates" => {
                assert_eq!(row["referenceDefect"], true);
                assert_eq!(row["result"]["score"], 3);
                assert_eq!(actual, Err(QuizError::DuplicateAnswer(11)));
            }
            "foreign-question" => assert_eq!(actual, Err(QuizError::UnknownQuestion(999))),
            "index-range" => assert_eq!(actual, Err(QuizError::Invalid("selected option index"))),
            _ => assert_eq!(
                serde_json::to_value(actual.unwrap()).unwrap(),
                row["result"],
                "{id}"
            ),
        }
    }
}

#[test]
fn scoring_preserves_submission_order_and_refuses_corrupt_deck_shape() {
    let questions: Vec<quiz::ScorableQuestion> = serde_json::from_value(json!([
        {"id": 11, "correctIndex": 0}, {"id": 12, "correctIndex": 2}
    ]))
    .unwrap();
    let answers = serde_json::from_value::<Vec<quiz::SubmittedAnswer>>(json!([
        {"questionId": 12, "selectedIndex": 2}, {"questionId": 11, "selectedIndex": 1}
    ]))
    .unwrap();
    let score = quiz::score_answers(&questions, &answers).unwrap();
    assert_eq!(score.score, 1);
    assert_eq!(score.scored[0].question_id, 12);
    assert_eq!(score.scored[1].question_id, 11);
    assert_eq!(
        quiz::score_answers(&[], &[]),
        Err(QuizError::Invalid("empty completed deck"))
    );
    let duplicate = [questions[0].clone(), questions[0].clone()];
    assert_eq!(
        quiz::score_answers(&duplicate, &answers),
        Err(QuizError::Invalid("duplicate deck question"))
    );
}

#[test]
fn original_whitespace_numeric_json_and_unicode_boundaries_are_explicit() {
    assert_eq!(quiz::normalize_for_compare("ΟΣ"), "ος");
    assert_eq!(
        quiz::normalize_for_compare("\u{feff}Ａlpha—47\u{85}"),
        "alpha 47"
    );
    let raw = r#"[{"stem":"  Question?\ufeff","options":["One","Two","Three","Four"],"correct_index":0.0,"explanation":"\u0085","source_chunk_ids":[1e0,1.0,99]}]"#;
    let report = quiz::parse_and_validate(raw, &[1]).unwrap();
    assert_eq!(report.questions[0].stem, "Question?");
    assert_eq!(report.questions[0].explanation, "\u{85}");
    assert_eq!(report.questions[0].source_chunk_ids, [1, 1]);
    // Schema minLength/maxLength remain provider-grammar constraints. This core
    // preserves the original structural validator within a bounded response.
    let short = r#"{"stem":"x","options":["a","b","c","d"],"correct_index":0,"explanation":"y","source_chunk_ids":[1]}"#;
    assert_eq!(
        quiz::parse_and_validate(short, &[1])
            .unwrap()
            .questions
            .len(),
        1
    );
    assert_eq!(
        quiz::parse_and_validate(short, &[0]),
        Err(QuizError::Invalid("allowed chunk id"))
    );
}

#[test]
fn bounds_fail_explicitly_without_slicing_original_material() {
    let original = fixture();
    let docs: Vec<quiz::Document> = serde_json::from_value(
        row(&original["plans"], "oversized-single-original-limit-gap")["input"].clone(),
    )
    .unwrap();
    let plan = quiz::plan_quiz(&docs).unwrap();
    assert_eq!(plan.units[0].tokens, 4000);
    assert_eq!(plan.units[0].chunks[0].text, docs[0].chunks[0].text);
    let mut too_many = docs[0].clone();
    too_many.chunks.clear();
    assert_eq!(
        quiz::plan_quiz(&vec![too_many; quiz::MAX_DOCUMENTS + 1]),
        Err(QuizError::Limit("document count"))
    );
    let mut invalid_count = docs[0].clone();
    invalid_count.chunks[0].token_count = Some(9_007_199_254_740_992);
    assert_eq!(
        quiz::plan_quiz(&[invalid_count]),
        Err(QuizError::Invalid("chunk numeric fields"))
    );
    assert_eq!(
        quiz::parse_and_validate(&"x".repeat(quiz::MAX_RESPONSE_BYTES + 1), &[1]),
        Err(QuizError::Limit("response bytes"))
    );
    assert_eq!(
        quiz::parse_and_validate(&"{}".repeat(quiz::MAX_RESPONSE_OBJECTS + 1), &[1]),
        Err(QuizError::Limit("response object count"))
    );
    let mut repeated_label = docs[0].clone();
    repeated_label.doc_title = "x".repeat(1024 * 1024);
    repeated_label.chunks = (0..65)
        .map(|i| {
            let mut chunk = repeated_label.chunks[0].clone();
            chunk.id = i + 1;
            chunk.ordinal = i;
            chunk
        })
        .collect();
    assert_eq!(
        quiz::plan_quiz(&[repeated_label]),
        Err(QuizError::Limit("material bytes"))
    );
}

#[test]
fn original_session_system_prompts_match_a38ea025_bytes_and_differ_from_qa_prompts() {
    // Extracted from a38ea025 src/main/services/llm/prompt.ts (CRLF SHA256
    // 5dc684cd…, the capture's hash) via buildSystemPrompt(lang, 'standard').
    for (language, sha, opening, depth) in [
        (
            quiz::Language::En,
            "7fe9d01823279f4606c1731b1a8fe1a94c1f5d94e627575f7dec7aac066ffacf",
            "You are LokLM, a local assistant grounded in the user's document library.\n\nAlways respond in English.",
            "Give a complete answer",
        ),
        (
            quiz::Language::De,
            "0b40dec315a6a077f9b752e980659e1ee7db6a292669ddd7e94b5fba7779513f",
            "Du bist LokLM, ein lokaler Assistent, der in der Dokumentbibliothek des Nutzers verankert ist.\n\nAntworte immer auf Deutsch.",
            "Gib eine vollständige Antwort",
        ),
    ] {
        let prompt = quiz::system_prompt(language);
        assert_eq!(hex::encode(Sha256::digest(prompt.as_bytes())), sha);
        assert!(prompt.starts_with(opening));
        assert!(
            prompt.contains(depth),
            "standard depth, not concise/thorough"
        );
        assert!(prompt.ends_with("\n\n/no_think"));
        assert!(!prompt.contains('\r'));
        // The native QA prompts mirror a later prompt.ts; they are not the
        // bytes the original Quiz session used and must not be substituted.
        assert_ne!(
            prompt,
            qa::system_prompt(language, qa::Depth::Standard, false)
        );
    }
    assert_ne!(
        quiz::system_prompt(quiz::Language::En),
        quiz::system_prompt(quiz::Language::De)
    );
}
