//! A bounded Markdown renderer. Raw HTML is text; images never fetch resources.
//! Citation capabilities originate exclusively in answer_parts' validated spans.
use crate::answer_parts;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};
use serde_json::Value;

pub struct Rendered {
    pub html: String,
    pub chunk_ids: Vec<i64>,
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn plain(text: &str) -> Rendered {
    Rendered {
        html: format!(
            "<div class=\"native-markdown-plain\">{}</div>",
            escape(text)
        ),
        chunk_ids: vec![],
    }
}

fn safe_url(url: &str) -> bool {
    !url.chars().any(|c| c.is_control() || c.is_whitespace())
        && ["https://", "http://", "mailto:"]
            .iter()
            .any(|p| url.to_ascii_lowercase().starts_with(p))
}

struct Citation {
    token: String,
    /// The stored marker, restored wherever a button is not allowed.
    label: String,
    /// Chip number in order of first appearance.
    index: usize,
    chunk_id: i64,
}

fn restore(text: &str, citations: &[Citation]) -> String {
    let mut out = text.to_owned();
    for citation in citations {
        out = out.replace(&citation.token, &citation.label);
    }
    out
}

fn fragment(text: &str, citations: &[Citation], active: bool, ids: &mut Vec<i64>) -> String {
    let mut out = escape(text);
    for citation in citations {
        let replacement = if active && out.contains(&citation.token) {
            if !ids.contains(&citation.chunk_id) {
                ids.push(citation.chunk_id);
            }
            format!(
                "<button type=\"button\" class=\"citation\" data-source-chunk=\"{}\" title=\"{}\">{}</button>",
                citation.chunk_id,
                escape(&citation.label),
                citation.index
            )
        } else {
            escape(&citation.label)
        };
        out = out.replace(&citation.token, &replacement);
    }
    out
}

pub fn render(answer: &str, citations: &[Value], hits: &[Value]) -> Rendered {
    render_inner(answer, citations, hits, true)
}

/// Keep the section path, but do not print the opening heading twice.
pub fn indexed_breadcrumb(path: &Value, text: &str) -> String {
    let mut parts: Vec<_> = path.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if let Some(first) = text.trim_start().lines().next() {
        let line = first.trim_end();
        let body = line.trim_start_matches('#');
        let level = line.len() - body.len();
        if (1..=6).contains(&level) && body.starts_with(char::is_whitespace)
            && parts.last().copied() == Some(body.trim())
        {
            parts.pop();
        }
    }
    parts.join(" / ")
}

/// Indexed documents are untrusted. They cannot create navigation or citations.
pub fn indexed(text: &str) -> String {
    render_inner(text, &[], &[], false).html
}

fn render_inner(answer: &str, citations: &[Value], hits: &[Value], links_allowed: bool) -> Rendered {
    // Large stored messages stay fully readable/copyable without a rich parse.
    if answer.len() > 262_144 || citations.len() > 256 {
        return plain(answer);
    }
    let Some(prefix) = (0..16)
        .map(|i| format!("LOKLMCITATIONSLOT{i}TOKEN"))
        .find(|p| !answer.contains(p))
    else {
        return plain(answer);
    };
    let mut source = String::with_capacity(answer.len());
    let mut trusted = Vec::new();
    for part in answer_parts::segments(answer, citations, hits) {
        if let Some(chunk_id) = part.chunk_id {
            let token = format!("{prefix}{}END", trusted.len());
            source.push_str(&token);
            let index = match trusted.iter().find(|c: &&Citation| c.chunk_id == chunk_id) {
                Some(seen) => seen.index,
                None => trusted.iter().map(|c| c.index).max().unwrap_or(0) + 1,
            };
            trusted.push(Citation {
                index,
                token,
                label: part.text,
                chunk_id,
            });
        } else {
            source.push_str(&part.text);
        }
    }
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Vec::new();
    let mut depth = 0usize;
    let mut code = false;
    let mut links = Vec::new();
    let mut images = 0usize;
    let mut ids = Vec::new();
    for (count, event) in Parser::new_ext(&source, options).enumerate() {
        if count > 50_000 {
            return plain(answer);
        }
        match &event {
            Event::Start(_) => {
                depth += 1;
                if depth > 128 {
                    return plain(answer);
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        let event = match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                code = true;
                Event::Start(Tag::CodeBlock(kind))
            }
            Event::End(TagEnd::CodeBlock) => {
                code = false;
                Event::End(TagEnd::CodeBlock)
            }
            Event::Start(Tag::Image { .. }) => {
                images += 1;
                Event::Html("<span class=\"native-image-label\">Image: ".into())
            }
            Event::End(TagEnd::Image) => {
                images -= 1;
                Event::Html("</span>".into())
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                let allowed = links_allowed && safe_url(&dest_url) && images == 0;
                links.push(allowed);
                Event::Html(if allowed {
                    format!(
                        "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">",
                        escape(&restore(&dest_url, &trusted))
                    )
                    .into()
                } else {
                    "<span>".into()
                })
            }
            Event::End(TagEnd::Link) => Event::Html(
                if links.pop().unwrap_or(false) {
                    "</a>"
                } else {
                    "</span>"
                }
                .into(),
            ),
            Event::Text(text) => Event::Html(
                fragment(
                    &text,
                    &trusted,
                    !code && links.is_empty() && images == 0,
                    &mut ids,
                )
                .into(),
            ),
            Event::Code(text) => Event::Code(restore(&text, &trusted).into()),
            Event::Html(text) | Event::InlineHtml(text) => {
                Event::Html(fragment(&text, &trusted, false, &mut ids).into())
            }
            other => other,
        };
        events.push(event);
    }
    let mut output = String::new();
    html::push_html(&mut output, events.into_iter());
    Rendered {
        html: output,
        chunk_ids: ids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture(text: &str, start: usize) -> (Vec<Value>, Vec<Value>) {
        let marker = "[doc:7, chunk:11]";
        let start = text[..start].encode_utf16().count();
        (
            vec![json!({"documentId":7,"chunkId":11,"start":start,"end":start+marker.len()})],
            vec![json!({"document_id":7,"chunk_id":11})],
        )
    }
    #[test]
    fn source_path_omits_only_the_repeated_opening_heading() {
        let path = serde_json::json!(["Project", "Meeting"]);
        assert_eq!(indexed_breadcrumb(&path, "## Meeting\nAgenda"), "Project");
        assert_eq!(indexed_breadcrumb(&path, "## Feedback"), "Project / Meeting");
        assert_eq!(indexed_breadcrumb(&path, "Notes"), "Project / Meeting");
        assert_eq!(indexed_breadcrumb(&serde_json::json!(["Meeting"]), "# Meeting"), "");
    }

    #[test]
    fn headings_tables_lists_and_code_are_structural() {
        let r = render(
            "# Heading\n\n**bold** and *soft* and ~~old~~\n\n- [x] task\n- next\n\n> Quote\n\n| A | B |\n| - | - |\n| 1 | 2 |\n\n```rust\nlet x = 1 < 2;\n```",
            &[],
            &[],
        );
        for expected in [
            "<h1>Heading</h1>",
            "<strong>bold</strong>",
            "<em>soft</em>",
            "<del>old</del>",
            "type=\"checkbox\"",
            "<blockquote>",
            "<table>",
            "<code class=\"language-rust\">",
            "1 &lt; 2",
        ] {
            assert!(r.html.contains(expected), "{expected}: {}", r.html);
        }
    }
    #[test]
    fn indexed_markdown_formats_text_without_remote_actions_or_citations() {
        let body = indexed("**bold** [link](https://example.org) ![image](https://example.org/a) [doc:1, chunk:3]\n\n<script>alert(1)</script>");
        assert!(body.contains("<strong>bold</strong>"));
        assert!(body.contains("[doc:1, chunk:3]"));
        for forbidden in ["<a ", "<img", "<script", "<button", "href=", "src="] {
            assert!(!body.contains(forbidden));
        }
    }

    #[test]
    fn raw_html_and_remote_images_are_inert() {
        let r = render(
            "<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n![remote](https://evil.invalid/pixel)\n\n[bad](javascript:alert%281%29) [data](data:text/html,bad) [file](file:///C:/test) [relative](/private)",
            &[],
            &[],
        );
        for forbidden in ["<script", "<img", "href=", "src=\"", "<iframe"] {
            assert!(!r.html.contains(forbidden), "{}", r.html);
        }
        assert!(r.html.contains("&lt;script&gt;"));
        assert!(r.html.contains("Image: remote"));
    }
    #[test]
    fn external_links_are_explicit_safe_and_escaped() {
        let r = render(
            "[site](https://example.org/?a=1&b=2) <https://example.org> [mail](mailto:test@example.invalid)",
            &[],
            &[],
        );
        assert!(r.html.contains("href=\"https://example.org/?a=1&amp;b=2\""));
        assert_eq!(r.html.matches("rel=\"noopener noreferrer\"").count(), 3);
        for url in [
            "javascript:x",
            " //example.org",
            "https://a\nb",
            "data:x",
            "file:///x",
        ] {
            assert!(!safe_url(url));
        }
    }
    #[test]
    fn citation_offsets_survive_unicode_formatting_and_duplicate_literals() {
        let text = "👋 &[doc:7, chunk:11] **supported [doc:7, chunk:11]**";
        let (c, h) = fixture(text, text.rfind("[doc:").unwrap());
        let r = render(text, &c, &h);
        assert_eq!(r.chunk_ids, vec![11]);
        assert_eq!(r.html.matches("data-source-chunk").count(), 1);
        assert!(r.html.contains("<strong>supported <button"));
        assert!(r.html.contains("&amp;[doc:7, chunk:11]"));
    }
    #[test]
    fn invalid_metadata_is_never_interactive() {
        let text = "[doc:7, chunk:11]";
        let (mut c, h) = fixture(text, 0);
        c[0]["start"] = json!(1);
        for r in [
            render(text, &c, &h),
            render(text, &[], &h),
            render(text, &fixture(text, 0).0, &[]),
        ] {
            assert!(r.chunk_ids.is_empty());
            assert!(!r.html.contains("<button"));
        }
    }
    #[test]
    fn citations_in_code_links_html_and_image_labels_stay_literal() {
        for text in [
            "`[doc:7, chunk:11]`",
            "```\n[doc:7, chunk:11]\n```",
            "[[doc:7, chunk:11]](https://example.org)",
            "![[doc:7, chunk:11]](https://example.org/a.png)",
            "<img title='[doc:7, chunk:11]'>",
        ] {
            let (c, h) = fixture(text, text.find("[doc:").unwrap());
            let r = render(text, &c, &h);
            assert!(r.chunk_ids.is_empty(), "{text}: {}", r.html);
            assert!(r.html.contains("[doc:7, chunk:11]"));
            assert!(!r.html.contains("LOKLMCITATION"));
        }
    }
    #[test]
    fn forged_buttons_and_placeholder_collisions_do_not_gain_capabilities() {
        let text = "LOKLMCITATIONSLOT0TOKEN0END <button data-source-chunk='11'>fake</button> [doc:7, chunk:11]";
        let (c, h) = fixture(text, text.rfind("[doc:").unwrap());
        let r = render(text, &c, &h);
        assert_eq!(r.html.matches("<button").count(), 1);
        assert!(r.html.contains("&lt;button"));
        assert!(r.html.contains("LOKLMCITATIONSLOT0TOKEN0END"));
    }
    #[test]
    fn large_or_deep_messages_fall_back_without_truncation() {
        let text = "<x>".repeat(90_000);
        let r = render(&text, &[], &[]);
        assert!(r.html.contains("native-markdown-plain"));
        assert_eq!(r.html.matches("&lt;x&gt;").count(), 90_000);
        let text = format!("{}nested", "> ".repeat(130));
        assert!(
            render(&text, &[], &[])
                .html
                .contains("native-markdown-plain")
        );
    }
}
