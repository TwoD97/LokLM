use loklm_core::chunking::{chunk_markdown, chunk_pages, parse_markdown};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
#[test]
fn actual_original_document_fixture_matches_lossless_and_sqlite_boundaries() {
    let bytes = include_bytes!("fixtures/original-document-chunks.json");
    assert_eq!(
        hex::encode(Sha256::digest(bytes)),
        "779b092695b9c7c8129d5e6603237a8f7f3e969b831c4ebe4ebba1be7f949b9d"
    );
    let fixture: Value = serde_json::from_slice(bytes).unwrap();
    let mut count = 0;
    let mut isolated = 0;
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let chunks = if case["kind"] == "markdown" {
            let sections: Vec<_> = parse_markdown(text)
                .into_iter()
                .map(|s| json!({"headingPath":s.heading_path,"text":s.text}))
                .collect();
            assert_eq!(json!(sections), case["sections"], "sections {name}");
            chunk_markdown(text)
        } else {
            chunk_pages(&[(1, text.to_owned())])
        };
        assert_eq!(
            chunks.len(),
            case["chunks"].as_array().unwrap().len(),
            "count {name}"
        );
        for (i, c) in chunks.iter().enumerate() {
            let expected = &case["chunks"][i];
            let stored = &case["stored"][i];
            assert_eq!(
                json!(c.pre_storage_utf16),
                expected["text_utf16"],
                "units {name}:{i}"
            );
            assert_eq!(json!(c.text), stored["text"], "stored {name}:{i}");
            assert_eq!(
                json!(hex::encode_upper(c.text.as_bytes())),
                stored["text_hex"],
                "bytes {name}:{i}"
            );
            assert_eq!(
                json!((c.pre_storage_utf16.len() as f64 / 3.5).ceil() as u64),
                stored["token_count"],
                "tokens {name}:{i}"
            );
            assert_eq!(json!(c.ordinal), expected["ordinal"]);
            assert_eq!(json!(c.page_from), expected["pageFrom"]);
            assert_eq!(json!(c.page_to), expected["pageTo"]);
            assert_eq!(
                json!(c.heading_path),
                expected["headingPath"],
                "heading {name}:{i}"
            );
            count += 1;
            isolated += c.storage_changes.unpaired_surrogates_replaced;
        }
    }
    assert_eq!(fixture["cases"].as_array().unwrap().len(), 47);
    assert_eq!(count, 73);
    assert_eq!(isolated, 22);
}

#[test]
fn production_limits_reject_without_truncating_and_honor_revocation() {
    use loklm_core::{
        chunking::{chunk_markdown_checked, chunk_pages_checked},
        session::Sessions,
    };
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let t = sessions.ticket().unwrap();
    assert!(chunk_markdown_checked(&format!("# {}\nBody", "x".repeat(4097)), &t).is_err());
    let valid = "# Heading\nBody";
    assert_eq!(
        chunk_markdown_checked(valid, &t).unwrap(),
        chunk_markdown(valid)
    );
    t.cancel();
    assert!(chunk_markdown_checked(valid, &t).is_err());
    assert!(chunk_pages_checked(&[(1, "text".into())], &t).is_err());
}
