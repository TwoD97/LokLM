use loklm_core::translation::{self, TranslationError};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/translation-original.json")).unwrap()
}
fn units(value: &Value) -> Vec<u16> {
    serde_json::from_value(value.clone()).unwrap()
}
#[test]
fn original_utf16_byte_budget_boundaries_and_sentence_counts() {
    let original = fixture();
    let locale = original["sentenceLocale"].as_str().unwrap();
    assert_eq!(locale, "de-AT");
    let cases = original["chunks"].as_array().unwrap();
    assert_eq!(cases.len(), 120);
    for (index, case) in cases.iter().enumerate() {
        let input = units(&case["inputUtf16"]);
        let plan = translation::segment_utf16_with_locale(
            &input,
            case["budget"].as_u64().unwrap() as usize,
            locale,
        )
        .unwrap();
        let expected: Vec<Vec<u16>> = serde_json::from_value(case["chunksUtf16"].clone()).unwrap();
        assert_eq!(plan.chunks, expected, "chunk case {index}");
        assert_eq!(
            plan.sentences,
            case["sentences"].as_u64().unwrap() as usize,
            "sentence case {index}"
        );
        assert_eq!(
            plan.reassemble(&plan.chunks).unwrap(),
            input,
            "identity case {index}"
        );
        let replacements: Vec<_> = (0..plan.chunks.len())
            .map(|i| format!("TRANSLATED_{i}").encode_utf16().collect())
            .collect();
        assert_eq!(
            plan.reassemble(&replacements).unwrap(),
            units(&case["translatedUtf16"]),
            "reassembly case {index}"
        );
        let mut incomplete = replacements;
        incomplete.push(vec![]);
        assert_eq!(
            plan.reassemble(&incomplete),
            Err(TranslationError::Incomplete)
        );
    }
    assert!(translation::segment_utf16(&[], 3).is_err());
    assert_eq!(
        translation::segment_utf16(&vec![65; 200001], 1024).unwrap_err(),
        TranslationError::InputLimit
    );
}

#[test]
fn original_service_languages_prompts_budgets_and_successful_reassembly() {
    let original = fixture();
    assert_eq!(original["systemPrompt"], translation::SYSTEM_PROMPT);
    let languages: Vec<_> = translation::LANGUAGES
        .iter()
        .map(|(code, name)| serde_json::json!({"code":code,"name":name}))
        .collect();
    assert_eq!(original["languages"], serde_json::json!(languages));
    let mut successes = 0;
    for case in original["cases"].as_array().unwrap() {
        if case["result"].is_null() {
            continue; // readiness, cancellation and provider errors belong to the runtime caller.
        }
        let source = String::from_utf16(&units(&case["inputUtf16"])).unwrap();
        let context = case["options"]["context"].as_u64().unwrap_or(8192) as usize;
        let plan =
            translation::prepare(&source, case["target"].as_str().unwrap(), context).unwrap();
        let calls = case["calls"].as_array().unwrap();
        assert_eq!(plan.requests.len(), calls.len(), "{}", case["id"]);
        for (request, call) in plan.requests.iter().zip(calls) {
            assert_eq!(
                request.prompt.encode_utf16().collect::<Vec<_>>(),
                units(&call["promptUtf16"]),
                "{}",
                case["id"]
            );
            assert_eq!(
                request.max_tokens,
                call["settings"]["maxTokens"].as_u64().unwrap() as usize
            );
            assert_eq!(call["settings"]["systemPrompt"], translation::SYSTEM_PROMPT);
            assert_eq!(call["settings"]["noThink"], true);
            assert_eq!(call["settings"]["requireComplete"], true);
        }
        let raw: Vec<_> = (0..calls.len())
            .map(|i| {
                case["options"]["output"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!(" \nTRANSLATED_{i}\t "))
            })
            .collect();
        assert_eq!(
            plan.finish(&raw)
                .unwrap()
                .encode_utf16()
                .collect::<Vec<_>>(),
            units(&case["result"]["textUtf16"]),
            "{}",
            case["id"]
        );
        assert_eq!(
            serde_json::to_value(plan.detected).unwrap(),
            case["result"]["detected"],
            "{}",
            case["id"]
        );
        assert_eq!(
            plan.sentences,
            case["result"]["sentences"].as_u64().unwrap() as usize,
            "{}",
            case["id"]
        );
        successes += 1;
    }
    assert!(successes > 60);
}

#[test]
fn original_admission_and_empty_output_failure_boundaries() {
    assert_eq!(
        translation::admit("", "invalid"),
        Err(TranslationError::UnsupportedLanguage)
    );
    assert_eq!(
        translation::admit(&"x".repeat(200001), "invalid"),
        Err(TranslationError::InputLimit)
    );
    assert_eq!(
        translation::admit("Text", "iw"),
        translation::admit("Text", "he")
    );
    assert!(matches!(
        translation::prepare("Text", "en", 1535),
        Err(TranslationError::SmallContext)
    ));
    let plan = translation::prepare("Text", "en", 0).unwrap();
    assert_eq!(
        plan.finish(&["\u{feff}\t ".into()]),
        Err(TranslationError::EmptyOutput)
    );
    assert_eq!(plan.finish(&[]), Err(TranslationError::Incomplete));
    let blank = translation::prepare("\u{feff} \r\n", "en", 1).unwrap();
    assert!(blank.requests.is_empty());
    assert_eq!(blank.finish(&[]).unwrap(), "\u{feff} \r\n");
    // NEL remains nonblank under the original ECMAScript whitespace contract.
    assert_eq!(
        translation::prepare("\u{85}", "en", 8192)
            .unwrap()
            .requests
            .len(),
        1
    );
}
