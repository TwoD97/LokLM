//! Run both without and with serde_json/preserve_order in separate CPU slots.
use loklm_core::{
    models::{self, Embedder},
    ordered_json,
};

#[test]
fn ordered_schema_and_duplicate_key_rejection_survive_feature_unification() {
    let raw = r#"{"z":{"properties":{"summary":{},"sources":{}}},"a":0}"#;
    let parsed = ordered_json::parse(raw).unwrap();
    assert_eq!(serde_json::to_string(&parsed).unwrap(), raw);
    assert!(parsed.ordered_keys(&["z", "a"]));
    for duplicate in [
        r#"{"sources":[],"\u0073ources":[]}"#,
        r#"{"result":{"a":1,"a":2}}"#,
    ] {
        assert!(ordered_json::parse(duplicate).is_err());
    }
}

#[test]
fn existing_vector_fingerprint_bytes_are_feature_independent() {
    let sha = "06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439";
    // Fixed compatibility snapshots of the existing core preprocessing profile,
    // independently calculated with Python SHA256; not derived by this test.
    assert_eq!(
        models::fingerprint(sha, 1024, Embedder::Qwen3Embedding, false).unwrap(),
        "b3028804c64b15127093ac273b993919c812c9efc3ab5c51f2022165deab2c9b"
    );
    assert_eq!(
        models::fingerprint(sha, 1024, Embedder::Qwen3Embedding, true).unwrap(),
        "245765e5cbd463193f794e2012da97b7e59f4bb0ea1861a2642dc18b2608250b"
    );
}
