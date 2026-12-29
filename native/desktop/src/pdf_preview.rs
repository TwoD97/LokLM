//! A citation authorizes a bounded read of its own verified revision only.
use crate::{document_revisions, ocr};
use loklm_core::{Error, Result, session::Ticket, store::Store};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize)]
pub struct Target {
    chunk_id: i64,
    document_id: i64,
    hash: Option<String>,
    revision: String,
    page: u32,
    offset: u32,
}

fn local_pdf(path: &Path) -> bool {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
    {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    }
    #[cfg(not(windows))]
    true
}

fn eligible_digest<'a>(path: &Path, hash: Option<&'a str>) -> Option<&'a str> {
    hash.filter(|h| local_pdf(path) && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn render(path: &Path, target: &Target, ticket: &Ticket) -> Result<Value> {
    let Some(hash) = eligible_digest(path, target.hash.as_deref()) else {
        return Ok(json!({"error":"unverified"}));
    };
    let Some(source) = document_revisions::read_source(path, ticket)? else {
        return Ok(json!({"error":"missing"}));
    };
    if !source.hash().eq_ignore_ascii_case(hash) {
        return Ok(json!({"error":"changed"}));
    }
    if !source.bytes.starts_with(b"%PDF-") {
        return Ok(json!({"error":"invalid"}));
    }
    if !ocr::available() {
        return Ok(json!({"error":"runtime"}));
    }
    ocr::preview(&source.bytes, target.page, ticket)
}

pub fn read(store: &Store, workspace: u64, target: Target, ticket: &Ticket) -> Result<Value> {
    if target.page == 0 || !target.offset.is_multiple_of(20) {
        return Err(Error::Invalid("Invalid PDF page".into()));
    }
    let snapshot = store.document_revision(target.document_id, ticket)?;
    if snapshot.digest() != target.revision {
        return Err(Error::Revoked);
    }
    let doc = store
        .document_page(target.document_id, 0, Some(target.chunk_id), ticket)?
        .document;
    let path = Path::new(&doc.source_path);
    if doc.content_hash != target.hash
        || !(doc.mime_type.as_deref() == Some("application/pdf")
            || path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")))
    {
        return Err(Error::Revoked);
    }
    let (last, total, chunks) = store.pdf_passages(doc.id, target.page, target.offset, ticket)?;
    let preview = render(path, &target, ticket).unwrap_or_else(|_| json!({"error":"render"}));
    ticket.check()?;
    Ok(
        json!({"workspace":workspace,"revision":target.revision,"preview":preview,"last":last,"chunks":chunks,"total":total,
        "page":target.page,"offset":target.offset,"chunk_id":target.chunk_id,"document_id":doc.id}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_preview_requires_local_path_and_complete_digest() {
        let path = Path::new(if cfg!(windows) {
            r"C:\offline\Example.PDF"
        } else {
            "/offline/Example.PDF"
        });
        let hash = "ab".repeat(32);
        assert_eq!(eligible_digest(path, Some(&hash)), Some(hash.as_str()));
        assert!(eligible_digest(path, None).is_none());
        assert!(eligible_digest(path, Some("short")).is_none());
        assert!(eligible_digest(path, Some(&"zz".repeat(32))).is_none());
        assert!(eligible_digest(Path::new("relative.pdf"), Some(&hash)).is_none());
        assert!(eligible_digest(Path::new(r"\\server\share\Example.pdf"), Some(&hash)).is_none());
    }
}
