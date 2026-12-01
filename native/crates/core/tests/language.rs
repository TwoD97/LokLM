use loklm_core::{language, qa::Language};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/language-original.json")).unwrap()
}
#[test]
fn pinned_detector_artifacts_match_original_capture_provenance() {
    let fixture = fixture();
    for (name, bytes) in [
        (
            "ngrams.bin",
            include_bytes!("../vendor/eld-original/ngrams.bin").as_slice(),
        ),
        (
            "metadata.json",
            include_bytes!("../vendor/eld-original/metadata.json").as_slice(),
        ),
        (
            "unicode-flags.bin",
            include_bytes!("../vendor/eld-original/unicode-flags.bin").as_slice(),
        ),
        (
            "LICENSE",
            include_bytes!("../vendor/eld-original/LICENSE").as_slice(),
        ),
    ] {
        let expected = &fixture["provenance"]["generated"][name];
        assert_eq!(
            hex::encode(Sha256::digest(bytes)),
            expected["sha256"],
            "{name}"
        );
        assert_eq!(
            bytes.len() as u64,
            expected["bytes"].as_u64().unwrap(),
            "{name}"
        );
    }
}
#[test]
fn original_normalization_scores_reliability_and_caller_results_match() {
    let original = fixture();
    let rows = original["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 610);
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let units: Vec<u16> = serde_json::from_value(row["inputUnits"].clone()).unwrap();
        let expected_units: Vec<u16> =
            serde_json::from_value(row["normalizedUnits"].clone()).unwrap();
        assert_eq!(
            language::normalize_utf16(&units),
            expected_units,
            "normalized {id}"
        );
        let actual = language::detect_utf16(&units);
        assert_eq!(actual.language, row["direct"]["language"], "language {id}");
        assert_eq!(actual.reliable, row["direct"]["reliable"], "reliable {id}");
        let scores = row["direct"]["scores"].as_object().unwrap();
        assert_eq!(actual.scores.len(), scores.len(), "score count {id}");
        for (code, score) in actual.scores {
            let expected = scores.get(code).and_then(Value::as_f64).unwrap();
            assert!(
                (score - expected).abs() < 1e-14,
                "{id} {code}: {score} != {expected}"
            );
        }
        for (name, fallback) in [("responseEn", Language::En), ("responseDe", Language::De)] {
            assert_eq!(
                serde_json::to_value(language::response_language_utf16(&units, fallback)).unwrap(),
                row[name],
                "{name} {id}"
            );
        }
        assert_eq!(
            serde_json::to_value(language::chunk_language_utf16(&units)).unwrap(),
            row["chunk"],
            "chunk {id}"
        );
        assert_eq!(
            serde_json::to_value(language::iso_language_utf16(&units)).unwrap(),
            row["iso"],
            "iso {id}"
        );
    }
}
