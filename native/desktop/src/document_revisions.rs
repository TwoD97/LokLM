//! Explicit document revision preparation. No store writes, models or embeddings.
use loklm_core::{
    Error, Result,
    chunking::{self, DocumentChunk},
    session::Ticket,
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

pub const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;
pub fn generated(path: &str) -> bool {
    path.starts_with("loklm-generated:")
}

/// Nearest millisecond, with half ties toward +infinity like Math.round.
/// Integer arithmetic retains negative dates and avoids truncation toward zero.
fn rounded_milliseconds(duration: Duration, before_epoch: bool) -> Result<i64> {
    // Duration's u64 seconds fit comfortably in i128 nanoseconds.
    let magnitude =
        i128::from(duration.as_secs()) * 1_000_000_000 + i128::from(duration.subsec_nanos());
    let nanos = if before_epoch { -magnitude } else { magnitude };
    i64::try_from((nanos + 500_000).div_euclid(1_000_000))
        .map_err(|_| Error::Invalid("Source modification time exceeds the supported range".into()))
}

fn source_timestamp(time: SystemTime) -> Result<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => rounded_milliseconds(duration, false),
        Err(error) => rounded_milliseconds(error.duration(), true),
    }
}

pub struct Source {
    pub bytes: Zeroizing<Vec<u8>>,
    pub mtime: Option<i64>,
    // Keep the Windows read/share guard through parsing and publication.
    _file: Option<File>,
}
impl Source {
    pub fn stored(text: &str, mtime: Option<i64>, ticket: &Ticket) -> Result<Self> {
        ticket.check()?;
        if text.len() > MAX_SOURCE_BYTES {
            return Err(Error::Invalid("Document larger than 16 MiB".into()));
        }
        Ok(Self {
            bytes: Zeroizing::new(text.as_bytes().to_vec()),
            mtime,
            _file: None,
        })
    }
    pub fn hash(&self) -> String {
        hex::encode(Sha256::digest(&self.bytes))
    }
}

/// None means a genuinely missing path, never a permission/read/parser failure.
pub fn read_source(path: &Path, ticket: &Ticket) -> Result<Option<Source>> {
    ticket.check()?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ, no write/delete during this operation.
    }
    let file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let before = file.metadata()?;
    if !before.is_file() {
        return Err(Error::Invalid("Select a regular source file".into()));
    }
    if before.len() > MAX_SOURCE_BYTES as u64 {
        return Err(Error::Invalid("Maximum import size is 16 MiB".into()));
    }
    let mut bytes = Zeroizing::new(Vec::new());
    (&file)
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    ticket.check()?;
    let after = file.metadata()?;
    if bytes.len() > MAX_SOURCE_BYTES
        || before.len() != after.len()
        || before.modified()? != after.modified()?
        || bytes.len() as u64 != after.len()
    {
        return Err(Error::Invalid(
            "Source changed while reading; try again".into(),
        ));
    }
    let mtime = Some(source_timestamp(after.modified()?)?);
    Ok(Some(Source {
        bytes,
        mtime,
        _file: Some(file),
    }))
}

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "rst", "json", "yaml", "yml", "toml", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py",
    "go", "rs", "java", "kt", "c", "h", "cpp", "hpp", "cs", "rb", "php", "swift", "sh", "css",
    "scss", "sql", "xml",
];

pub fn supported_extensions() -> Vec<&'static str> {
    [
        "md", "markdown", "html", "pdf", "docx", "png", "jpg", "jpeg", "webp", "tif", "tiff",
        "bmp", "gif",
    ]
    .into_iter()
    .chain(TEXT_EXTENSIONS.iter().copied())
    .collect()
}

pub fn source_mime(path: &Path) -> Result<&'static str> {
    match path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        extension if TEXT_EXTENSIONS.contains(&extension) => Ok("text/plain"),
        "md" | "markdown" => Ok("text/markdown"),
        "html" => Ok("text/html"),
        "pdf" => Ok("application/pdf"),
        "png" => Ok("image/png"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        "webp" => Ok("image/webp"),
        "tif" | "tiff" => Ok("image/tiff"),
        "bmp" => Ok("image/bmp"),
        "gif" => Ok("image/gif"),
        "docx" => Ok("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        _ => Err(Error::Unsupported(
            "Select a text, Markdown, HTML, PDF, DOCX or raster image file".into(),
        )),
    }
}

pub fn parse(bytes: &[u8], mime: &str, ticket: &Ticket) -> Result<Vec<DocumentChunk>> {
    ticket.check()?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(Error::Invalid("Document larger than 16 MiB".into()));
    }
    let chunks = match mime {
        "text/plain" => {
            let text = String::from_utf8_lossy(bytes);
            chunking::chunk_pages_checked(
                &[(1, text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())],
                ticket,
            )?
        }
        "text/markdown" => {
            chunking::chunk_markdown_checked(&String::from_utf8_lossy(bytes), ticket)?
        }
        "text/html" => {
            let parsed = loklm_documents::parse_html_isolated(bytes, ticket)?;
            chunking::chunk_pages_checked(&[(1, parsed.text)], ticket)?
        }
        "application/pdf" => {
            let pages = match loklm_documents::parse_isolated(bytes, ticket) {
                Ok(parsed) => parsed.pages,
                Err(Error::Unsupported(message))
                    if crate::ocr::available()
                        && (message.contains("contains images")
                            || message
                                .contains("PDF forms, annotations and bookmark hierarchy")
                            || message.contains("Inline PDF images")
                            || message.contains("no extractable text")) =>
                {
                    let pages = crate::ocr::extract(bytes, crate::ocr::Format::Pdf, ticket)?;
                    let text = pages
                        .iter()
                        .map(|(page, text, _)| (*page, text.clone()))
                        .collect::<Vec<_>>();
                    let mut chunks = chunking::chunk_pages_checked(&text, ticket)?;
                    for chunk in &mut chunks {
                        if let Some((_, _, headings)) = pages
                            .iter()
                            .find(|(page, _, _)| Some(*page) == chunk.page_from)
                            && !headings.is_empty()
                        {
                            chunk.heading_path = Some(headings.clone());
                        }
                    }
                    return Ok(chunks);
                }
                Err(error) => return Err(error),
            };
            chunking::chunk_pages_checked(&pages, ticket)?
        }
        "image/png" | "image/jpeg" | "image/webp" | "image/tiff" | "image/bmp" | "image/gif" => {
            chunking::chunk_pages_checked(
                &crate::ocr::extract(bytes, crate::ocr::Format::Image, ticket)?
                    .into_iter()
                    .map(|(page, text, _)| (page, text))
                    .collect::<Vec<_>>(),
                ticket,
            )?
        }
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => {
            let parsed = match loklm_documents::parse_docx_isolated(bytes, ticket) {
                Ok(parsed) => parsed,
                Err(Error::Unsupported(message))
                    if crate::ocr::available()
                        && message.starts_with("This DOCX contains content requiring") =>
                {
                    let pages = crate::ocr::extract(bytes, crate::ocr::Format::Docx, ticket)?;
                    return chunking::chunk_markdown_checked(&pages[0].1, ticket);
                }
                Err(error) => return Err(error),
            };
            let sections = parsed
                .sections
                .into_iter()
                .map(|section| chunking::MarkdownSection {
                    heading_path: section.heading_path,
                    text: section.text,
                })
                .collect::<Vec<_>>();
            chunking::chunk_sections_checked(&sections, ticket)?
        }
        _ => {
            return Err(Error::Unsupported(
                "Unsupported stored document type".into(),
            ));
        }
    };
    ticket.check()?;
    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;
    #[test]
    fn source_timestamps_round_half_toward_positive_infinity() {
        for (nanos, expected) in [
            (0, 0),
            (499_000, 0),
            (499_999, 0),
            (499_900, 0),
            (500_000, 1),
            (500_100, 1),
            (1_499_000, 1),
            (1_500_000, 2),
        ] {
            assert_eq!(
                rounded_milliseconds(Duration::from_nanos(nanos), false).unwrap(),
                expected
            );
            // Windows SystemTime stores 100 ns ticks. Keep the arithmetic
            // cases above exact; only round-trip representable OS timestamps.
            if nanos % 100 == 0 {
                assert_eq!(
                    source_timestamp(UNIX_EPOCH + Duration::from_nanos(nanos)).unwrap(),
                    expected
                );
            }
        }
        for (nanos, expected) in [
            (499_000, 0),
            (500_000, 0),
            (500_001, -1),
            (500_100, -1),
            (1_499_000, -1),
            (1_500_000, -1),
            (1_500_001, -2),
            (1_500_100, -2),
        ] {
            assert_eq!(
                rounded_milliseconds(Duration::from_nanos(nanos), true).unwrap(),
                expected
            );
            if nanos % 100 == 0 {
                assert_eq!(
                    source_timestamp(UNIX_EPOCH - Duration::from_nanos(nanos)).unwrap(),
                    expected
                );
            }
        }
        assert_eq!(
            rounded_milliseconds(Duration::new(1, 999_500_000), false).unwrap(),
            2000
        );
        assert_eq!(
            rounded_milliseconds(Duration::new(1, 999_500_000), true).unwrap(),
            -1999
        );
    }

    #[test]
    fn source_timestamp_range_is_checked_after_rounding() {
        let upper = Duration::from_millis(i64::MAX as u64);
        let lower = Duration::from_millis(i64::MAX as u64 + 1);
        assert_eq!(
            rounded_milliseconds(upper + Duration::from_nanos(499_999), false).unwrap(),
            i64::MAX
        );
        assert!(rounded_milliseconds(upper + Duration::from_nanos(500_000), false).is_err());
        assert_eq!(
            rounded_milliseconds(lower + Duration::from_nanos(500_000), true).unwrap(),
            i64::MIN
        );
        assert!(rounded_milliseconds(lower + Duration::from_nanos(500_001), true).is_err());
        assert!(rounded_milliseconds(Duration::MAX, false).is_err());
        assert!(rounded_milliseconds(Duration::MAX, true).is_err());
    }
    #[test]
    fn stored_generated_source_uses_original_marker_and_text_parser() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        assert!(generated("loklm-generated:note/1"));
        assert!(!generated("C:/loklm-generated.txt"));
        let source = Source::stored("# Kept heading\n\nStored revision", None, &ticket).unwrap();
        let chunks = parse(&source.bytes, "text/markdown", &ticket).unwrap();
        assert!(!chunks.is_empty());
        assert!(chunks.iter().any(|c| c.text.contains("Stored revision")));
        assert!(source_mime(Path::new("file.exe")).is_err());
        ticket.cancel();
        assert!(Source::stored("denied", None, &ticket).is_err());
        assert!(parse(b"denied", "text/plain", &ticket).is_err());
    }
}
