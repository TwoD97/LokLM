//! Original document chunking in UTF-16 units, including isolated surrogate halves.
//! Stored text follows the captured WorkspaceDb boundary; fresh input stays lossless.
use serde::{Deserialize, Serialize};
pub const CHUNKER_VERSION: &str = "original-document-utf16-sqlite-v2";
const MAX: usize = 2000;
const OVERLAP: usize = 200;
pub const MAX_CHUNK_UNITS: usize = 8000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkOptions {
    size: usize,
    overlap: usize,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        Self { size: MAX, overlap: OVERLAP }
    }
}

impl ChunkOptions {
    pub fn new(size: usize, overlap: usize) -> crate::Result<Self> {
        if !(500..=MAX_CHUNK_UNITS).contains(&size) || overlap > 500 || overlap >= size {
            return Err(crate::Error::Invalid("Invalid chunk size or overlap".into()));
        }
        Ok(Self { size, overlap })
    }
}
const SEPARATORS: [&str; 9] = ["\n\n\n", "\n\n", "\n", ". ", "! ", "? ", "; ", ", ", " "];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DocumentChunk {
    pub ordinal: usize,
    pub text: String,
    pub pre_storage_utf16: Vec<u16>,
    pub storage_changes: StorageChanges,
    pub page_from: Option<u32>,
    pub page_to: Option<u32>,
    pub heading_path: Option<Vec<String>>,
}
#[derive(Clone, Debug)]
pub struct MarkdownSection {
    pub heading_path: Vec<String>,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StorageChanges {
    pub nul_removed: usize,
    pub unpaired_surrogates_replaced: usize,
}
/// ECMAScript WhiteSpace and LineTerminator (not Rust's Unicode White_Space).
fn js_space(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
fn trim(s: &str) -> &str {
    s.trim_matches(js_space)
}
fn trim_units(s: &[u16]) -> &[u16] {
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(js_space);
    let start = s.iter().position(|u| !space(u)).unwrap_or(s.len());
    let end = s.iter().rposition(|u| !space(u)).map_or(start, |i| i + 1);
    &s[start..end]
}
pub fn storage_text(units: &[u16]) -> (String, StorageChanges) {
    let filtered: Vec<_> = units.iter().copied().filter(|u| *u != 0).collect();
    let unpaired = char::decode_utf16(filtered.iter().copied())
        .filter(Result::is_err)
        .count();
    (
        String::from_utf16_lossy(&filtered),
        StorageChanges {
            nul_removed: units.len() - filtered.len(),
            unpaired_surrogates_replaced: unpaired,
        },
    )
}
fn chunk(
    ordinal: usize,
    units: Vec<u16>,
    page: Option<u32>,
    heading_path: Option<Vec<String>>,
) -> DocumentChunk {
    let (text, storage_changes) = storage_text(&units);
    DocumentChunk {
        ordinal,
        text,
        pre_storage_utf16: units,
        storage_changes,
        page_from: page,
        page_to: page,
        heading_path,
    }
}
pub fn chunk_pages(pages: &[(u32, String)]) -> Vec<DocumentChunk> {
    pages_with_options(pages, ChunkOptions::default())
}
fn pages_with_options(pages: &[(u32, String)], options: ChunkOptions) -> Vec<DocumentChunk> {
    let mut result = vec![];
    for (page, text) in pages {
        for piece in overlap(split(&text.encode_utf16().collect::<Vec<_>>(), options.size, 0), options.size, options.overlap) {
            let piece = trim_units(&piece);
            if !piece.is_empty() {
                result.push(chunk(result.len(), piece.to_vec(), Some(*page), None));
            }
        }
    }
    result
}
fn len(s: &str) -> usize {
    s.encode_utf16().count()
}
fn split(s: &[u16], max: usize, sep_index: usize) -> Vec<Vec<u16>> {
    if s.len() <= max {
        return vec![s.to_vec()];
    }
    if sep_index == SEPARATORS.len() {
        return s.chunks(max).map(<[u16]>::to_vec).collect();
    }
    let sep: Vec<_> = SEPARATORS[sep_index].encode_utf16().collect();
    let mut parts = vec![];
    let mut start = 0;
    while let Some(i) = s[start..].windows(sep.len()).position(|w| w == sep) {
        parts.push(&s[start..start + i]);
        start += i + sep.len();
    }
    if parts.is_empty() {
        return split(s, max, sep_index + 1);
    }
    parts.push(&s[start..]);
    let mut out = vec![];
    let mut buf: Vec<u16> = vec![];
    for p in parts.into_iter().flat_map(|p| split(p, max, sep_index + 1)) {
        let mut candidate = buf.clone();
        if !buf.is_empty() {
            candidate.extend_from_slice(&sep);
        }
        candidate.extend_from_slice(&p);
        if candidate.len() <= max {
            buf = candidate;
        } else {
            if !buf.is_empty() {
                out.push(buf);
            }
            buf = p;
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}
fn overlap(pieces: Vec<Vec<u16>>, max: usize, count: usize) -> Vec<Vec<u16>> {
    if count == 0 { return pieces; }
    let mut out: Vec<Vec<u16>> = vec![];
    for mut p in pieces {
        if let Some(prev) = out.last().filter(|p| !p.is_empty()) {
            let tail = &prev[prev.len().saturating_sub(count)..];
            let sep: &[u16] = if tail.ends_with(&[32]) { &[] } else { &[32] };
            if p.len() + tail.len() + sep.len() <= max {
                p = [tail, sep, &p].concat();
            }
        }
        out.push(p);
    }
    out
}
fn js_regex_line(line: &str) -> Option<&str> {
    let line = line
        .strip_suffix(['\r', '\u{2028}', '\u{2029}'])
        .unwrap_or(line);
    (!line.contains(['\r', '\u{2028}', '\u{2029}'])).then_some(line)
}
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let line = js_regex_line(line)?;
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let c = trimmed.chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let n = trimmed.chars().take_while(|x| *x == c).count();
    if n < 3 {
        None
    } else {
        Some((c, n, &trimmed[n..]))
    }
}
pub fn parse_markdown(raw: &str) -> Vec<MarkdownSection> {
    parse_markdown_inner(raw, None).expect("unbounded reference parser")
}
fn parse_markdown_inner(
    raw: &str,
    ticket: Option<&crate::session::Ticket>,
) -> crate::Result<Vec<MarkdownSection>> {
    // Only one leading BOM; closing frontmatter permits EOF or a same-line suffix.
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let frontmatter = regex::Regex::new(r"^---\r?\n([\s\S]*?)\r?\n---\r?\n?").unwrap();
    let raw = frontmatter.find(raw).map_or(raw, |m| &raw[m.end()..]);
    let normalized = raw.replace("\r\n", "\n");
    let lines = normalized.split('\n').collect::<Vec<_>>();
    let atx = regex::Regex::new(r"^(#{1,6})[\t ]+(.+?)[\t ]*$").unwrap();
    let closing = regex::Regex::new(r"[\t ]+#+$").unwrap();
    let mut out = vec![];
    let mut stack: Vec<(usize, String)> = vec![];
    let mut body = vec![];
    let mut active: Option<(char, usize)> = None;
    let mut i = 0;
    let flush =
        |out: &mut Vec<MarkdownSection>, body: &mut Vec<&str>, stack: &[(usize, String)]| {
            let text = trim(&body.join("\n")).to_string();
            body.clear();
            if !text.is_empty() {
                out.push(MarkdownSection {
                    heading_path: stack.iter().map(|(_, s)| s.clone()).collect(),
                    text,
                });
            }
        };
    while i < lines.len() {
        if let Some(t) = ticket {
            t.check()?;
            if out.len() > 8192 {
                return Err(crate::Error::Invalid(
                    "Markdown section budget exceeded".into(),
                ));
            }
        }
        let line = lines[i];
        if let Some((c, n, tail)) = fence(line) {
            if let Some((open, count)) = active {
                if c == open && n >= count && tail.chars().all(|c| c == ' ' || c == '\t') {
                    active = None;
                }
            } else if c != '`' || !tail.contains('`') {
                active = Some((c, n));
            }
            body.push(line);
            i += 1;
            continue;
        }
        if active.is_some() {
            body.push(line);
            i += 1;
            continue;
        }
        let mut heading = None;
        // JS dot excludes CR, LF, LS and PS, unlike Rust regex's default dot.
        if let Some(captures) = js_regex_line(line).and_then(|line| atx.captures(line)) {
            let title = closing.replace(&captures[2], "");
            heading = Some((captures[1].len(), trim(&title).to_owned()));
        } else if !trim(line).is_empty() && i + 1 < lines.len() {
            let next = lines[i + 1];
            let underline = next.trim_end_matches(js_space);
            if !underline.is_empty() && underline.chars().all(|c| c == '=') {
                heading = Some((1, trim(line).into()));
                i += 1;
            } else if !underline.is_empty() && len(next) >= 3 && underline.chars().all(|c| c == '-')
            {
                heading = Some((2, trim(line).into()));
                i += 1;
            }
        }
        if let Some((level, title)) = heading {
            flush(&mut out, &mut body, &stack);
            while stack.last().is_some_and(|(n, _)| *n >= level) {
                stack.pop();
            }
            if ticket.is_some()
                && stack.iter().map(|(_, s)| len(s)).sum::<usize>() + len(&title) > 4096
            {
                return Err(crate::Error::Invalid(
                    "Markdown heading provenance exceeds 4096 UTF-16 units".into(),
                ));
            }
            stack.push((level, title));
        } else {
            body.push(line);
        }
        i += 1;
    }
    flush(&mut out, &mut body, &stack);
    Ok(out)
}
pub fn chunk_markdown(raw: &str) -> Vec<DocumentChunk> {
    chunk_markdown_sections(&parse_markdown(raw))
}
pub fn chunk_markdown_sections(sections: &[MarkdownSection]) -> Vec<DocumentChunk> {
    sections_with_options(sections, ChunkOptions::default())
}
fn sections_with_options(sections: &[MarkdownSection], options: ChunkOptions) -> Vec<DocumentChunk> {
    let mut out = vec![];
    for section in sections {
        let prefix = section
            .heading_path
            .last()
            .filter(|s| !s.is_empty() && len(s) + 4 <= options.size / 2)
            .map(|s| format!("# {s}\n\n"))
            .unwrap_or_default();
        let body = trim(&section.text);
        if body.is_empty() {
            continue;
        }
        let full = format!("{prefix}{body}");
        let pieces = if len(&full) <= options.size {
            vec![full.encode_utf16().collect()]
        } else {
            split_markdown_body(body, options.size - len(&prefix), options.overlap)
                .into_iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    let p = trim_units(&p);
                    if p.is_empty() {
                        return None;
                    }
                    let mut text: Vec<u16> = if i == 0 {
                        prefix.encode_utf16().collect()
                    } else {
                        vec![]
                    };
                    text.extend_from_slice(p);
                    Some(text)
                })
                .collect()
        };
        for units in pieces {
            out.push(chunk(
                out.len(),
                units,
                None,
                if section.heading_path.is_empty() {
                    None
                } else {
                    Some(section.heading_path.clone())
                },
            ));
        }
    }
    out
}
/// Production admission is bounded separately from the pure original fixture APIs.
/// No previously persisted chunks are passed through these entry points.
pub fn chunk_pages_checked(
    pages: &[(u32, String)],
    ticket: &crate::session::Ticket,
) -> crate::Result<Vec<DocumentChunk>> {
    ChunkOptions::default().pages(pages, ticket)
}
pub fn chunk_markdown_checked(
    raw: &str,
    ticket: &crate::session::Ticket,
) -> crate::Result<Vec<DocumentChunk>> {
    ChunkOptions::default().markdown(raw, ticket)
}
pub fn chunk_sections_checked(
    sections: &[MarkdownSection],
    ticket: &crate::session::Ticket,
) -> crate::Result<Vec<DocumentChunk>> {
    ChunkOptions::default().sections(sections, ticket)
}
impl ChunkOptions {
    pub fn pages(
        self,
        pages: &[(u32, String)],
        ticket: &crate::session::Ticket,
    ) -> crate::Result<Vec<DocumentChunk>> {
        ticket.check()?;
        if pages.len() > 50000 || pages.iter().map(|(_, s)| s.len()).sum::<usize>() > 16 * 1024 * 1024 {
            return Err(crate::Error::Invalid(
                "Parsed page input budget exceeded".into(),
            ));
        }
        let mut out = vec![];
        let mut bytes = 0;
        for page in pages {
            ticket.check()?;
            append_bounded(
                &mut out,
                pages_with_options(std::slice::from_ref(page), self),
                &mut bytes,
            )?;
        }
        ticket.check()?;
        Ok(out)
    }
    pub fn markdown(
        self,
        raw: &str,
        ticket: &crate::session::Ticket,
    ) -> crate::Result<Vec<DocumentChunk>> {
        ticket.check()?;
        if raw.len() > 16 * 1024 * 1024 {
            return Err(crate::Error::Invalid(
                "Markdown input budget exceeded".into(),
            ));
        }
        self.sections(&parse_markdown_inner(raw, Some(ticket))?, ticket)
    }
    pub fn sections(
        self,
        sections: &[MarkdownSection],
        ticket: &crate::session::Ticket,
    ) -> crate::Result<Vec<DocumentChunk>> {
        ticket.check()?;
        if sections.len() > 8192
            || sections.iter().map(|s| s.text.len()).sum::<usize>() > 16 * 1024 * 1024
            || sections
                .iter()
                .any(|s| s.heading_path.iter().map(|h| len(h)).sum::<usize>() > 4096)
        {
            return Err(crate::Error::Invalid(
                "Section input or heading provenance budget exceeded".into(),
            ));
        }
        let mut out = vec![];
        let mut bytes = 0;
        for section in sections {
            ticket.check()?;
            append_bounded(
                &mut out,
                sections_with_options(std::slice::from_ref(section), self),
                &mut bytes,
            )?;
        }
        ticket.check()?;
        Ok(out)
    }
}
fn append_bounded(
    out: &mut Vec<DocumentChunk>,
    chunks: Vec<DocumentChunk>,
    bytes: &mut usize,
) -> crate::Result<()> {
    for mut c in chunks {
        *bytes += c.text.len()
            + c.pre_storage_utf16.len() * 2
            + c.heading_path
                .as_ref()
                .map_or(0, |h| h.iter().map(String::len).sum());
        if out.len() >= 50000 || *bytes > 32 * 1024 * 1024 {
            return Err(crate::Error::Invalid("Chunk output budget exceeded".into()));
        }
        c.ordinal = out.len();
        out.push(c);
    }
    Ok(())
}
fn cells(line: &str) -> Option<Vec<String>> {
    if line.starts_with("    ") || line.starts_with('\t') {
        return None;
    }
    let line = trim(line);
    let mut cells = vec![];
    let mut start = 0;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if c == '|' && !escaped {
            cells.push(trim(&line[start..i]).to_string());
            start = i + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    if cells.is_empty() {
        return None;
    }
    cells.push(trim(&line[start..]).into());
    if line.starts_with('|') {
        cells.remove(0);
    }
    if start == line.len() {
        cells.pop();
    }
    Some(cells)
}
fn split_markdown_body(body: &str, max: usize, overlap_units: usize) -> Vec<Vec<u16>> {
    let normalized = body.replace("\r\n", "\n");
    let lines = normalized.split('\n').collect::<Vec<_>>();
    let mut out = vec![];
    let mut prose = vec![];
    let mut active = None;
    let mut i = 0;
    let flush = |prose: &mut Vec<&str>, out: &mut Vec<Vec<u16>>| {
        let text = prose.join("\n");
        if !trim(&text).is_empty() {
            out.extend(overlap(
                split(&trim(&text).encode_utf16().collect::<Vec<_>>(), max, 0),
                max,
                overlap_units,
            ));
        }
        prose.clear();
    };
    while i < lines.len() {
        let line = lines[i];
        if let Some((c, n, tail)) = fence(line) {
            match active {
                None => active = Some((c, n)),
                Some((o, count)) if o == c && n >= count && trim(tail).is_empty() => active = None,
                _ => {}
            }
            prose.push(line);
            i += 1;
            continue;
        }
        let header = cells(line);
        let delim = lines.get(i + 1).and_then(|s| cells(s));
        let is_table = active.is_none()
            && header.as_ref().zip(delim.as_ref()).is_some_and(|(h, d)| {
                !h.is_empty()
                    && h.len() == d.len()
                    && d.iter().all(|s| {
                        let s = s.strip_prefix(':').unwrap_or(s);
                        let s = s.strip_suffix(':').unwrap_or(s);
                        s.len() >= 3 && s.chars().all(|c| c == '-')
                    })
            });
        if !is_table {
            prose.push(line);
            i += 1;
            continue;
        }
        flush(&mut prose, &mut out);
        let count = header.unwrap().len();
        let mut table = vec![line, lines[i + 1]];
        i += 2;
        while i < lines.len() && cells(lines[i]).is_some_and(|c| c.len() == count) {
            table.push(lines[i]);
            i += 1;
        }
        let head = table[..2].join("\n");
        if len(&head) > max || table[2..].iter().any(|r| len(&head) + 1 + len(r) > max) {
            out.extend(split(
                &table.join("\n").encode_utf16().collect::<Vec<_>>(),
                max,
                0,
            ));
            continue;
        }
        let mut fragment = head.clone();
        for row in &table[2..] {
            if len(&fragment) + 1 + len(row) > max {
                out.push(fragment.encode_utf16().collect());
                fragment = head.clone();
            }
            fragment.push('\n');
            fragment.push_str(row);
        }
        out.push(fragment.encode_utf16().collect());
    }
    flush(&mut prose, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_chunks_bound_utf16_and_apply_overlap_per_page_and_section() {
        let text = format!("{} extra", "a".repeat(500));
        let options = ChunkOptions::new(500, 3).unwrap();
        let pages = [(1, text.clone()), (2, "fresh".into())];
        let chunks = pages_with_options(&pages, options);
        assert_eq!(chunks[1].text, "aaa extra");
        assert_eq!(chunks[2].text, "fresh");
        let without = pages_with_options(&pages, ChunkOptions::new(500, 0).unwrap());
        assert_eq!(without[1].text, "extra");
        let sections = parse_markdown(&format!("# Intro\n{}", "🌍".repeat(1300)));
        let chunks = sections_with_options(&sections, options);
        assert!(chunks.len() > 5);
        assert!(chunks.iter().all(|c| c.pre_storage_utf16.len() <= 500));
        assert_eq!(sections_with_options(&sections, ChunkOptions::new(8000, 500).unwrap()).len(), 1);
        assert!(ChunkOptions::new(500, 500).is_err());
        assert!(ChunkOptions::new(8001, 0).is_err());
    }
    #[test]
    fn headings_code_and_unicode() {
        let chunks = chunk_markdown(
            "---\ntitle: ignored\n---\n# Über uns\nGrüne Energie.\n```sh\n# not a heading\n```\n## C#\nEnglish content.",
        );
        assert_eq!(chunks.len(), 2);
        assert_eq!(
            chunks[1].heading_path,
            Some(vec!["Über uns".into(), "C#".into()])
        );
        assert!(chunks[0].text.contains("# not a heading"));
        let chunks = chunk_pages(&[(1, "🦀".repeat(8000))]);
        assert!(chunks.iter().all(|c| len(&c.text) <= MAX));
    }
    #[test]
    fn long_table_repeats_header_without_losing_rows() {
        let rows = (0..250)
            .map(|i| format!("| {i} | Berlin |\n"))
            .collect::<String>();
        let chunks = chunk_markdown(&format!("# Data\n| ID | City |\n| --- | --- |\n{rows}"));
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|c| c.text.contains("| ID | City |")));
        for i in 0..250 {
            assert!(
                chunks
                    .iter()
                    .any(|c| c.text.contains(&format!("| {i} | Berlin |")))
            );
        }
    }
}
