//! Diagnostic against captured original output; exit success is not parity.
use loklm_core::chunking::{chunk_markdown, chunk_pages, parse_markdown};
use serde_json::{Value, json};

fn main() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../tests/fixtures/original-document-chunks.json"
    ))
    .expect("synthetic original fixture");
    let mut cases = Vec::new();
    for case in fixture["cases"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let markdown = case["kind"] == "markdown";
        let actual = if markdown {
            chunk_markdown(text)
        } else {
            chunk_pages(&[(1, text.to_owned())])
        };
        let expected = case["chunks"].as_array().unwrap();
        let mut differences = Vec::new();
        if markdown {
            let sections: Vec<_> = parse_markdown(text)
                .into_iter()
                .map(|s| json!({"headingPath": s.heading_path, "text": s.text}))
                .collect();
            if json!(sections) != case["sections"] {
                differences.push("markdown_sections");
            }
        }
        if actual.len() != expected.len() {
            differences.push("chunk_count");
        }
        if actual
            .iter()
            .zip(expected)
            .any(|(a, b)| json!(a.pre_storage_utf16) != b["text_utf16"])
        {
            differences.push("pre_storage_utf16");
        }
        if actual.iter().zip(expected).any(|(a, b)| {
            json!(a.ordinal) != b["ordinal"]
                || json!(a.page_from) != b["pageFrom"]
                || json!(a.page_to) != b["pageTo"]
                || json!(a.heading_path) != b["headingPath"]
        }) {
            differences.push("chunk_provenance");
        }
        let stored = case["stored"].as_array().unwrap();
        if actual.iter().zip(stored).any(|(a, b)| {
            json!(a.text) != b["text"]
                || json!((a.pre_storage_utf16.len() as f64 / 3.5).ceil() as u64) != b["token_count"]
        }) {
            differences.push("sqlite_text_or_token_count");
        }
        cases.push(json!({"name":case["name"],"passed":differences.is_empty(),
            "differences":differences,"rust_chunks":actual.len(),"original_chunks":expected.len()}));
    }
    let failed = cases.iter().filter(|c| c["passed"] == false).count();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "kind":"original_document_chunking_diagnostic", "model_loaded":false,
            "total":cases.len(), "failed":failed, "all_passed":failed==0,
            "source_hashes":fixture["source_hashes"], "cases":cases,
            "limit":"Lossless UTF16, stored text, token count, sections and citations compared; model tokenization is untested. Exit zero means capture completed, not parity."
        }))
        .unwrap()
    );
}
