use super::*;
use loklm_core::session::Sessions;

fn ticket() -> Ticket {
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    sessions.ticket().unwrap()
}
#[test]
fn original_chunker_and_actual_sqlite_outputs_match_without_losing_intermediate_units() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../tests/fixtures/original-code-storage.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 110);
    let ticket = ticket();
    let mut replaced = 0;
    let mut removed = 0;
    let mut corrected_ranges = 0;
    for case in cases {
        let bytes: Vec<u8> = serde_json::from_value(case["bytes"].clone()).unwrap();
        let options = CodeParseOptions {
            rel_path: case["options"]["relPath"].as_str().map(str::to_owned),
            max_chars: case["options"]["maxChars"].as_u64().map(|n| n as u32),
        };
        let parsed = parse_code(&bytes, &options, &ticket).unwrap();
        assert_eq!(parsed.source_text, case["source"].as_str().unwrap());
        assert_eq!(
            parsed.chunks.len(),
            case["original"].as_array().unwrap().len(),
            "{}",
            case["name"]
        );
        for (i, chunk) in parsed.chunks.iter().enumerate() {
            let original = &case["original"][i];
            let stored = &case["stored"][i];
            let expected_changes: StorageChanges =
                serde_json::from_value(original["storage_changes"].clone()).unwrap();
            assert_eq!(chunk.storage_changes, expected_changes);
            let expected_units: Vec<u16> =
                serde_json::from_value(original["text_utf16"].clone()).unwrap();
            assert_eq!(
                chunk.pre_storage_utf16, expected_units,
                "{} chunk {i}",
                case["name"]
            );
            assert_eq!(
                chunk.text,
                stored["text"].as_str().unwrap(),
                "{} chunk {i}",
                case["name"]
            );
            assert_eq!(chunk.ordinal as u64, original["ordinal"].as_u64().unwrap());
            assert_eq!(
                chunk.context_prefix.as_deref(),
                original["contextPrefix"].as_str()
            );
            assert_eq!(
                chunk.context_prefix.as_deref(),
                stored["context_prefix"].as_str()
            );
            let heading: Option<Vec<String>> =
                serde_json::from_value(original["headingPath"].clone()).unwrap();
            assert_eq!(chunk.heading_path, heading);
            let path_count = usize::from(options.rel_path.as_ref().is_some_and(|p| !p.is_empty()));
            assert_eq!(
                chunk.scope.as_ref(),
                heading.as_ref().and_then(|h| h.get(path_count))
            );
            assert_eq!(
                chunk.legacy_page_from as u64,
                original["pageFrom"].as_u64().unwrap()
            );
            assert_eq!(
                chunk.legacy_page_to as u64,
                stored["page_to"].as_u64().unwrap()
            );
            assert_eq!(
                chunk.physical_line_from.map(u64::from),
                original["physical_line_from"].as_u64()
            );
            assert_eq!(
                chunk.physical_line_to.map(u64::from),
                original["physical_line_to"].as_u64()
            );
            assert!(original["language"].is_null());
            let mut embedding = chunk
                .context_prefix
                .as_ref()
                .map(|p| format!("{p}\n").encode_utf16().collect::<Vec<_>>())
                .unwrap_or_default();
            embedding.extend_from_slice(&chunk.pre_storage_utf16);
            let expected_embedding: Vec<u16> =
                serde_json::from_value(original["embedding_utf16"].clone()).unwrap();
            assert_eq!(embedding, expected_embedding);
            replaced += chunk.storage_changes.unpaired_surrogates_replaced;
            removed += chunk.storage_changes.nul_removed;
            corrected_ranges +=
                usize::from(chunk.physical_line_from != Some(chunk.legacy_page_from));
        }
    }
    assert!(replaced > 0 && removed > 0 && corrected_ranges > 0);
}
#[test]
fn exact_budget_options_and_null_path_distinctions() {
    let ticket = ticket();
    for max_chars in [None, Some(0), Some(1), Some(8000)] {
        let parsed = parse_code(
            b"const x=1\n",
            &CodeParseOptions {
                max_chars,
                rel_path: Some(String::new()),
            },
            &ticket,
        )
        .unwrap();
        assert!(
            parsed
                .chunks
                .iter()
                .all(|c| c.context_prefix.is_none() && c.heading_path.is_none())
        );
    }
    assert!(
        parse_code(
            b"x",
            &CodeParseOptions {
                max_chars: Some(8001),
                rel_path: None
            },
            &ticket
        )
        .is_err()
    );
    for path in ["x".repeat(4097), "invalid\0metadata".into()] {
        assert!(
            parse_code(
                b"x",
                &CodeParseOptions {
                    rel_path: Some(path),
                    max_chars: None
                },
                &ticket
            )
            .is_err()
        );
    }
}
#[test]
fn quotas_fail_whole_operation_including_serialized_expansion_and_chunk_count() {
    let ticket = ticket();
    let opts = CodeParseOptions::default();
    assert!(parse_code(&vec![b'x'; INPUT_LIMIT + 1], &opts, &ticket).is_err());
    assert!(parse_code(&vec![0xff; OUTPUT_LIMIT / 3 + 1], &opts, &ticket).is_err());
    assert!(parse_code(&vec![0; OUTPUT_LIMIT / 6 + 1], &opts, &ticket).is_err());
    let many = "x\n".repeat(MAX_CODE_CHUNKS + 1);
    assert!(
        parse_code(
            many.as_bytes(),
            &CodeParseOptions {
                max_chars: Some(1),
                rel_path: None
            },
            &ticket
        )
        .is_err()
    );
    // Scope/path duplication and numeric-array serialization count too,
    // not just source byte length or chunk text lengths.
    let source = "x\n".repeat(3000);
    assert!(
        parse_code(
            source.as_bytes(),
            &CodeParseOptions {
                max_chars: Some(1),
                rel_path: Some("p".repeat(4096))
            },
            &ticket
        )
        .is_err()
    );
}
#[test]
fn revoked_requests_and_output_publication_are_fail_closed() {
    let ticket = ticket();
    ticket.cancel();
    assert!(matches!(
        parse_code(b"source", &CodeParseOptions::default(), &ticket),
        Err(Error::Revoked)
    ));
    let mut counter = OutputCounter {
        bytes: 0,
        ticket: &ticket,
    };
    assert!(counter.write(b"must not publish").is_err());
    assert_eq!(counter.bytes, 0);
}
