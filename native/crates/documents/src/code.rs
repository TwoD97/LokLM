//! Original heuristic code chunking plus explicit pre/post-SQLite boundaries.
//! No traversal, imports, execution, AST, language detector or model calls.
use crate::{INPUT_LIMIT, OUTPUT_LIMIT};
use loklm_core::{Error, Result, session::Ticket};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Write, sync::OnceLock};

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;

pub const CODE_PARSER_VERSION: &str = "loklm-code-utf16-storage-v1";
pub const MAX_CODE_CHUNKS: usize = 8192;
pub const MAX_CODE_LINES: usize = 1_000_000;
const DEFAULT_MAX_CHARS: usize = 2000;
const MAX_CHARS: usize = 8000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeParseOptions {
    pub rel_path: Option<String>,
    pub max_chars: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct StorageChanges {
    pub nul_removed: usize,
    pub unpaired_surrogates_replaced: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CodeChunk {
    pub ordinal: usize,
    /// Actual original SQLite contract, not the fresh embedding input.
    pub text: String,
    /// Original JS chunk before persistChunks strips NUL and converts to UTF-8.
    /// May contain unpaired surrogate units. Never silently substitute `text`.
    pub pre_storage_utf16: Vec<u16>,
    pub context_prefix: Option<String>,
    pub heading_path: Option<Vec<String>>,
    pub scope: Option<String>,
    pub legacy_page_from: u32,
    pub legacy_page_to: u32,
    pub physical_line_from: Option<u32>,
    pub physical_line_to: Option<u32>,
    pub storage_changes: StorageChanges,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParsedCode {
    /// Node-compatible decoding of the untouched source, including BOM/NUL.
    /// Caller must additionally retain the original bytes and their digest.
    pub source_text: String,
    pub chunks: Vec<CodeChunk>,
    pub parser_version: String,
}

fn invalid(message: &'static str) -> Error {
    Error::Invalid(message.into())
}
fn js_space(c: u16) -> bool {
    matches!(c, 0x0009..=0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000..=0x200a |
        0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
fn trim_start(units: &[u16]) -> &[u16] {
    &units[units
        .iter()
        .position(|c| !js_space(*c))
        .unwrap_or(units.len())..]
}
fn trim(units: &[u16]) -> &[u16] {
    let start = trim_start(units);
    &start[..start
        .iter()
        .rposition(|c| !js_space(*c))
        .map_or(0, |i| i + 1)]
}
fn patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        // JS \s differs from Rust Unicode \s (notably BOM and U+0085).
        let whitespace = r"[\x09-\x0d\x20\u{00a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]";
        [
            r"^(?:export\s+)?(?:default\s+)?(?:abstract\s+)?(?:async\s+)?(?:function\*?|class|interface|enum|type|namespace|module)\s+([A-Za-z0-9_$]+)",
            r"^(?:async\s+)?(?:def|class)\s+([A-Za-z0-9_]+)",
            r"^func\s+(?:\([^)]*\)\s*)?([A-Za-z0-9_]+)",
            r"^(?:pub\s+)?(?:public\s+|private\s+|protected\s+|internal\s+|static\s+|final\s+|open\s+)*(?:fn|func|struct|impl|trait|enum|class|interface|object|protocol|extension|def|val|var)\s+([A-Za-z0-9_:<>]+)",
        ].into_iter().map(|p| Regex::new(&p.replace(r"\s", whitespace)).expect("static original declaration pattern")).collect()
    })
}
fn symbol(line: &[u16]) -> Option<String> {
    if line
        .iter()
        .take_while(|c| matches!(**c, 0x20 | 0x09))
        .count()
        > 2
    {
        return None;
    }
    // Names/grammar are ASCII. An unpaired unit cannot be whitespace or part
    // of a captured identifier, so this regex-only view cannot change a name.
    // The authoritative chunk units are never rewritten through this view.
    let text = String::from_utf16_lossy(trim_start(line));
    patterns()
        .iter()
        .find_map(|r| r.captures(&text).map(|c| c[1].to_owned()))
}
fn context_prefix(path: &str, scope: Option<&str>) -> String {
    let filename = path.rsplit('/').next().unwrap_or("");
    let stem = match filename.rfind('.') {
        Some(i) if i + 1 < filename.len() => &filename[..i],
        _ => filename,
    };
    let mut seen = HashSet::new();
    let mut words = Vec::new();
    for part in std::iter::once(stem).chain(scope) {
        for segment in part.split(|c: char| !c.is_ascii_alphanumeric()) {
            let bytes = segment.as_bytes();
            let mut start = 0;
            for i in 1..=bytes.len() {
                if i == bytes.len()
                    || ((bytes[i - 1].is_ascii_lowercase() || bytes[i - 1].is_ascii_digit())
                        && bytes[i].is_ascii_uppercase())
                {
                    let word = &segment[start..i];
                    if word.len() >= 3 {
                        let word = word.to_ascii_lowercase();
                        if seen.insert(word.clone()) {
                            words.push(word);
                        }
                    }
                    start = i;
                }
            }
        }
    }
    let word_text = words.join(" ");
    [Some(path), scope, Some(word_text.as_str())]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

struct Collector<'a> {
    ticket: &'a Ticket,
    path: Option<&'a str>,
    max: usize,
    scope: Option<String>,
    current: Vec<u16>,
    current_lines: usize,
    current_chars: usize,
    virtual_start: usize,
    physical_start: u32,
    physical_end: u32,
    chunks: Vec<CodeChunk>,
    // Counts each serialized chunk as it is built, preventing repeated long
    // scope/path metadata from accumulating unbounded intermediate allocations.
    accounted_bytes: usize,
}
impl Collector<'_> {
    fn flush(&mut self, virtual_end: usize) -> Result<()> {
        self.ticket.check()?;
        if self.current_lines == 0 {
            return Ok(());
        }
        let units = trim(&self.current);
        if !units.is_empty() {
            if self.chunks.len() >= MAX_CODE_CHUNKS {
                return Err(invalid("Code chunk count limit"));
            }
            let filtered: Vec<u16> = units.iter().copied().filter(|c| *c != 0).collect();
            let changes = StorageChanges {
                nul_removed: units.len() - filtered.len(),
                unpaired_surrogates_replaced: char::decode_utf16(filtered.iter().copied())
                    .filter(|c| c.is_err())
                    .count(),
            };
            let text = String::from_utf16_lossy(&filtered);
            let heading: Vec<String> = self
                .path
                .into_iter()
                .chain(self.scope.as_deref())
                .map(str::to_owned)
                .collect();
            let chunk = CodeChunk {
                ordinal: self.chunks.len(),
                text,
                pre_storage_utf16: units.to_vec(),
                context_prefix: self.path.map(|p| context_prefix(p, self.scope.as_deref())),
                heading_path: if heading.is_empty() {
                    None
                } else {
                    Some(heading)
                },
                scope: self.scope.clone(),
                legacy_page_from: (self.virtual_start + 1) as u32,
                legacy_page_to: (virtual_end + 1) as u32,
                physical_line_from: Some(self.physical_start),
                physical_line_to: Some(self.physical_end),
                storage_changes: changes,
            };
            let mut counter = OutputCounter {
                bytes: self.accounted_bytes.saturating_add(1),
                ticket: self.ticket,
            };
            let encoded = serde_json::to_writer(&mut counter, &chunk);
            self.ticket.check()?;
            encoded.map_err(|_| invalid("Serialized code chunks exceed 16 MiB"))?;
            self.accounted_bytes = counter.bytes;
            self.chunks.push(chunk);
        }
        self.current.clear();
        self.current_lines = 0;
        self.current_chars = 0;
        Ok(())
    }
    fn line(&mut self, units: &[u16], virtual_index: usize, physical_line: u32) -> Result<()> {
        self.ticket.check()?;
        let next_scope = symbol(units);
        let overflow = self.current_lines > 0 && self.current_chars + units.len() + 1 > self.max;
        // Exact original floating-point comparison, including its boundary.
        let declaration = self.current_lines > 0
            && next_scope.is_some()
            && self.current_chars as f64 > self.max as f64 * 0.35;
        if overflow || declaration {
            self.flush(virtual_index - 1)?;
        }
        if self.current_lines == 0 {
            self.virtual_start = virtual_index;
            self.physical_start = physical_line;
        } else {
            self.current.push(10);
        }
        if next_scope.is_some() {
            self.scope = next_scope;
        }
        self.current.extend_from_slice(units);
        self.current_lines += 1;
        self.current_chars += units.len() + 1;
        self.physical_end = physical_line;
        Ok(())
    }
}

struct OutputCounter<'a> {
    bytes: usize,
    ticket: &'a Ticket,
}
impl Write for OutputCounter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.ticket
            .check()
            .map_err(|_| std::io::Error::other("Revoked"))?;
        self.bytes = self.bytes.saturating_add(bytes.len());
        if self.bytes > OUTPUT_LIMIT {
            return Err(std::io::Error::other("Code output limit"));
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Bounded pure byte-input operation. It reads no paths and imports no files.
/// File admission/ignore policy, workspace authorization and raw-byte retention
/// remain caller responsibilities. No partial result escapes on limit/revoke.
pub fn parse_code(bytes: &[u8], options: &CodeParseOptions, ticket: &Ticket) -> Result<ParsedCode> {
    ticket.check()?;
    if bytes.len() > INPUT_LIMIT {
        return Err(invalid("Code input exceeds 16 MiB"));
    }
    let max = match options.max_chars {
        None | Some(0) => DEFAULT_MAX_CHARS,
        Some(n) => n as usize,
    };
    if max > MAX_CHARS {
        return Err(invalid("Code UTF-16 chunk budget exceeds 8000"));
    }
    if let Some(path) = &options.rel_path
        && (path.encode_utf16().count() > 4096 || path.contains('\0'))
    {
        return Err(invalid("Code relative-path metadata limit"));
    }
    let source_text = String::from_utf8_lossy(bytes).into_owned();
    ticket.check()?;
    if source_text.len() > OUTPUT_LIMIT {
        return Err(invalid("Decoded code output limit"));
    }
    let mut source_counter = OutputCounter { bytes: 0, ticket };
    let encoded_source = serde_json::to_writer(&mut source_counter, &source_text);
    ticket.check()?;
    encoded_source.map_err(|_| invalid("Serialized code source exceeds 16 MiB"))?;
    let mut collector = Collector {
        ticket,
        path: options.rel_path.as_deref().filter(|p| !p.is_empty()),
        max,
        scope: None,
        current: Vec::new(),
        current_lines: 0,
        current_chars: 0,
        virtual_start: 0,
        physical_start: 0,
        physical_end: 0,
        chunks: Vec::new(),
        accounted_bytes: source_counter.bytes,
    };
    let mut virtual_index: usize = 0;
    for (physical, raw) in source_text.split('\n').enumerate() {
        ticket.check()?;
        if physical >= MAX_CODE_LINES {
            return Err(invalid("Code physical-line count limit"));
        }
        let units: Vec<u16> = raw.encode_utf16().collect();
        ticket.check()?;
        // JS hardSplit returns one empty piece for an empty line.
        let pieces = units.chunks(max);
        let count = if units.is_empty() { 1 } else { pieces.len() };
        if virtual_index.saturating_add(count) > MAX_CODE_LINES {
            return Err(invalid("Code virtual-line count limit"));
        }
        if units.is_empty() {
            collector.line(&[], virtual_index, (physical + 1) as u32)?;
            virtual_index += 1;
        } else {
            for piece in pieces {
                collector.line(piece, virtual_index, (physical + 1) as u32)?;
                virtual_index += 1;
            }
        }
    }
    collector.flush(virtual_index - 1)?;
    let result = ParsedCode {
        chunks: collector.chunks,
        source_text,
        parser_version: CODE_PARSER_VERSION.into(),
    };
    // Serialize into a counter, not a second giant output buffer. Include the
    // UTF16 arrays, duplicate text, escaping, path/scope and all metadata.
    let encoded = serde_json::to_writer(&mut OutputCounter { bytes: 0, ticket }, &result);
    ticket.check()?;
    encoded.map_err(|_| invalid("Serialized code output exceeds 16 MiB"))?;
    ticket.check()?;
    Ok(result)
}
