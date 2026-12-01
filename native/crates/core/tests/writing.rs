use loklm_core::{
    qa::Language,
    writing::{self, Mode},
};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/writing-original.json")).unwrap()
}

#[test]
fn twelve_original_prompts_match_byte_for_byte() {
    let original = fixture();
    let rows = original["prompts"].as_array().unwrap();
    assert_eq!(rows.len(), 12);
    for row in rows {
        let language = serde_json::from_value(row["language"].clone()).unwrap();
        let mode = serde_json::from_value(row["mode"].clone()).unwrap();
        assert_eq!(
            writing::build_prompt(language, mode, row["text"].as_str().unwrap()),
            row["prompt"],
            "{language:?}/{mode:?}"
        );
    }
}

#[test]
fn original_service_budgets_and_cleanup_match_actual_capture() {
    let original = fixture();
    let rows = original["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 67);
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let text = row["text"].as_str().unwrap();
        let mode: Mode = serde_json::from_value(row["mode"].clone()).unwrap();
        if row["error"]["code"] == "empty" {
            assert_eq!(writing::source(text).unwrap_err().code(), "empty", "{id}");
            assert_eq!(row["callCount"], 0);
            continue;
        }
        if row["error"]["code"] == "model_not_ready" {
            // Readiness belongs to the provider/session caller, not this pure port.
            assert!(writing::source(text).is_ok());
            assert_eq!(row["callCount"], 0);
            continue;
        }
        let language: Language = row["result"]["detected"]
            .as_str()
            .map(|_| serde_json::from_value(row["result"]["detected"].clone()).unwrap())
            .unwrap_or(Language::En);
        let plan = writing::prepare(
            text,
            mode,
            language,
            row["context"].as_u64().unwrap() as usize,
        );
        if row["error"]["code"] == "too_long" {
            assert_eq!(plan.unwrap_err().code(), "too_long", "{id}");
            assert_eq!(row["callCount"], 0);
            continue;
        }
        let plan = plan.unwrap();
        assert_eq!(serde_json::to_value(plan).unwrap(), row["call"], "{id}");
        assert_eq!(row["callCount"], 1, "{id}");
        let output = writing::finish(row["raw"].as_str().unwrap(), language, mode);
        if row["error"]["code"] == "failed" {
            assert_eq!(output.unwrap_err().code(), "failed", "{id}");
        } else {
            assert_eq!(
                serde_json::to_value(output.unwrap()).unwrap(),
                row["result"],
                "{id}"
            );
        }
    }
}

#[test]
fn detector_boundary_preserves_utf16_and_does_not_guess_language() {
    let input = format!("\u{feff}{}a🙂last\u{feff}", "🙂".repeat(999));
    let units = writing::detection_input(&input).unwrap();
    assert_eq!(units.len(), 2000);
    assert_eq!(units[1999], 0xd83d);
    assert!(String::from_utf16(&units).is_err());
    assert_eq!(writing::source("\u{feff}hello\u{feff}").unwrap(), "hello");
    assert_eq!(writing::source("\u{85}").unwrap(), "\u{85}");
    assert!(serde_json::from_value::<Mode>(json!("translate")).is_err());
    assert_eq!(
        writing::clean_output("<think>provider residue</think> kept"),
        "<think>provider residue</think> kept"
    );
}
