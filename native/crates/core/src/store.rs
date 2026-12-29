use crate::{Error, Result, session::Ticket};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use zeroize::Zeroizing;

mod import_queue;
pub use import_queue::PendingImport;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub id: i64,
    pub title: String,
    pub source_path: String,
    pub chunk_count: i64,
    pub mime_type: Option<String>,
    pub byte_size: Option<i64>,
    pub content_hash: Option<String>,
    #[serde(default)]
    pub added_at: Option<i64>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub missing_at: Option<i64>,
    #[serde(default)]
    pub missing_dismissed_at: Option<i64>,
}
/// Bounded reader of the indexed revision, never a read of a mutable source file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentPage {
    pub document: Document,
    pub chunks: Vec<SourceHit>,
    pub offset: usize,
    pub total: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceHit {
    pub chunk_id: i64,
    pub document_id: i64,
    pub title: String,
    pub text: String,
    pub source_path: String,
    pub ordinal: i64,
    pub page_from: Option<i64>,
    pub page_to: Option<i64>,
    pub heading_path: Option<Vec<String>>,
    pub language: Option<String>,
    pub score: f64,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySort {
    #[default]
    Relevance,
    Filename,
    Added,
}

struct LibraryCandidate {
    chunk: i64,
    title: String,
    score: f64,
    added_at: Option<i64>,
    filename_key: String,
}

impl LibraryCandidate {
    fn new(chunk: i64, title: String, score: f64, added_at: Option<i64>) -> Self {
        let title = title.to_lowercase();
        let filename_key = title.nfd().filter(|ch| !is_combining_mark(*ch)).collect();
        Self { chunk, title, score, added_at, filename_key }
    }
}

fn sort_library_candidates(
    matches: &mut [(i64, LibraryCandidate)],
    sort: LibrarySort,
    query: &str,
    filename_order: Option<&[i64]>,
) {
    // The WebView supplies collation ranks only, never candidate membership.
    // Missing/stale IDs retain deterministic native ordering after ranked IDs.
    let mut ranks = std::collections::HashMap::new();
    if let LibrarySort::Filename = sort {
        for (index, id) in filename_order.unwrap_or_default().iter().enumerate() {
            ranks.entry(*id).or_insert(index);
        }
    }
    let rank = |id: &i64| ranks.get(id).copied().unwrap_or(usize::MAX);
    matches.sort_by(|(left_id, left), (right_id, right)| {
        match sort {
            LibrarySort::Filename => rank(left_id).cmp(&rank(right_id))
                .then_with(|| left.filename_key.cmp(&right.filename_key))
                .then_with(|| left.title.cmp(&right.title)),
            LibrarySort::Added => right.added_at.unwrap_or(0).cmp(&left.added_at.unwrap_or(0)),
            LibrarySort::Relevance => right.title.contains(query).cmp(&left.title.contains(query))
                .then_with(|| right.score.total_cmp(&left.score)),
        }.then_with(|| left_id.cmp(right_id))
    });
}

#[test]
fn library_unicode_order_precedes_hit_limit_without_adding_unmatched_ids() {
    let mut hits = (1..=51).map(|id| {
        let title = if id == 51 { "Öl" } else { "Alpha" };
        (id, LibraryCandidate::new(id, title.into(), 1.0, None))
    }).collect::<Vec<_>>();
    sort_library_candidates(&mut hits, LibrarySort::Filename, "", Some(&[99, 51, 2, 51]));
    assert_eq!((hits[0].0, hits[1].0, hits[2].0), (51, 2, 1));
    assert_eq!(hits.len(), 51);
    sort_library_candidates(&mut hits, LibrarySort::Relevance, "öl", Some(&[1]));
    assert_eq!(hits[0].0, 51);
}

// Filter before ranking and the 50-hit cap. An explicitly empty selection
// matches nothing, while an omitted selection keeps the entire workspace.
fn retain_library_selection(
    matches: &mut std::collections::BTreeMap<i64, LibraryCandidate>,
    ids: Option<&[i64]>,
) {
    if let Some(ids) = ids {
        let allowed = ids.iter().copied().collect::<std::collections::BTreeSet<_>>();
        matches.retain(|id, _| allowed.contains(id));
    }
}

#[test]
fn library_selection_distinguishes_empty_from_all_and_preserves_late_hits() {
    let mut matches = (1..=51).map(|id| (id, LibraryCandidate::new(id, String::new(), 0.0, None)))
        .collect::<std::collections::BTreeMap<_, _>>();
    retain_library_selection(&mut matches, None);
    assert_eq!(matches.len(), 51);
    retain_library_selection(&mut matches, Some(&[51, 51, 52]));
    assert_eq!(matches.keys().copied().collect::<Vec<_>>(), [51]);
    retain_library_selection(&mut matches, Some(&[]));
    assert!(matches.is_empty());
}

type ProvenanceRow = (String, Vec<u8>, String, usize, usize);
const PROVENANCE_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS native_chunk_provenance_v1 (
    chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
    chunker_version TEXT NOT NULL, pre_storage_utf16 BLOB NOT NULL,
    input_sha256 TEXT NOT NULL, nul_removed INTEGER NOT NULL,
    unpaired_surrogates_replaced INTEGER NOT NULL);";
const FRESH_IDENTITY: &str = "pending:bundled:bge-m3:original-document-utf16-sqlite-v2";
const LEGACY_INPUT_VERSION: &str = "legacy-stored-text-v1";
const REVISION_MAX_ROWS: usize = 50_000;
const REVISION_MAX_BYTES: usize = 64 * 1024 * 1024;

/// Expected source revision, issued only by this open Store. Retain server-side
/// while reading/parsing; the digest alone is not permission to mutate a store.
#[derive(Clone, Debug)]
pub struct DocumentRevision {
    owner: std::sync::Arc<()>,
    document_id: i64,
    digest: String,
    source_path: String,
    title: String,
    mime_type: Option<String>,
    content_hash: Option<String>,
    source_mtime: Option<i64>,
    missing_at: Option<i64>,
    missing_dismissed_at: Option<i64>,
    generated_text: Option<String>,
}
impl DocumentRevision {
    pub fn document_id(&self) -> i64 {
        self.document_id
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn source_path(&self) -> &str {
        &self.source_path
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn mime_type(&self) -> Option<&str> {
        self.mime_type.as_deref()
    }
    pub fn content_hash(&self) -> Option<&str> {
        self.content_hash.as_deref()
    }
    pub fn source_mtime(&self) -> Option<i64> {
        self.source_mtime
    }
    pub fn missing_at(&self) -> Option<i64> {
        self.missing_at
    }
    pub fn missing_dismissed_at(&self) -> Option<i64> {
        self.missing_dismissed_at
    }
    pub fn generated_text(&self) -> Option<&str> {
        self.generated_text.as_deref()
    }

    fn require_unacknowledged_missing(&self) -> Result<()> {
        if self.source_path.starts_with("loklm-generated:")
            || self.generated_text.is_some()
            || self.missing_at.is_none()
            || self.missing_dismissed_at >= self.missing_at
        {
            return Err(Error::Invalid("This source is no longer awaiting a decision".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum RevisionMode<'a> {
    Refresh,
    Reindex,
    ReplaceSource {
        source_path: &'a str,
        title: &'a str,
        mime_type: Option<&'a str>,
    },
}

/// Bytes and prepared chunks must describe the same caller-owned source read.
/// This method does not open paths or invoke a parser/model. None is admitted
/// only for Refresh when the raw-byte hash equals the expected/current hash.
pub struct RevisionInput<'a> {
    pub source_bytes: &'a [u8],
    pub chunks: Option<&'a [crate::chunking::DocumentChunk]>,
    pub source_mtime: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevisionOutcome {
    Unchanged {
        document_id: i64,
    },
    Reindexed {
        document_id: i64,
        chunk_count: usize,
        retired_chunks: usize,
        retired_citations: usize,
    },
}

fn table_exists(db: &Connection, name: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |r| r.get(0),
    )?)
}

/// Length-delimited SQLite values, with type tags and a total byte admission
/// bound. No JSON ordering, chunk text coercion or serialized snapshot input.
fn hash_revision_row(
    row: &rusqlite::Row<'_>,
    columns: std::ops::Range<usize>,
    hash: &mut Sha256,
    used: &mut usize,
) -> Result<()> {
    use rusqlite::types::ValueRef;
    for column in columns {
        let value = row.get_ref(column)?;
        let length = match value {
            ValueRef::Null => 0,
            ValueRef::Integer(_) | ValueRef::Real(_) => 8,
            ValueRef::Text(bytes) | ValueRef::Blob(bytes) => bytes.len(),
        };
        *used = used
            .checked_add(length + 9)
            .filter(|n| *n <= REVISION_MAX_BYTES)
            .ok_or_else(|| {
                Error::Invalid("Document revision exceeds 64 MiB snapshot budget".into())
            })?;
        hash.update((length as u64).to_le_bytes());
        match value {
            ValueRef::Null => hash.update([0]),
            ValueRef::Integer(value) => {
                hash.update([1]);
                hash.update(value.to_le_bytes());
            }
            ValueRef::Real(value) => {
                hash.update([2]);
                hash.update(value.to_bits().to_le_bytes());
            }
            ValueRef::Text(bytes) => {
                hash.update([3]);
                hash.update(bytes);
            }
            ValueRef::Blob(bytes) => {
                hash.update([4]);
                hash.update(bytes);
            }
        }
    }
    Ok(())
}

pub(crate) fn read_document_revision(
    db: &Connection,
    document: i64,
    owner: std::sync::Arc<()>,
    ticket: &Ticket,
) -> Result<DocumentRevision> {
    ticket.check()?;
    if document <= 0 {
        return Err(Error::Invalid("Invalid document ID".into()));
    }
    let mut hash = Sha256::new();
    hash.update(b"loklm-document-revision-v1\0");
    let mut used = 0;
    let mut statement = db.prepare("SELECT id,title,source_path,mime_type,byte_size,content_hash,source_mtime,status,chunk_count,token_count,missing_at,missing_dismissed_at,generated_text FROM documents WHERE id=?1")?;
    let mut rows = statement.query([document])?;
    let row = rows
        .next()?
        .ok_or_else(|| Error::Invalid("Document not found in this workspace".into()))?;
    hash_revision_row(row, 0..12, &mut hash, &mut used)?;
    if used > 64 * 1024 {
        return Err(Error::Invalid(
            "Document metadata exceeds snapshot budget".into(),
        ));
    }
    if matches!(row.get_ref(12)?, rusqlite::types::ValueRef::Text(bytes) if bytes.len() > 16 * 1024 * 1024)
    {
        return Err(Error::Invalid(
            "Generated source exceeds 16 MiB snapshot budget".into(),
        ));
    }
    hash_revision_row(row, 12..13, &mut hash, &mut used)?;
    let mut revision = DocumentRevision {
        owner,
        document_id: document,
        digest: String::new(),
        title: row.get(1)?,
        source_path: row.get(2)?,
        mime_type: row.get(3)?,
        content_hash: row.get(5)?,
        source_mtime: row.get(6)?,
        missing_at: row.get(10)?,
        missing_dismissed_at: row.get(11)?,
        generated_text: row.get(12)?,
    };
    drop(rows);
    drop(statement);
    let provenance = table_exists(db, "native_chunk_provenance_v1")?;
    if provenance {
        validate_provenance_schema(db)?;
    }
    let sql = if provenance {
        "SELECT c.id,c.document_id,c.ordinal,c.text,c.context_prefix,c.token_count,c.page_from,c.page_to,c.heading_path,c.language,p.chunker_version,p.pre_storage_utf16,p.input_sha256,p.nul_removed,p.unpaired_surrogates_replaced FROM chunks c LEFT JOIN native_chunk_provenance_v1 p ON p.chunk_id=c.id WHERE c.document_id=?1 ORDER BY c.ordinal,c.id LIMIT 50001"
    } else {
        "SELECT c.id,c.document_id,c.ordinal,c.text,c.context_prefix,c.token_count,c.page_from,c.page_to,c.heading_path,c.language,NULL,NULL,NULL,NULL,NULL FROM chunks c WHERE c.document_id=?1 ORDER BY c.ordinal,c.id LIMIT 50001"
    };
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query([document])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        ticket.check()?;
        count += 1;
        if count > REVISION_MAX_ROWS {
            return Err(Error::Invalid(
                "Document revision exceeds 50000 chunks".into(),
            ));
        }
        hash.update(b"chunk\0");
        hash_revision_row(row, 0..15, &mut hash, &mut used)?;
    }
    hash.update((count as u64).to_le_bytes());
    revision.digest = hex::encode(hash.finalize());
    ticket.check()?;
    Ok(revision)
}

fn validate_revision_chunks(
    byte_size: usize,
    chunks: &[crate::chunking::DocumentChunk],
    ticket: &Ticket,
) -> Result<()> {
    if byte_size > 16 * 1024 * 1024 || chunks.is_empty() || chunks.len() > REVISION_MAX_ROWS {
        return Err(Error::Invalid(
            "Invalid prepared revision size or chunk count".into(),
        ));
    }
    let mut total = 0usize;
    for (ordinal, chunk) in chunks.iter().enumerate() {
        ticket.check()?;
        if chunk.ordinal != ordinal
            || chunk.pre_storage_utf16.is_empty()
            || chunk.pre_storage_utf16.len() > crate::chunking::MAX_CHUNK_UNITS
            || chunk
                .heading_path
                .as_ref()
                .is_some_and(|h| h.iter().map(|s| s.encode_utf16().count()).sum::<usize>() > 4096)
            || crate::chunking::storage_text(&chunk.pre_storage_utf16)
                != (chunk.text.clone(), chunk.storage_changes.clone())
        {
            return Err(Error::Invalid("Invalid prepared revision chunk".into()));
        }
        let size = chunk.text.len()
            + chunk.pre_storage_utf16.len() * 2
            + chunk
                .heading_path
                .as_ref()
                .map_or(0, |h| h.iter().map(String::len).sum());
        total = total
            .checked_add(size)
            .filter(|n| *n <= 32 * 1024 * 1024)
            .ok_or_else(|| Error::Invalid("Prepared revision exceeds chunk byte budget".into()))?;
    }
    Ok(())
}

fn insert_revision_chunks(
    db: &Connection,
    document: i64,
    chunks: &[crate::chunking::DocumentChunk],
    ticket: &Ticket,
) -> Result<()> {
    for chunk in chunks {
        ticket.check()?;
        db.execute("INSERT INTO chunks(document_id,ordinal,text,token_count,page_from,page_to,heading_path,embedder_identity) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)", params![document,chunk.ordinal,chunk.text,(chunk.pre_storage_utf16.len() as f64 / 3.5).ceil() as i64,chunk.page_from,chunk.page_to,chunk.heading_path.as_ref().map(serde_json::to_string).transpose()?,FRESH_IDENTITY])?;
        let chunk_id = db.last_insert_rowid();
        let units: Vec<u8> = chunk
            .pre_storage_utf16
            .iter()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        db.execute("INSERT INTO native_chunk_provenance_v1(chunk_id,chunker_version,pre_storage_utf16,input_sha256,nul_removed,unpaired_surrogates_replaced) VALUES(?1,?2,?3,?4,?5,?6)", params![chunk_id,crate::chunking::CHUNKER_VERSION,units,input_digest(crate::chunking::CHUNKER_VERSION,&chunk.pre_storage_utf16),chunk.storage_changes.nul_removed,chunk.storage_changes.unpaired_surrogates_replaced])?;
    }
    Ok(())
}
/// Immutable snapshot; only Store can construct one. Text conversion is explicit
/// and cannot replace isolated UTF-16 halves or discard NUL for a model call.
#[derive(Clone, Debug)]
pub struct EmbeddingInput {
    owner: std::sync::Arc<()>,
    chunk_id: i64,
    version: String,
    units: Vec<u16>,
    digest: String,
    stored_text: String,
}
impl EmbeddingInput {
    pub fn chunk_id(&self) -> i64 {
        self.chunk_id
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn utf16(&self) -> &[u16] {
        &self.units
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn model_text(&self) -> Result<String> {
        if self.units.contains(&0) {
            return Err(Error::Unsupported("Embedding input contains NUL; lexical search and source reading remain available; tokenizer equivalence is pending".into()));
        }
        String::from_utf16(&self.units).map_err(|_| Error::Unsupported("Embedding input contains isolated UTF-16 units; lexical search and source reading remain available; tokenizer equivalence is pending".into()))
    }
}
fn input_digest(version: &str, units: &[u16]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"loklm-document-embedding-input\0");
    hash.update(version.as_bytes());
    hash.update([0]);
    for unit in units {
        hash.update(unit.to_le_bytes());
    }
    hex::encode(hash.finalize())
}
fn validate_shape(
    db: &Connection,
    table: &str,
    columns: &[(&str, &str, i64, i64)],
    foreign_keys: &[(&str, &str, &str)],
) -> Result<()> {
    let mut st = db.prepare(&format!("PRAGMA table_info({table})"))?;
    let actual = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if actual.len() != columns.len()
        || actual
            .iter()
            .zip(columns)
            .any(|(a, b)| a.0 != b.0 || a.1 != b.1 || a.2 != b.2 || a.3 != b.3)
    {
        return Err(Error::Unsupported(
            "Unknown or partial native provenance schema".into(),
        ));
    }
    let mut st = db.prepare(&format!("PRAGMA foreign_key_list({table})"))?;
    let actual = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(6)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if actual.len() != foreign_keys.len()
        || actual
            .iter()
            .zip(foreign_keys)
            .any(|(a, b)| a.0 != b.0 || a.1 != b.1 || a.2 != b.2 || a.3 != "CASCADE")
    {
        return Err(Error::Unsupported(
            "Native provenance cascade constraints are missing".into(),
        ));
    }
    Ok(())
}
fn validate_provenance_schema(db: &Connection) -> Result<()> {
    validate_shape(
        db,
        "native_chunk_provenance_v1",
        &[
            ("chunk_id", "INTEGER", 0, 1),
            ("chunker_version", "TEXT", 1, 0),
            ("pre_storage_utf16", "BLOB", 1, 0),
            ("input_sha256", "TEXT", 1, 0),
            ("nul_removed", "INTEGER", 1, 0),
            ("unpaired_surrogates_replaced", "INTEGER", 1, 0),
        ],
        &[("chunks", "chunk_id", "id")],
    )
}
fn validate_vector_input_schema(db: &Connection) -> Result<()> {
    validate_shape(
        db,
        "native_vector_inputs_v1",
        &[
            ("chunk_id", "INTEGER", 1, 1),
            ("fingerprint", "TEXT", 1, 2),
            ("input_sha256", "TEXT", 1, 0),
        ],
        &[
            ("native_vectors_v1", "chunk_id", "chunk_id"),
            ("native_vectors_v1", "fingerprint", "fingerprint"),
        ],
    )
}

/// One connection belongs to one workspace. IDs from another connection never
/// authorize access. SQLCipher is required; plain SQLite is a hard failure.
pub struct SummaryInput {
    pub title: String,
    pub cached: Option<String>,
    hash: Option<String>,
    last_chunk: i64,
    pub chunks: Vec<(String, usize)>,
}

pub struct Store {
    pub(crate) db: Connection,
    plaintext_vectors: bool,
    input_owner: std::sync::Arc<()>,
    pub(crate) quiz_generations:
        std::sync::Mutex<std::collections::HashMap<i64, std::sync::Arc<()>>>,
}

fn document_scope(ids: &[i64]) -> Result<Option<String>> {
    if ids.iter().any(|id| *id <= 0) {
        return Err(Error::Invalid(
            "Document scope contains an invalid ID".into(),
        ));
    }
    // Empty preserves the original conversation contract: the entire workspace.
    // Nonempty, missing IDs must remain an empty result, never widen the scope.
    Ok(if ids.is_empty() {
        None
    } else {
        Some(serde_json::to_string(ids)?)
    })
}
fn fts_terms(query: &str) -> String {
    crate::retrieval::lexical_terms(query)
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>().join(" OR ")
}

impl Store {
    /// Connection-bound snapshot identity for other encrypted workspace modules.
    pub(crate) fn input_owner(&self) -> std::sync::Arc<()> {
        self.input_owner.clone()
    }
    /// Exact lookup for the replacement picker, not a paged library search.
    /// The final revision transaction must still repeat its collision check.
    pub fn replacement_path_owner(&self, path: &str, ticket: &Ticket) -> Result<Option<i64>> {
        ticket.check()?;
        if path.is_empty() || path.contains('\0') || path.encode_utf16().count() > 4096 {
            return Err(Error::Invalid("Invalid replacement source path".into()));
        }
        let owner = self
            .db
            .query_row(
                "SELECT id FROM documents WHERE source_path=?1",
                [path],
                |row| row.get(0),
            )
            .optional()?;
        ticket.check()?;
        Ok(owner)
    }

    /// Mark an observed missing source without retiring its stored passages.
    /// Caller supplies the private snapshot held across its failed file open.
    pub fn mark_document_missing(
        &mut self,
        expected: &DocumentRevision,
        ticket: &Ticket,
    ) -> Result<()> {
        self.with_checked_revision(expected, ticket, |tx| {
            tx.execute(
                "UPDATE documents SET missing_at=COALESCE(missing_at,unixepoch()) WHERE id=?1",
                [expected.document_id],
            )?;
            Ok(())
        })
    }

    /// A returned file is present even when its new content fails to parse.
    /// Keep the last indexed revision until the replacement has been validated.
    pub fn clear_document_missing(
        &mut self,
        expected: &DocumentRevision,
        ticket: &Ticket,
    ) -> Result<DocumentRevision> {
        self.with_checked_revision(expected, ticket, |tx| {
            tx.execute(
                "UPDATE documents SET missing_at=NULL,missing_dismissed_at=NULL WHERE id=?1",
                [expected.document_id],
            )?;
            // Bind a following refresh to this exact transaction.
            read_document_revision(tx, expected.document_id, expected.owner.clone(), ticket)
        })
    }

    pub fn dismiss_document_missing(
        &mut self,
        expected: &DocumentRevision,
        ticket: &Ticket,
    ) -> Result<()> {
        expected.require_unacknowledged_missing()?;
        self.with_checked_revision(expected, ticket, |tx| {
            tx.execute(
                "UPDATE documents SET missing_dismissed_at=unixepoch() WHERE id=?1",
                [expected.document_id],
            )?;
            Ok(())
        })
    }

    /// Delete one explicitly confirmed indexed copy. A previous item may have
    /// committed, but this item must still match its own missing revision.
    pub fn remove_missing_document(
        &mut self,
        expected: &DocumentRevision,
        ticket: &Ticket,
    ) -> Result<()> {
        expected.require_unacknowledged_missing()?;
        self.with_checked_revision(expected, ticket, |tx| {
            tx.execute("DELETE FROM documents WHERE id=?1", [expected.document_id])?;
            Ok(())
        })
    }

    fn with_checked_revision<T>(
        &mut self,
        expected: &DocumentRevision,
        ticket: &Ticket,
        update: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        ticket.check()?;
        if !std::sync::Arc::ptr_eq(&self.input_owner, &expected.owner) {
            return Err(Error::Invalid(
                "Document revision belongs to another workspace connection".into(),
            ));
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current =
            read_document_revision(&tx, expected.document_id, self.input_owner.clone(), ticket)?;
        if current.digest != expected.digest {
            return Err(Error::Invalid(
                "Document revision changed; review the current source before retrying".into(),
            ));
        }
        let updated = update(&tx)?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(updated)
    }

    /// A consistent bounded read snapshot. Call again after reopen; snapshots
    /// from another Store (even the same database path) are not transferable.
    pub fn document_revision(&self, document: i64, ticket: &Ticket) -> Result<DocumentRevision> {
        let tx = self.db.unchecked_transaction()?;
        let revision = read_document_revision(&tx, document, self.input_owner.clone(), ticket)?;
        tx.commit()?;
        ticket.check()?;
        Ok(revision)
    }

    /// Explicit replacement of one existing document. Preparation/model work
    /// stays outside this transaction. Old citations cascade exactly as in the
    /// original reindex; message text and document associations remain intact.
    /// Precommit errors roll back; revocation after commit does not undo it.
    pub fn revise_document(
        &mut self,
        expected: &DocumentRevision,
        mode: RevisionMode<'_>,
        input: RevisionInput<'_>,
        ticket: &Ticket,
    ) -> Result<RevisionOutcome> {
        ticket.check()?;
        if !std::sync::Arc::ptr_eq(&self.input_owner, &expected.owner) {
            return Err(Error::Invalid(
                "Document revision belongs to another workspace connection".into(),
            ));
        }
        if input.source_bytes.len() > 16 * 1024 * 1024 {
            return Err(Error::Invalid("Document larger than 16 MiB".into()));
        }
        let hash = hex::encode(Sha256::digest(input.source_bytes));
        let unchanged = matches!(mode, RevisionMode::Refresh)
            && expected.content_hash.as_deref() == Some(&hash);
        let chunks = if unchanged {
            None
        } else {
            let chunks = input.chunks.ok_or_else(|| {
                Error::Invalid("Changed revision requires prepared chunks".into())
            })?;
            validate_revision_chunks(input.source_bytes.len(), chunks, ticket)?;
            Some(chunks)
        };
        if let RevisionMode::ReplaceSource {
            source_path,
            title,
            mime_type,
        } = mode
            && (source_path.is_empty()
                || source_path.contains('\0')
                || source_path.encode_utf16().count() > 4096
                || title.is_empty()
                || title.contains('\0')
                || title.encode_utf16().count() > 4096
                || mime_type.is_some_and(|mime| mime.len() > 256 || mime.contains('\0')))
        {
            return Err(Error::Invalid("Invalid replacement source metadata".into()));
        }
        ticket.check()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current =
            read_document_revision(&tx, expected.document_id, self.input_owner.clone(), ticket)?;
        if current.digest != expected.digest {
            return Err(Error::Invalid(
                "Document revision changed; review the current source before retrying".into(),
            ));
        }
        let document = expected.document_id;
        if unchanged {
            tx.execute("UPDATE documents SET source_mtime=?1,missing_at=NULL,missing_dismissed_at=NULL WHERE id=?2", params![input.source_mtime,document])?;
            ticket.check()?;
            tx.commit()?;
            ticket.check()?;
            return Ok(RevisionOutcome::Unchanged {
                document_id: document,
            });
        }
        let chunks = chunks.expect("Changed revisions were validated before transaction");
        if let RevisionMode::ReplaceSource { source_path, .. } = mode {
            let collision: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM documents WHERE source_path=?1 AND id<>?2)",
                params![source_path, document],
                |r| r.get(0),
            )?;
            if collision {
                return Err(Error::Invalid(
                    "Replacement source is already imported".into(),
                ));
            }
        }
        let foreign_keys: bool = tx.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        if !foreign_keys {
            return Err(Error::Unsupported(
                "Revision retirement requires foreign keys".into(),
            ));
        }
        tx.execute_batch(PROVENANCE_SCHEMA)?;
        validate_provenance_schema(&tx)?;
        let vectors = table_exists(&tx, "native_vectors_v1")?;
        if vectors {
            validate_shape(
                &tx,
                "native_vectors_v1",
                &[
                    ("chunk_id", "INTEGER", 1, 1),
                    ("fingerprint", "TEXT", 1, 2),
                    ("content_sha256", "TEXT", 1, 0),
                    ("vector", "BLOB", 1, 0),
                ],
                &[("chunks", "chunk_id", "id")],
            )?;
        }
        if table_exists(&tx, "native_vector_inputs_v1")? {
            if !vectors {
                return Err(Error::Unsupported(
                    "Vector bindings lack their vector table".into(),
                ));
            }
            validate_vector_input_schema(&tx)?;
        }
        let retired_chunks: usize = tx.query_row(
            "SELECT count(*) FROM chunks WHERE document_id=?1",
            [document],
            |r| r.get(0),
        )?;
        let retired_citations: usize = tx.query_row("SELECT count(*) FROM citations WHERE chunk_id IN (SELECT id FROM chunks WHERE document_id=?1)", [document], |r| r.get(0))?;
        if retired_citations > 1_000_000 {
            return Err(Error::Invalid(
                "Document citation retirement exceeds budget".into(),
            ));
        }
        ticket.check()?;
        tx.execute("DELETE FROM chunks WHERE document_id=?1", [document])?;
        ticket.check()?;
        match mode {
            RevisionMode::ReplaceSource {
                source_path,
                title,
                mime_type,
            } => {
                tx.execute("UPDATE documents SET source_path=?1,title=?2,mime_type=?3,generated_text=NULL WHERE id=?4", params![source_path,title,mime_type,document])?;
            }
            RevisionMode::Refresh | RevisionMode::Reindex => {}
        }
        tx.execute("UPDATE documents SET byte_size=?1,content_hash=?2,source_mtime=?3,status='ready',chunk_count=?4,token_count=0,summary=NULL,summary_embedding=NULL,summary_embedder_identity=NULL,missing_at=NULL,missing_dismissed_at=NULL WHERE id=?5", params![input.source_bytes.len() as i64,hash,input.source_mtime,chunks.len() as i64,document])?;
        insert_revision_chunks(&tx, document, chunks, ticket)?;
        import_queue::retire(&tx, document)?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(RevisionOutcome::Reindexed {
            document_id: document,
            chunk_count: chunks.len(),
            retired_chunks,
            retired_citations,
        })
    }

    /// Versioned derived data in the encrypted database. Existing Lance files
    /// and legacy embedder identities are never rewritten or discarded.
    pub fn initialize_native_index(&self, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let tx = self.db.unchecked_transaction()?;
        tx.execute_batch(PROVENANCE_SCHEMA)?;
        validate_provenance_schema(&tx)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS native_vectors_v1 (chunk_id INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE, fingerprint TEXT NOT NULL, content_sha256 TEXT NOT NULL, vector BLOB NOT NULL, PRIMARY KEY(chunk_id,fingerprint));
            CREATE TABLE IF NOT EXISTS native_vector_inputs_v1 (chunk_id INTEGER NOT NULL, fingerprint TEXT NOT NULL, input_sha256 TEXT NOT NULL, PRIMARY KEY(chunk_id,fingerprint), FOREIGN KEY(chunk_id,fingerprint) REFERENCES native_vectors_v1(chunk_id,fingerprint) ON DELETE CASCADE);")?;
        validate_vector_input_schema(&tx)?;
        if self.plaintext_vectors {
            Self::install_plaintext_cleanup(&tx)?;
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
    pub fn embedding_input(&self, chunk: i64, ticket: &Ticket) -> Result<EmbeddingInput> {
        ticket.check()?;
        let (text, identity): (String, Option<String>) = self.db.query_row(
            "SELECT text,embedder_identity FROM chunks WHERE id=?1",
            [chunk],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if text.len() > 32 * 1024 {
            return Err(Error::Invalid(
                "Embedding input exceeds bounded conversion".into(),
            ));
        }
        let exists: bool = self.db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='native_chunk_provenance_v1')", [], |r| r.get(0))?;
        let provenance: Option<ProvenanceRow> = if exists {
            validate_provenance_schema(&self.db)?;
            self.db.query_row(
                "SELECT chunker_version,pre_storage_utf16,input_sha256,nul_removed,unpaired_surrogates_replaced
                 FROM native_chunk_provenance_v1 WHERE chunk_id=?1 AND length(pre_storage_utf16)<=?2",
                params![chunk, crate::chunking::MAX_CHUNK_UNITS * 2],
                |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)),
            ).optional()?
        } else {
            None
        };
        let (version, units, digest) =
            if let Some((version, bytes, digest, nul, unpaired)) = provenance {
                if version != crate::chunking::CHUNKER_VERSION || bytes.len() % 2 != 0 {
                    return Err(Error::Unsupported(
                        "Unknown or damaged document chunk provenance".into(),
                    ));
                }
                let units: Vec<_> = bytes
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect();
                let (stored, changes) = crate::chunking::storage_text(&units);
                if stored != text
                    || input_digest(&version, &units) != digest
                    || changes.nul_removed != nul
                    || changes.unpaired_surrogates_replaced != unpaired
                {
                    return Err(Error::Invalid(
                        "Document input provenance is damaged".into(),
                    ));
                }
                (version, units, digest)
            } else {
                if identity.as_deref() == Some(FRESH_IDENTITY) {
                    return Err(Error::Invalid(
                        "New document chunk is missing its input provenance".into(),
                    ));
                }
                let units: Vec<_> = text.encode_utf16().collect();
                let digest = input_digest(LEGACY_INPUT_VERSION, &units);
                (LEGACY_INPUT_VERSION.to_owned(), units, digest)
            };
        ticket.check()?;
        Ok(EmbeddingInput {
            owner: self.input_owner.clone(),
            chunk_id: chunk,
            version,
            units,
            digest,
            stored_text: text,
        })
    }
    pub fn document_embedding_limitation(
        &self,
        document: i64,
        ticket: &Ticket,
    ) -> Result<Option<String>> {
        ticket.check()?;
        let exists:bool=self.db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='native_chunk_provenance_v1')",[],|r|r.get(0))?;
        if !exists {
            return Ok(None);
        }
        let affected:i64=self.db.query_row("SELECT count(*) FROM native_chunk_provenance_v1 p JOIN chunks c ON c.id=p.chunk_id WHERE c.document_id=?1 AND (p.nul_removed>0 OR p.unpaired_surrogates_replaced>0)",[document],|r|r.get(0))?;
        ticket.check()?;
        Ok((affected>0).then(||format!("Imported for lexical search and source reading. {affected} passages preserve NUL or isolated UTF-16 units; embedding is unavailable until tokenizer equivalence is validated.")))
    }
    /// Full pending-set preflight before any inference or vector write. Bounded
    /// by the same 50,000-chunk preview ceiling as dense retrieval.
    pub fn preflight_pending_inputs(&self, fingerprint: &str, ticket: &Ticket) -> Result<()> {
        self.preflight_pending_count(fingerprint, ticket, || false).map(|_| ())
    }

    /// Reuse the bounded preflight for progress. A stopped scan authorizes no writes.
    /// Passages still without a vector for this model.
    pub fn pending_vector_count(&self, fingerprint: &str, ticket: &Ticket) -> Result<usize> {
        ticket.check()?;
        let count = self.db.query_row(
            "SELECT count(*) FROM chunks c LEFT JOIN native_vectors_v1 v ON v.chunk_id=c.id AND v.fingerprint=?1 WHERE v.chunk_id IS NULL",
            [fingerprint],
            |row| row.get::<_, usize>(0),
        )?;
        ticket.check()?;
        Ok(count)
    }

    pub fn preflight_pending_count(&self, fingerprint: &str, ticket: &Ticket, stopped: impl Fn() -> bool) -> Result<Option<usize>> {
        ticket.check()?;
        let mut st = self.db.prepare("SELECT c.id FROM chunks c LEFT JOIN native_vectors_v1 v ON v.chunk_id=c.id AND v.fingerprint=?1 WHERE v.chunk_id IS NULL ORDER BY c.id LIMIT 50001")?;
        let ids = st
            .query_map([fingerprint], |r| r.get::<_, i64>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if ids.len() > 50000 {
            return Err(Error::Unsupported(
                "Pending embedding preflight exceeds 50000 chunks".into(),
            ));
        }
        let total = ids.len();
        for id in ids {
            if stopped() {
                return Ok(None);
            }
            self.embedding_input(id, ticket)?.model_text()?;
        }
        ticket.check()?;
        Ok(Some(total))
    }

    pub fn pending_vectors(
        &self,
        fingerprint: &str,
        limit: usize,
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        self.pending_vectors_scoped(fingerprint, limit, &[], ticket)
    }
    pub fn pending_vectors_scoped(
        &self,
        fingerprint: &str,
        limit: usize,
        document_ids: &[i64],
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        ticket.check()?;
        let scope = document_scope(document_ids)?;
        let mut st=self.db.prepare("SELECT c.id,c.document_id,d.title,c.text,d.source_path,c.ordinal,c.page_from,c.page_to,c.heading_path,c.language,0.0 FROM chunks c JOIN documents d ON d.id=c.document_id LEFT JOIN native_vectors_v1 v ON v.chunk_id=c.id AND v.fingerprint=?1 WHERE v.chunk_id IS NULL AND (?3 IS NULL OR c.document_id IN (SELECT value FROM json_each(?3))) ORDER BY c.id LIMIT ?2")?;
        let rows = st
            .query_map(
                params![fingerprint, limit.clamp(1, 1000) as i64, scope],
                hit,
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ticket.check()?;
        Ok(rows)
    }
    pub fn put_vector(
        &mut self,
        chunk: i64,
        fingerprint: &str,
        vector: &[f32],
        ticket: &Ticket,
    ) -> Result<()> {
        let input = self.embedding_input(chunk, ticket)?;
        if input.version != LEGACY_INPUT_VERSION {
            return Err(Error::Invalid(
                "Fresh chunk vectors require an explicit embedding input snapshot".into(),
            ));
        }
        self.put_vector_for_input(&input, fingerprint, vector, ticket)
    }
    pub fn put_vector_for_input(
        &mut self,
        input: &EmbeddingInput,
        fingerprint: &str,
        vector: &[f32],
        ticket: &Ticket,
    ) -> Result<()> {
        self.put_provider_vector_for_input(input, fingerprint, vector, crate::models::EMBEDDING_DIM, ticket)
    }

    pub fn put_provider_vector_for_input(
        &mut self,
        input: &EmbeddingInput,
        fingerprint: &str,
        vector: &[f32],
        dimensions: usize,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let tx = self.db.unchecked_transaction()?;
        if !std::sync::Arc::ptr_eq(&self.input_owner, &input.owner) {
            return Err(Error::Invalid(
                "Embedding snapshot belongs to another workspace connection".into(),
            ));
        }
        let current = self.embedding_input(input.chunk_id, ticket)?;
        if current.digest != input.digest
            || current.version != input.version
            || current.stored_text != input.stored_text
        {
            return Err(Error::Invalid(
                "Embedding input changed; late vector discarded".into(),
            ));
        }
        input.model_text()?;
        let chunk = input.chunk_id;
        if fingerprint.len() != 64 || !fingerprint.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Invalid("Invalid embedding fingerprint".into()));
        }
        let mut normalized = vector.to_vec();
        crate::models::normalize(&mut normalized, dimensions)?;
        let bytes: Vec<u8> = normalized.iter().flat_map(|v| v.to_le_bytes()).collect();
        let text: String =
            tx.query_row("SELECT text FROM chunks WHERE id=?1", [chunk], |r| r.get(0))?;
        let hash = hex::encode(Sha256::digest(text.as_bytes()));
        let binding = if self.plaintext_vectors {
            tx.execute("INSERT INTO vector_file.plaintext_native_vectors(chunk_id,fingerprint,vector) VALUES(?1,?2,?3) ON CONFLICT(chunk_id,fingerprint) DO UPDATE SET vector=excluded.vector",
                params![chunk, fingerprint, bytes])?;
            Sha256::digest(&bytes).to_vec()
        } else {
            bytes
        };
        tx.execute("INSERT INTO native_vectors_v1(chunk_id,fingerprint,content_sha256,vector) VALUES(?1,?2,?3,?4) ON CONFLICT(chunk_id,fingerprint) DO UPDATE SET content_sha256=excluded.content_sha256,vector=excluded.vector",params![chunk,fingerprint,hash,binding])?;
        tx.execute("INSERT INTO native_vector_inputs_v1(chunk_id,fingerprint,input_sha256) VALUES(?1,?2,?3) ON CONFLICT(chunk_id,fingerprint) DO UPDATE SET input_sha256=excluded.input_sha256", params![chunk,fingerprint,input.digest])?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
    /// Exact bounded scan for the encrypted preview. This is not an ANN engine
    /// recommendation; Lance/Qdrant evaluation belongs to the measured rollout.
    pub fn dense(
        &self,
        query: &[f32],
        fingerprint: &str,
        limit: usize,
        ticket: &Ticket,
    ) -> Result<Vec<crate::retrieval::RankedHit>> {
        self.dense_scoped(query, fingerprint, limit, &[], ticket)
    }
    /// Restrict candidates before the bounded scan and ranking, not after top-k.
    pub fn dense_scoped(
        &self,
        query: &[f32],
        fingerprint: &str,
        limit: usize,
        document_ids: &[i64],
        ticket: &Ticket,
    ) -> Result<Vec<crate::retrieval::RankedHit>> {
        self.dense_provider_scoped(query, fingerprint, limit, document_ids, crate::models::EMBEDDING_DIM, ticket)
    }

    pub fn dense_provider_scoped(
        &self,
        query: &[f32],
        fingerprint: &str,
        limit: usize,
        document_ids: &[i64],
        dimensions: usize,
        ticket: &Ticket,
    ) -> Result<Vec<crate::retrieval::RankedHit>> {
        let hits = self.ranked_vectors(query, fingerprint, document_ids, dimensions, ticket)?;
        Ok(hits
            .into_iter()
            .take(limit.min(50))
            .map(|(_, hit)| hit)
            .collect())
    }

    pub fn dense_candidates_scoped(
        &self,
        query: &[f32],
        fingerprint: &str,
        limit: usize,
        document_ids: &[i64],
        dimensions: usize,
        ticket: &Ticket,
    ) -> Result<Vec<crate::retrieval::RankedHit>> {
        let hits = self.ranked_vectors(query, fingerprint, document_ids, dimensions, ticket)?;
        let mut counts = crate::retrieval::CandidateCounts::default();
        Ok(hits
            .into_iter()
            .filter(|(doc, _)| counts.admit(*doc))
            .take(limit.min(50))
            .map(|(_, hit)| hit)
            .collect())
    }

    fn ranked_vectors(
        &self,
        query: &[f32],
        fingerprint: &str,
        document_ids: &[i64],
        dimensions: usize,
        ticket: &Ticket,
    ) -> Result<Vec<(i64, crate::retrieval::RankedHit)>> {
        ticket.check()?;
        let scope = document_scope(document_ids)?;
        let mut query = query.to_vec();
        crate::models::normalize(&mut query, dimensions)?;
        let count: i64 = self.db.query_row(
            "SELECT count(*) FROM native_vectors_v1 v JOIN chunks c ON c.id=v.chunk_id WHERE v.fingerprint=?1 AND (?2 IS NULL OR c.document_id IN (SELECT value FROM json_each(?2)))",
            params![fingerprint, scope],
            |r| r.get(0),
        )?;
        if count > 50000 {
            return Err(Error::Unsupported(
                "Native preview exact scan is limited to 50000 chunks".into(),
            ));
        }
        let mut st=self.db.prepare("SELECT v.chunk_id,v.vector,v.content_sha256,c.text,p.input_sha256,i.input_sha256,c.embedder_identity,c.document_id FROM native_vectors_v1 v JOIN chunks c ON c.id=v.chunk_id LEFT JOIN native_chunk_provenance_v1 p ON p.chunk_id=c.id LEFT JOIN native_vector_inputs_v1 i ON i.chunk_id=v.chunk_id AND i.fingerprint=v.fingerprint WHERE v.fingerprint=?1 AND (?2 IS NULL OR c.document_id IN (SELECT value FROM json_each(?2)))")?;
        let mut rows = st.query(params![fingerprint, scope])?;
        let mut hits = Vec::new();
        while let Some(r) = rows.next()? {
            ticket.check()?;
            let chunk_id: i64 = r.get(0)?;
            let binding_bytes: Vec<u8> = r.get(1)?;
            let bytes = if self.plaintext_vectors {
                let bytes: Vec<u8> = self.db.query_row(
                    "SELECT vector FROM vector_file.plaintext_native_vectors WHERE chunk_id=?1 AND fingerprint=?2",
                    params![chunk_id, fingerprint],
                    |row| row.get(0),
                ).optional()?.ok_or(Error::Authentication)?;
                if Sha256::digest(&bytes)[..] != binding_bytes {
                    return Err(Error::Authentication);
                }
                bytes
            } else {
                binding_bytes
            };
            let hash: String = r.get(2)?;
            let text: String = r.get(3)?;
            let provenance: Option<String> = r.get(4)?;
            let binding: Option<String> = r.get(5)?;
            let identity: Option<String> = r.get(6)?;
            if provenance
                .as_ref()
                .is_some_and(|p| binding.as_ref() != Some(p))
                || (identity.as_deref() == Some(FRESH_IDENTITY) && provenance.is_none())
            {
                return Err(Error::Invalid(
                    "Derived index input provenance is missing or stale".into(),
                ));
            }
            if hash != hex::encode(Sha256::digest(text.as_bytes())) {
                return Err(Error::Invalid(
                    "Derived index is stale; reindex is required".into(),
                ));
            }
            if bytes.len() != query.len() * 4 {
                return Err(Error::Invalid("Derived index dimension mismatch".into()));
            }
            let vector = bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                .collect::<Vec<_>>();
            if vector.iter().any(|v| !v.is_finite()) {
                return Err(Error::Invalid(
                    "Derived index contains invalid values".into(),
                ));
            }
            let score = query
                .iter()
                .zip(vector)
                .map(|(a, b)| f64::from(*a) * f64::from(b))
                .sum();
            hits.push((
                r.get::<_, i64>(7)?,
                crate::retrieval::RankedHit { chunk_id, score },
            ));
        }
        hits.sort_by(|(_, a), (_, b)| {
            b.score
                .total_cmp(&a.score)
                .then(a.chunk_id.cmp(&b.chunk_id))
        });
        ticket.check()?;
        Ok(hits)
    }
    pub fn open(path: &Path, key: &[u8], create: bool) -> Result<Self> {
        Self::open_with_vector_storage(path, key, create, false)
    }

    pub fn open_with_vector_storage(path: &Path, key: &[u8], create: bool, plaintext_vectors: bool) -> Result<Self> {
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
        if create { flags |= OpenFlags::SQLITE_OPEN_CREATE; }
        let db = Self::keyed_connection(path, key, flags)?;
        if create {
            db.execute_batch(include_str!("schema.sql"))?;
        }
        if plaintext_vectors {
            Self::attach_plaintext_vectors(&db, path)?;
        }
        Ok(Self {
            db,
            plaintext_vectors,
            input_owner: std::sync::Arc::new(()),
            quiz_generations: std::sync::Mutex::new(std::collections::HashMap::new()),
        })
    }

    fn keyed_connection(path: &Path, key: &[u8], flags: OpenFlags) -> Result<Connection> {
        if key.len() != 32 {
            return Err(Error::Authentication);
        }
        let db = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        db.execute_batch("PRAGMA cipher='sqlcipher'")?;
        let key_hex = Zeroizing::new(hex::encode(key));
        let key_sql = Zeroizing::new(format!("PRAGMA key=\"x'{}'\"", key_hex.as_str()));
        db.execute_batch(&key_sql)?;
        let version: String = db.query_row("SELECT sqlite3mc_version()", [], |r| r.get(0))?;
        if version != "SQLite3 Multiple Ciphers 2.3.4" {
            return Err(Error::Unsupported(format!(
                "Pinned SQLite3mc 2.3.4 is required (found {version})"
            )));
        }
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA temp_store=MEMORY; PRAGMA cipher_memory_security=ON;")?;
        db.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        })?;
        Ok(db)
    }

    /// Check only a staged copy. No schema creation, quiz reconciliation,
    /// index creation, model selection or writes to the original database.
    pub(crate) fn verify_workspace_copy(path: &Path, key: &[u8], plaintext: bool, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let db = Self::keyed_connection(path, key, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let stop = ticket.clone();
        db.progress_handler(4096, Some(move || stop.check().is_err()));
        // A structurally healthy SQLite file can still lack the columns
        // used by native readers. Timing and pipeline metadata are optional.
        for query in [
            "SELECT id,title,source_path,mime_type,byte_size,status,chunk_count,token_count,added_at,content_hash,source_mtime,generated_text,missing_at,missing_dismissed_at,summary,pinned FROM documents LIMIT 0",
            "SELECT id,document_id,ordinal,text,context_prefix,page_from,page_to,heading_path,language FROM chunks LIMIT 0",
            "SELECT text,context_prefix FROM chunks_fts LIMIT 0",
            "SELECT id,title,active_document_ids,created_at FROM conversations LIMIT 0",
            "SELECT id,conversation_id,role,content,created_at FROM messages LIMIT 0",
            "SELECT id,message_id,chunk_id,score,span_start,span_end FROM citations LIMIT 0",
            "SELECT id,name,document_ids,question_count,status,error,language,created_at FROM quiz_decks LIMIT 0",
            "SELECT id,deck_id,ordinal,stem,options,correct_index,explanation,source_chunk_ids,theme_title FROM quiz_questions LIMIT 0",
            "SELECT id,deck_id,started_at,finished_at,score,answers FROM quiz_attempts LIMIT 0",
            "SELECT id,document_id,tag FROM document_tags LIMIT 0",
            "SELECT id,parent_id,name,created_at FROM folders LIMIT 0",
            "SELECT document_id,folder_id FROM document_folders LIMIT 0",
            "SELECT path FROM sync_folders LIMIT 0",
            "SELECT folder_path,dir FROM sync_folder_index_dirs LIMIT 0",
        ] {
            ticket.check()?;
            db.prepare(query)?;
        }
        let check: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        ticket.check()?;
        if check != "ok" { return Err(Error::Authentication); }
        if plaintext {
            let sidecar = path.with_file_name("native-vectors.sqlite");
            if !sidecar.is_file() { return Err(Error::Authentication); }
            db.execute("ATTACH DATABASE ?1 AS vector_file KEY ''",
                [sidecar.to_str().ok_or(Error::Authentication)?])?;
            let result: String = db.query_row("PRAGMA vector_file.quick_check(1)", [], |r| r.get(0))?;
            if result != "ok" { return Err(Error::Authentication); }
            if table_exists(&db, "native_vectors_v1")? {
                Self::verify_vector_references(&db)?;
            }
        }
        ticket.check()
    }

    /// The Electron embedded marker and Lance directories are not a native
    /// embedding. Two indexed existence probes suffice for the empty-index hint.
    pub fn needs_initial_index(&self) -> Result<bool> {
        let chunks: bool = self.db.query_row("SELECT EXISTS(SELECT 1 FROM chunks)", [], |r| r.get(0))?;
        if !chunks { return Ok(false); }
        if !table_exists(&self.db, "native_vectors_v1")? { return Ok(true); }
        Ok(self.db.query_row("SELECT EXISTS(SELECT 1 FROM chunks c WHERE NOT EXISTS(SELECT 1 FROM native_vectors_v1 v WHERE v.chunk_id=c.id))", [], |r| r.get(0))?)
    }

    fn attach_plaintext_vectors(db: &Connection, path: &Path) -> Result<()> {
        let sidecar = path.with_file_name("native-vectors.sqlite");
        match std::fs::symlink_metadata(&sidecar) {
            Ok(metadata) => {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if metadata.file_attributes() & 0x400 != 0 {
                        return Err(Error::Authentication);
                    }
                }
                if !metadata.file_type().is_file() {
                    return Err(Error::Authentication);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if table_exists(db, "native_vectors_v1")?
                    && db.query_row("SELECT EXISTS(SELECT 1 FROM main.native_vectors_v1)", [], |row| row.get::<_, bool>(0))?
                {
                    return Err(Error::Authentication);
                }
            }
            Err(error) => return Err(error.into()),
        }
        db.execute(
            "ATTACH DATABASE ?1 AS vector_file KEY ''",
            [sidecar.to_str().ok_or(Error::Authentication)?],
        )?;
        // SQLite uses a super-journal to commit the encrypted reference and
        // plaintext vector together. WAL does not provide that cross-file guarantee.
        for pragma in ["PRAGMA main.journal_mode=DELETE", "PRAGMA vector_file.journal_mode=DELETE"] {
            let mode: String = db.query_row(pragma, [], |row| row.get(0))?;
            if mode != "delete" {
                return Err(Error::Authentication);
            }
        }
        db.execute_batch(
            "PRAGMA main.synchronous=FULL;
             PRAGMA vector_file.synchronous=FULL;
             PRAGMA vector_file.secure_delete=ON;
             CREATE TABLE IF NOT EXISTS vector_file.plaintext_native_vectors (
                 chunk_id INTEGER NOT NULL, fingerprint TEXT NOT NULL, vector BLOB NOT NULL,
                 PRIMARY KEY(chunk_id, fingerprint)
             ) WITHOUT ROWID;",
        )?;
        if table_exists(db, "native_vectors_v1")? {
            Self::install_plaintext_cleanup(db)?;
            Self::verify_vector_references(db)?;
        }
        Ok(())
    }

    fn verify_vector_references(db: &Connection) -> Result<()> {
        let detached: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM main.native_vectors_v1 v
             LEFT JOIN vector_file.plaintext_native_vectors p USING(chunk_id, fingerprint)
             WHERE p.chunk_id IS NULL)",
            [],
            |row| row.get(0),
        )?;
        if detached {
            return Err(Error::Authentication);
        }
        Ok(())
    }

    fn install_plaintext_cleanup(db: &Connection) -> Result<()> {
        db.execute_batch(
            "CREATE TEMP TRIGGER IF NOT EXISTS cleanup_plaintext_native_vectors
             AFTER DELETE ON main.native_vectors_v1 BEGIN
                DELETE FROM plaintext_native_vectors
                WHERE chunk_id=OLD.chunk_id AND fingerprint=OLD.fingerprint;
             END;",
        )?;
        Ok(())
    }
    pub fn list(&self, ticket: &Ticket) -> Result<Vec<Document>> {
        ticket.check()?;
        let mut st = self
            .db
            .prepare("SELECT id,title,source_path,chunk_count,mime_type,byte_size,content_hash,added_at,status,missing_at,missing_dismissed_at FROM documents ORDER BY id")?;
        let rows = st
            .query_map([], |r| {
                Ok(Document {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    source_path: r.get(2)?,
                    chunk_count: r.get(3)?,
                    mime_type: r.get(4)?,
                    byte_size: r.get(5)?,
                    content_hash: r.get(6)?,
                    added_at: r.get(7)?,
                    status: r.get(8)?,
                    missing_at: r.get(9)?,
                    missing_dismissed_at: r.get(10)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ticket.check()?;
        Ok(rows)
    }
    pub fn import_text(
        &mut self,
        path: &str,
        title: &str,
        text: &str,
        ticket: &Ticket,
    ) -> Result<i64> {
        self.import_text_bytes(path, title, text.as_bytes(), ticket)
    }
    /// Persist the only generated source before any parsing/embedding. A failed
    /// later reindex leaves an encrypted, recoverable document with its source.
    pub fn create_generated_markdown(
        &mut self,
        title: &str,
        text: &str,
        ticket: &Ticket,
    ) -> Result<i64> {
        self.create_generated_text(title, text, true, ticket)
    }

    pub fn create_generated_text(
        &mut self,
        title: &str,
        text: &str,
        markdown: bool,
        ticket: &Ticket,
    ) -> Result<i64> {
        ticket.check()?;
        if title.is_empty()
            || title.contains('\0')
            || title.encode_utf16().count() > 4096
            || text.len() > 16 * 1024 * 1024
            || crate::writing::source(text).is_err()
        {
            return Err(Error::Invalid(
                "Invalid generated document title or text".into(),
            ));
        }
        let mut bytes = crate::crypto::random::<16>();
        bytes[6] = (bytes[6] & 15) | 64;
        bytes[8] = (bytes[8] & 63) | 128;
        let hex = hex::encode(bytes);
        let (extension,mime) = if markdown {("md","text/markdown")} else {("txt","text/plain")};
        let source = format!(
            "loklm-generated:{}-{}-{}-{}-{}.{extension}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        );
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO documents(title,source_path,mime_type,byte_size,status,chunk_count,content_hash,generated_text) VALUES(?1,?2,?3,?4,'pending',0,?5,?6)", params![title,source,mime,text.len() as i64,hex::encode(Sha256::digest(text.as_bytes())),text])?;
        let id = tx.last_insert_rowid();
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(id)
    }
    pub fn summary_input(&self, id: i64, ticket: &Ticket) -> Result<SummaryInput> {
        ticket.check()?;
        let (title, status, cached, hash): (String, String, Option<String>, Option<String>) =
            self.db.query_row(
                "SELECT title,status,summary,content_hash FROM documents WHERE id=?1", [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
        if status != "ready" {
            return Err(Error::Invalid("no_content: No indexed text".into()));
        }
        let mut input = SummaryInput { title, cached: cached.filter(|value| !value.trim().is_empty()), hash, last_chunk: 0, chunks: Vec::new() };
        if input.cached.is_some() {
            return Ok(input);
        }
        let mut stmt = self.db.prepare("SELECT id,text,token_count,length(CAST(text AS BLOB)) FROM chunks WHERE document_id=?1 ORDER BY ordinal,id")?;
        let mut rows = stmt.query([id])?;
        let mut total_bytes = 0usize;
        while let Some(row) = rows.next()? {
            ticket.check()?;
            total_bytes = total_bytes.saturating_add(row.get(3)?);
            if total_bytes > 32 * 1024 * 1024 || input.chunks.len() >= 50_000 {
                return Err(Error::Invalid("Document exceeds summary input limit".into()));
            }
            input.last_chunk = input.last_chunk.max(row.get(0)?);
            input.chunks.push((row.get(1)?, row.get::<_, Option<i64>>(2)?.unwrap_or(0).max(0) as usize));
        }
        if !input.chunks.iter().any(|(text, _)| !text.trim().is_empty()) {
            return Err(Error::Invalid("no_content: No indexed text".into()));
        }
        ticket.check()?;
        Ok(input)
    }

    pub fn save_summary(&mut self, id: i64, input: &SummaryInput, summary: &str, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let tx = self.db.transaction()?;
        let count = tx.execute(
            "UPDATE documents SET summary=?1,summary_embedding=NULL,summary_embedder_identity=NULL
             WHERE id=?2 AND status='ready' AND content_hash IS ?3 AND title=?4
             AND (SELECT count(*) FROM chunks WHERE document_id=?2)=?5
             AND (SELECT max(id) FROM chunks WHERE document_id=?2)=?6",
            params![summary, id, input.hash, input.title, input.chunks.len(), input.last_chunk],
        )?;
        if count != 1 {
            return Err(Error::Invalid("The document changed while its summary was generated".into()));
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }

    /// Original translation source is indexed chunk text joined by blank lines,
    /// including any original overlap. Never re-open a source path or truncate.
    pub fn translation_document_text(&self, id: i64, ticket: &Ticket) -> Result<(String, String)> {
        ticket.check()?;
        let title: String = self
            .db
            .query_row("SELECT title FROM documents WHERE id=?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::Invalid("Document not found".into()))?;
        let mut statement = self.db.prepare("SELECT text,length(CAST(text AS BLOB)) FROM chunks WHERE document_id=?1 ORDER BY ordinal")?;
        let mut rows = statement.query([id])?;
        let mut text = String::new();
        let mut units = 0usize;
        let mut count = 0usize;
        while let Some(row) = rows.next()? {
            ticket.check()?;
            let bytes: usize = row.get(1)?;
            if bytes > 800_000 || count >= 50_000 {
                return Err(Error::Invalid(
                    "Document exceeds translation input limit".into(),
                ));
            }
            let chunk: String = row.get(0)?;
            units += chunk.encode_utf16().count() + if count == 0 { 0 } else { 2 };
            if units > crate::translation::MAX_INPUT_UNITS {
                return Err(Error::Invalid(
                    "Document exceeds translation input limit".into(),
                ));
            }
            if count > 0 {
                text.push_str("\n\n");
            }
            text.push_str(&chunk);
            count += 1;
        }
        ticket.check()?;
        Ok((title, text))
    }
    /// Node-compatible UTF-8 decoding; provenance hashes original bytes, not decoded text.
    pub fn import_text_bytes(
        &mut self,
        path: &str,
        title: &str,
        bytes: &[u8],
        ticket: &Ticket,
    ) -> Result<i64> {
        ticket.check()?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(Error::Invalid("Document larger than 16 MiB".into()));
        }
        let text = String::from_utf8_lossy(bytes);
        let markdown =
            path.to_lowercase().ends_with(".md") || path.to_lowercase().ends_with(".markdown");
        let chunks = if markdown {
            crate::chunking::chunk_markdown_checked(&text, ticket)?
        } else {
            crate::chunking::chunk_pages_checked(
                &[(1, text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())],
                ticket,
            )?
        };
        ticket.check()?;
        self.import_chunks(
            path,
            title,
            if markdown {
                "text/markdown"
            } else {
                "text/plain"
            },
            bytes.len(),
            &hex::encode(Sha256::digest(bytes)),
            &chunks,
            ticket,
        )
    }
    /// Atomic parsed-source import. The source hash covers original bytes,
    /// independently of parser/chunker output. Old revisions are never replaced.
    #[allow(clippy::too_many_arguments)]
    pub fn import_chunks(
        &mut self,
        path: &str,
        title: &str,
        mime_type: &str,
        byte_size: usize,
        hash: &str,
        chunks: &[crate::chunking::DocumentChunk],
        ticket: &Ticket,
    ) -> Result<i64> {
        ticket.check()?;
        if hash.len() != 64
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || byte_size > 16 * 1024 * 1024
            || chunks.is_empty()
            || chunks.len() > 50000
            || chunks
                .iter()
                .map(|c| {
                    c.text.len()
                        + c.pre_storage_utf16.len() * 2
                        + c.heading_path
                            .as_ref()
                            .map_or(0, |h| h.iter().map(String::len).sum())
                })
                .sum::<usize>()
                > 32 * 1024 * 1024
            || chunks.iter().enumerate().any(|(i, c)| {
                c.ordinal != i
                    || c.pre_storage_utf16.is_empty()
                    || c.pre_storage_utf16.len() > crate::chunking::MAX_CHUNK_UNITS
                    || c.heading_path.as_ref().is_some_and(|h| {
                        h.iter().map(|s| s.encode_utf16().count()).sum::<usize>() > 4096
                    })
                    || crate::chunking::storage_text(&c.pre_storage_utf16)
                        != (c.text.clone(), c.storage_changes.clone())
            })
        {
            return Err(Error::Invalid(
                "Invalid parsed source or chunk budget".into(),
            ));
        }
        let existing: Option<(i64, Option<String>, bool)> = self
            .db
            .query_row(
                "SELECT id,content_hash,status='failed' AND NOT EXISTS (SELECT 1 FROM chunks WHERE document_id=documents.id) FROM documents WHERE source_path=?1",
                [path],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((id, ref old_hash, false)) = existing {
            if old_hash.as_deref() == Some(hash) {
                return Ok(id);
            }
            return Err(Error::Invalid("Source changed; previous revision and citations are preserved. Revision import is not available yet".into()));
        }
        let tx = self.db.transaction()?;
        tx.execute_batch(PROVENANCE_SCHEMA)?;
        validate_provenance_schema(&tx)?;
        let id = if let Some((id, _, true)) = existing {
            tx.execute("UPDATE documents SET mime_type=?1,byte_size=?2,status='ready',chunk_count=?3,content_hash=?4 WHERE id=?5", params![mime_type,byte_size as i64,chunks.len() as i64,hash,id])?;
            id
        } else {
            tx.execute("INSERT INTO documents(title,source_path,mime_type,byte_size,status,chunk_count,content_hash) VALUES(?1,?2,?3,?4,'ready',?5,?6)", params![title,path,mime_type,byte_size as i64,chunks.len() as i64,hash])?;
            tx.last_insert_rowid()
        };
        for c in chunks {
            ticket.check()?;
            tx.execute("INSERT INTO chunks(document_id,ordinal,text,token_count,page_from,page_to,heading_path,embedder_identity) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)", params![id,c.ordinal,c.text,(c.pre_storage_utf16.len() as f64 / 3.5).ceil() as i64,c.page_from,c.page_to,c.heading_path.as_ref().map(serde_json::to_string).transpose()?,FRESH_IDENTITY])?;
            let chunk_id = tx.last_insert_rowid();
            let units: Vec<u8> = c
                .pre_storage_utf16
                .iter()
                .flat_map(|u| u.to_le_bytes())
                .collect();
            tx.execute("INSERT INTO native_chunk_provenance_v1(chunk_id,chunker_version,pre_storage_utf16,input_sha256,nul_removed,unpaired_surrogates_replaced) VALUES(?1,?2,?3,?4,?5,?6)", params![chunk_id,crate::chunking::CHUNKER_VERSION,units,input_digest(crate::chunking::CHUNKER_VERSION,&c.pre_storage_utf16),c.storage_changes.nul_removed,c.storage_changes.unpaired_surrogates_replaced])?;
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(id)
    }
    pub fn record_failed_import(
        &mut self,
        path: &str,
        title: &str,
        mime_type: Option<&str>,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        self.db.execute(
            "INSERT INTO documents(title,source_path,mime_type,status,chunk_count)
             SELECT ?1,?2,?3,'failed',0 WHERE NOT EXISTS (SELECT 1 FROM documents WHERE source_path=?2)",
            params![title,path,mime_type],
        )?;
        ticket.check()
    }
    pub fn search(&self, query: &str, limit: usize, ticket: &Ticket) -> Result<Vec<SourceHit>> {
        self.search_scoped(query, limit, &[], ticket)
    }
    pub fn storage_details(&self, ticket: &Ticket) -> Result<(i64, i64, i64)> {
        ticket.check()?;
        let (documents, source_bytes) = self.db.query_row(
            "SELECT count(*), coalesce(sum(byte_size),0) FROM documents",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let database_bytes = self.db.query_row(
            "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
            [],
            |row| row.get(0),
        )?;
        ticket.check()?;
        Ok((documents, source_bytes, database_bytes))
    }

    pub fn stored_native_vectors(&self, ticket: &Ticket) -> Result<i64> {
        self.native_vector_storage(ticket).map(|(count, _)| count)
    }

    pub fn native_vector_storage(&self, ticket: &Ticket) -> Result<(i64, i64)> {
        ticket.check()?;
        let exists: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='native_vectors_v1')",
            [],
            |row| row.get(0),
        )?;
        let storage = if self.plaintext_vectors && exists {
            self.db.query_row(
                "SELECT count(*), coalesce(sum(length(p.vector)), 0) FROM main.native_vectors_v1 v
                 JOIN vector_file.plaintext_native_vectors p USING(chunk_id, fingerprint)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?
        } else if exists {
            self.db.query_row(
                "SELECT count(*), coalesce(sum(length(vector)), 0) FROM native_vectors_v1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?
        } else {
            (0, 0)
        };
        ticket.check()?;
        Ok(storage)
    }

    pub fn plaintext_vector_file_bytes(&self, ticket: &Ticket) -> Result<Option<i64>> {
        ticket.check()?;
        if !self.plaintext_vectors {
            return Ok(None);
        }
        let bytes = self.db.query_row(
            "SELECT page_count * page_size FROM pragma_page_count('vector_file'), pragma_page_size('vector_file')",
            [],
            |row| row.get(0),
        )?;
        ticket.check()?;
        Ok(Some(bytes))
    }

    pub fn search_library(
        &self,
        query: &str,
        added_after: Option<i64>,
        sort: LibrarySort,
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        self.search_library_filtered(query, added_after, sort, None, ticket)
    }

    pub fn search_library_filtered(
        &self,
        query: &str,
        added_after: Option<i64>,
        sort: LibrarySort,
        document_ids: Option<&[i64]>,
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        self.search_library_ordered(query, added_after, sort, document_ids, None, ticket)
    }

    pub fn search_library_ordered(
        &self,
        query: &str,
        added_after: Option<i64>,
        sort: LibrarySort,
        document_ids: Option<&[i64]>,
        filename_order: Option<&[i64]>,
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        ticket.check()?;
        if query.len() > 4096 {
            return Err(Error::Invalid("Query too long".into()));
        }
        let query = query.trim();
        if query.is_empty() {
            return Ok(vec![]);
        }
        let mut matches = std::collections::BTreeMap::new();
        let terms = fts_terms(query);
        if !terms.is_empty() {
            let mut statement = self.db.prepare(
                "SELECT c.id,c.document_id,d.title,-bm25(chunks_fts),d.added_at
                 FROM chunks_fts JOIN chunks c ON c.id=chunks_fts.rowid JOIN documents d ON d.id=c.document_id
                 WHERE chunks_fts MATCH ?1 AND d.status='ready' AND (?2 IS NULL OR d.added_at>=?2)
                 ORDER BY bm25(chunks_fts),c.id",
            )?;
            let mut rows = statement.query(params![terms, added_after])?;
            while let Some(row) = rows.next()? {
                ticket.check()?;
                let id = row.get::<_, i64>(1)?;
                if let std::collections::btree_map::Entry::Vacant(entry) = matches.entry(id) {
                    entry.insert(LibraryCandidate::new(row.get(0)?, row.get(2)?, row.get(3)?, row.get(4)?));
                }
            }
        }
        // SQLite lower() is ASCII-only. Compare literal Unicode substrings
        // in Rust and fetch a first passage only for additional title hits.
        let query = query.to_lowercase();
        let mut statement = self.db.prepare(
            "SELECT id,title,added_at FROM documents WHERE status='ready' AND (?1 IS NULL OR added_at>=?1)",
        )?;
        let mut first = self.db.prepare(
            "SELECT id FROM chunks WHERE document_id=?1 ORDER BY ordinal,id LIMIT 1",
        )?;
        let mut rows = statement.query([added_after])?;
        while let Some(row) = rows.next()? {
            ticket.check()?;
            let id = row.get::<_, i64>(0)?;
            if let std::collections::btree_map::Entry::Vacant(entry) = matches.entry(id) {
                let title = row.get::<_, String>(1)?;
                if title.to_lowercase().contains(&query)
                    && let Some(chunk) = first.query_row([id], |r| r.get(0)).optional()?
                {
                    entry.insert(LibraryCandidate::new(chunk, title, 0.0, row.get(2)?));
                }
            }
        }
        retain_library_selection(&mut matches, document_ids);
        let mut matches = matches.into_iter().collect::<Vec<_>>();
        sort_library_candidates(&mut matches, sort, &query, filename_order);
        ticket.check()?;
        matches.into_iter().take(50).map(|(_,candidate)| {
            let mut result = self.source(candidate.chunk,ticket)?;
            result.score = candidate.score;
            Ok(result)
        }).collect()
    }
    pub fn corpus_documents(
        &self, theme: &[String], documents: &[i64], ticket: &Ticket,
    ) -> Result<Vec<crate::query_router::CorpusDocument>> {
        ticket.check()?;
        let scope = document_scope(documents)?;
        let terms = fts_terms(&theme.join(" "));
        let mut results = Vec::new();
        let mut counts = std::collections::BTreeMap::new();
        if !terms.is_empty() {
            let mut statement = self.db.prepare(
                "SELECT document_id,count(*) FROM chunks_fts JOIN chunks ON chunks.id=chunks_fts.rowid
                 WHERE chunks_fts MATCH ?1 AND (?2 IS NULL OR document_id IN (SELECT value FROM json_each(?2)))
                 GROUP BY document_id",
            )?;
            let mut rows = statement.query(params![terms,scope])?;
            while let Some(row) = rows.next()? {
                ticket.check()?;
                counts.insert(row.get::<_,i64>(0)?,row.get::<_,usize>(1)?);
            }
        }
        let mut statement = self.db.prepare(
            "SELECT id,title,summary,(SELECT id FROM chunks WHERE document_id=d.id ORDER BY ordinal,id LIMIT 1)
             FROM documents d WHERE status='ready' AND (?1 IS NULL OR id IN (SELECT value FROM json_each(?1)))",
        )?;
        let mut rows = statement.query([scope])?;
        while let Some(row) = rows.next()? {
            ticket.check()?;
            let id: i64 = row.get(0)?;
            let title: String = row.get(1)?;
            let summary: Option<String> = row.get(2)?;
            let chunk_hits = counts.get(&id).copied().unwrap_or_default();
            if theme.is_empty() || chunk_hits > 0
                || {
                    let lower = title.to_lowercase();
                    let summary = summary.as_deref().unwrap_or_default().to_lowercase();
                    theme.iter().any(|token|lower.contains(token)||summary.contains(token))
                }
            {
                results.push(crate::query_router::CorpusDocument{id,title,chunk_hits,first_chunk:row.get(3)?});
            }
        }
        results.sort_by(|a,b| b.chunk_hits.cmp(&a.chunk_hits)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())).then(a.id.cmp(&b.id)));
        ticket.check()?;
        Ok(results)
    }

    pub fn pinned_documents(&self, scope: &[i64], ticket: &Ticket) -> Result<Vec<i64>> {
        ticket.check()?;
        let scope = document_scope(scope)?;
        let mut statement = self.db.prepare(
            "SELECT id FROM documents WHERE pinned=1 AND status='ready'
             AND (?1 IS NULL OR id IN (SELECT value FROM json_each(?1))) ORDER BY id",
        )?;
        let ids = statement.query_map([scope], |row|row.get(0))?.collect::<rusqlite::Result<_>>()?;
        ticket.check()?;
        Ok(ids)
    }

    /// Ask needs the best six per document before its global limit. Sort only
    /// IDs and scores so skipped matches never load full passages into Rust.
    pub fn lexical_candidates_scoped(
        &self,
        query: &str,
        limit: usize,
        document_ids: &[i64],
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        use crate::retrieval::PER_DOCUMENT;
        if limit > 0 && (document_ids.len() == 1 || limit <= PER_DOCUMENT) {
            return self.search_scoped(query, limit.min(PER_DOCUMENT), document_ids, ticket);
        }
        ticket.check()?;
        let scope = document_scope(document_ids)?;
        if query.len() > 4096 {
            return Err(Error::Invalid("Query too long".into()));
        }
        let terms = fts_terms(query);
        if terms.is_empty() || limit == 0 {
            return Ok(vec![]);
        }
        let mut statement = self.db.prepare(
            "SELECT c.id,c.document_id,-bm25(chunks_fts)
             FROM chunks_fts JOIN chunks c ON c.id=chunks_fts.rowid
             WHERE chunks_fts MATCH ?1
               AND (?2 IS NULL OR c.document_id IN (SELECT value FROM json_each(?2)))
             ORDER BY bm25(chunks_fts),c.id",
        )?;
        let mut rows = statement.query(params![terms, scope])?;
        let mut counts = crate::retrieval::CandidateCounts::default();
        let mut hits = Vec::new();
        while let Some(row) = rows.next()? {
            ticket.check()?;
            if counts.admit(row.get(1)?) {
                let mut hit = self.source(row.get(0)?, ticket)?;
                hit.score = row.get(2)?;
                hits.push(hit);
                if hits.len() == limit.min(50) {
                    break;
                }
            }
        }
        ticket.check()?;
        Ok(hits)
    }

    /// Apply the conversation's document selection before BM25's result limit.
    pub fn search_scoped(
        &self,
        query: &str,
        limit: usize,
        document_ids: &[i64],
        ticket: &Ticket,
    ) -> Result<Vec<SourceHit>> {
        ticket.check()?;
        let scope = document_scope(document_ids)?;
        if query.len() > 4096 {
            return Err(Error::Invalid("Query too long".into()));
        }
        let terms = fts_terms(query);
        if terms.is_empty() {
            return Ok(vec![]);
        }
        let mut st = self.db.prepare("SELECT c.id,c.document_id,d.title,c.text,d.source_path,c.ordinal,c.page_from,c.page_to,c.heading_path,c.language,-bm25(chunks_fts) FROM chunks_fts JOIN chunks c ON c.id=chunks_fts.rowid JOIN documents d ON d.id=c.document_id WHERE chunks_fts MATCH ?1 AND (?3 IS NULL OR c.document_id IN (SELECT value FROM json_each(?3))) ORDER BY bm25(chunks_fts),c.id LIMIT ?2")?;
        let rows = st
            .query_map(params![terms, limit.clamp(1, 50) as i64, scope], hit)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ticket.check()?;
        Ok(rows)
    }
    pub fn source(&self, id: i64, ticket: &Ticket) -> Result<SourceHit> {
        ticket.check()?;
        let result = self.db.query_row("SELECT c.id,c.document_id,d.title,c.text,d.source_path,c.ordinal,c.page_from,c.page_to,c.heading_path,c.language,0.0 FROM chunks c JOIN documents d ON d.id=c.document_id WHERE c.id=?1", [id], hit)?;
        ticket.check()?;
        Ok(result)
    }
    /// Physical PDF page numbers need not coincide with passage offsets.
    /// Include spanning chunks, and bound long pages just like document_page.
    pub fn pdf_passages(
        &self,
        document: i64,
        page: u32,
        offset: u32,
        ticket: &Ticket,
    ) -> Result<(u32, usize, Vec<SourceHit>)> {
        ticket.check()?;
        let last = self.db.query_row(
            "SELECT max(max(page_from,coalesce(page_to,page_from))) FROM chunks WHERE document_id=?1 AND page_from>0",
            [document],
            |r| r.get::<_, Option<u32>>(0),
        )?.unwrap_or(0);
        let total = self.db.query_row(
            "SELECT count(*) FROM chunks WHERE document_id=?1 AND page_from BETWEEN 1 AND ?2 AND max(page_from,coalesce(page_to,page_from))>=?2",
            params![document, page],
            |r| r.get(0),
        )?;
        let mut stmt = self.db.prepare(
            "SELECT c.id,c.document_id,d.title,c.text,d.source_path,c.ordinal,c.page_from,c.page_to,c.heading_path,c.language,0.0
             FROM chunks c JOIN documents d ON d.id=c.document_id
             WHERE c.document_id=?1 AND c.page_from BETWEEN 1 AND ?2
             AND max(c.page_from,coalesce(c.page_to,c.page_from))>=?2
             ORDER BY c.ordinal LIMIT 20 OFFSET ?3",
        )?;
        let chunks = stmt.query_map(params![document, page, offset], hit)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ticket.check()?;
        Ok((last, total, chunks))
    }

    /// Read a page in source order. The optional anchor must belong to this
    /// document; its current position selects the page containing the citation.
    pub fn document_page(
        &self,
        id: i64,
        offset: usize,
        anchor: Option<i64>,
        ticket: &Ticket,
    ) -> Result<DocumentPage> {
        ticket.check()?;
        let document = self.db.query_row(
            "SELECT id,title,source_path,chunk_count,mime_type,byte_size,content_hash,added_at,status,missing_at,missing_dismissed_at FROM documents WHERE id=?1",
            [id],
            |r| {
                Ok(Document {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    source_path: r.get(2)?,
                    chunk_count: r.get(3)?,
                    mime_type: r.get(4)?,
                    byte_size: r.get(5)?,
                    content_hash: r.get(6)?,
                    added_at: r.get(7)?,
                    status: r.get(8)?,
                    missing_at: r.get(9)?,
                    missing_dismissed_at: r.get(10)?,
                })
            },
        )?;
        let total: usize = self.db.query_row(
            "SELECT count(*) FROM chunks WHERE document_id=?1",
            [id],
            |r| r.get(0),
        )?;
        let offset = if let Some(chunk) = anchor {
            let ordinal: i64 = self.db.query_row(
                "SELECT ordinal FROM chunks WHERE id=?1 AND document_id=?2",
                params![chunk, id],
                |r| r.get(0),
            )?;
            let before: usize = self.db.query_row(
                "SELECT count(*) FROM chunks WHERE document_id=?1 AND ordinal<?2",
                params![id, ordinal],
                |r| r.get(0),
            )?;
            before / 20 * 20
        } else {
            offset
        };
        if offset > total || (offset == total && total != 0) {
            return Err(Error::Invalid("Document page is out of range".into()));
        }
        let mut st = self.db.prepare("SELECT c.id,c.document_id,d.title,c.text,d.source_path,c.ordinal,c.page_from,c.page_to,c.heading_path,c.language,0.0 FROM chunks c JOIN documents d ON d.id=c.document_id WHERE d.id=?1 ORDER BY c.ordinal LIMIT 20 OFFSET ?2")?;
        let chunks = st
            .query_map(params![id, offset as i64], hit)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ticket.check()?;
        Ok(DocumentPage {
            document,
            chunks,
            offset,
            total,
        })
    }

    /// Remove the library entry and its dependent rows atomically. Original
    /// source files are not touched. Native vectors cascade with the chunks.
    pub fn remove_document(&mut self, id: i64, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let tx = self.db.transaction()?;
        // Like the original DocumentService, repeated removal is a no-op.
        tx.execute("DELETE FROM documents WHERE id=?1", [id])?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
}
fn hit(r: &rusqlite::Row<'_>) -> rusqlite::Result<SourceHit> {
    Ok(SourceHit {
        chunk_id: r.get(0)?,
        document_id: r.get(1)?,
        title: r.get(2)?,
        text: r.get(3)?,
        source_path: r.get(4)?,
        ordinal: r.get(5)?,
        page_from: r.get(6)?,
        page_to: r.get(7)?,
        heading_path: r
            .get::<_, Option<String>>(8)?
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    8,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?
            .flatten(),
        language: r.get(9)?,
        score: r.get(10)?,
    })
}
