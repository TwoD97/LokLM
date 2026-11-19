//! Compatibility with parser.ts parsePlainText for `.html`. There is no HTML
//! engine: tags, scripts, links, entities and malformed markup are inert text.
use crate::{INPUT_LIMIT, OUTPUT_LIMIT};
use loklm_core::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct ParsedHtml {
    pub text: String,
}

pub(crate) fn extract(bytes: &[u8]) -> Result<ParsedHtml> {
    if bytes.len() > INPUT_LIMIT {
        return Err(Error::Invalid("HTML source exceeds 16 MiB".into()));
    }
    // Node readFile(path, 'utf-8') substitutes malformed sequences. Preserve
    // that behavior, not HTML charset sniffing, normalization or sanitization.
    // With bounded input, even worst-case replacement allocation is <=48 MiB.
    let decoded = String::from_utf8_lossy(bytes);
    let text = decoded.strip_prefix('\u{feff}').unwrap_or(&decoded);
    if text.len() > OUTPUT_LIMIT {
        return Err(Error::Invalid("Decoded HTML source exceeds 16 MiB".into()));
    }
    Ok(ParsedHtml {
        text: text.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_is_inert_and_preserved_without_heading_or_entity_reinterpretation() {
        let source = "<!doctype html>\r\n<title>Other title</title><h1>Grüße 👋</h1>\n\
            <script>fetch('https://invalid.example/private')</script>\
            <img src='file:///not-a-real-file' onerror='alert(1)'>\
            <a href='javascript:alert(1)'>A &amp; B</a>\n# literal source\n\0<broken";
        assert_eq!(extract(source.as_bytes()).unwrap().text, source);
        assert_eq!(extract(b"").unwrap().text, "");
        assert_eq!(extract(b"<h1><unclosed").unwrap().text, "<h1><unclosed");
    }
    #[test]
    fn strips_exactly_one_bom_and_rejects_whole_output_on_expansion() {
        assert_eq!(
            extract("\u{feff}\u{feff}body".as_bytes()).unwrap().text,
            "\u{feff}body"
        );
        assert_eq!(
            extract(" \u{feff}body".as_bytes()).unwrap().text,
            " \u{feff}body"
        );
        assert!(extract(&vec![b'x'; INPUT_LIMIT + 1]).is_err());
        assert!(extract(&vec![0xff; OUTPUT_LIMIT / 3 + 1]).is_err());
        assert_eq!(
            extract(&vec![b'x'; INPUT_LIMIT]).unwrap().text.len(),
            OUTPUT_LIMIT
        );
    }
    #[test]
    fn agrees_with_original_parser_reference_cases() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/original-html-source.json"))
                .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert!(cases.len() >= 300);
        assert_eq!(fixture["support"]["lower_html"], true);
        assert_eq!(fixture["support"]["upper_html"], true);
        assert_eq!(fixture["support"]["htm"], false);
        for case in cases {
            let bytes: Vec<u8> = serde_json::from_value(case["bytes"].clone()).unwrap();
            let parsed = extract(&bytes).unwrap();
            let original = &case["expected"];
            assert_eq!(original["kind"], "text");
            assert_eq!(original["pages"].as_array().unwrap().len(), 1);
            assert_eq!(original["pages"][0]["num"], 1);
            assert!(original.get("sections").is_none());
            assert!(original.get("title").is_none());
            assert_eq!(
                parsed.text,
                original["fullText"].as_str().unwrap(),
                "{}",
                case["name"]
            );
            assert_eq!(parsed.text, original["pages"][0]["text"].as_str().unwrap());
        }
    }
}
