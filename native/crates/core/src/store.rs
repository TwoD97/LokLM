use crate::{Error, Result, session::Ticket};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use zeroize::Zeroizing;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub id: i64,
    pub title: String,
    pub source_path: String,
    pub chunk_count: i64,
    pub mime_type: Option<String>,
    pub byte_size: Option<i64>,
    pub content_hash: Option<String>,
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

type ProvenanceRow = (String, Vec<u8>, String, usize, usize);
const PROVENANCE_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS native_chunk_provenance_v1 (
    chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
    chunker_version TEXT NOT NULL, pre_storage_utf16 BLOB NOT NULL,
    input_sha256 TEXT NOT NULL, nul_removed INTEGER NOT NULL,
    unpaired_surrogates_replaced INTEGER NOT NULL);";
const FRESH_IDENTITY: &str = "pending:bundled:bge-m3:original-document-utf16-sqlite-v2";
const LEGACY_INPUT_VERSION: &str = "legacy-stored-text-v1";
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
pub struct Store {
    pub(crate) db: Connection,
    input_owner: std::sync::Arc<()>,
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

impl Store {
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
            self.db.query_row("SELECT chunker_version,pre_storage_utf16,input_sha256,nul_removed,unpaired_surrogates_replaced FROM native_chunk_provenance_v1 WHERE chunk_id=?1 AND length(pre_storage_utf16)<=4000", [chunk], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional()?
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
        for id in ids {
            self.embedding_input(id, ticket)?.model_text()?;
        }
        ticket.check()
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
        crate::models::normalize(&mut normalized, crate::models::EMBEDDING_DIM)?;
        let bytes: Vec<u8> = normalized.iter().flat_map(|v| v.to_le_bytes()).collect();
        let text: String =
            tx.query_row("SELECT text FROM chunks WHERE id=?1", [chunk], |r| r.get(0))?;
        let hash = hex::encode(Sha256::digest(text.as_bytes()));
        tx.execute("INSERT INTO native_vectors_v1(chunk_id,fingerprint,content_sha256,vector) VALUES(?1,?2,?3,?4) ON CONFLICT(chunk_id,fingerprint) DO UPDATE SET content_sha256=excluded.content_sha256,vector=excluded.vector",params![chunk,fingerprint,hash,bytes])?;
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
        ticket.check()?;
        let scope = document_scope(document_ids)?;
        let mut query = query.to_vec();
        crate::models::normalize(&mut query, crate::models::EMBEDDING_DIM)?;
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
        let mut st=self.db.prepare("SELECT v.chunk_id,v.vector,v.content_sha256,c.text,p.input_sha256,i.input_sha256,c.embedder_identity FROM native_vectors_v1 v JOIN chunks c ON c.id=v.chunk_id LEFT JOIN native_chunk_provenance_v1 p ON p.chunk_id=c.id LEFT JOIN native_vector_inputs_v1 i ON i.chunk_id=v.chunk_id AND i.fingerprint=v.fingerprint WHERE v.fingerprint=?1 AND (?2 IS NULL OR c.document_id IN (SELECT value FROM json_each(?2)))")?;
        let mut rows = st.query(params![fingerprint, scope])?;
        let mut hits = Vec::new();
        while let Some(r) = rows.next()? {
            ticket.check()?;
            let bytes: Vec<u8> = r.get(1)?;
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
            hits.push(crate::retrieval::RankedHit {
                chunk_id: r.get(0)?,
                score,
            });
        }
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then(a.chunk_id.cmp(&b.chunk_id))
        });
        hits.truncate(limit.min(50));
        ticket.check()?;
        Ok(hits)
    }
    pub fn open(path: &Path, key: &[u8], create: bool) -> Result<Self> {
        if key.len() != 32 {
            return Err(Error::Authentication);
        }
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let db = Connection::open_with_flags(path, flags)?;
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
        if create {
            db.execute_batch(include_str!("schema.sql"))?;
        }
        Ok(Self {
            db,
            input_owner: std::sync::Arc::new(()),
        })
    }
    pub fn list(&self, ticket: &Ticket) -> Result<Vec<Document>> {
        ticket.check()?;
        let mut st = self
            .db
            .prepare("SELECT id,title,source_path,chunk_count,mime_type,byte_size,content_hash FROM documents ORDER BY id")?;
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
                    || c.pre_storage_utf16.len() > 2000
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
        let existing: Option<(i64, Option<String>)> = self
            .db
            .query_row(
                "SELECT id,content_hash FROM documents WHERE source_path=?1",
                [path],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((id, old_hash)) = existing {
            if old_hash.as_deref() == Some(hash) {
                return Ok(id);
            }
            return Err(Error::Invalid("Source changed; previous revision and citations are preserved. Revision import is not available yet".into()));
        }
        let tx = self.db.transaction()?;
        tx.execute_batch(PROVENANCE_SCHEMA)?;
        validate_provenance_schema(&tx)?;
        tx.execute("INSERT INTO documents(title,source_path,mime_type,byte_size,status,chunk_count,content_hash) VALUES(?1,?2,?3,?4,'ready',?5,?6)", params![title,path,mime_type,byte_size as i64,chunks.len() as i64,hash])?;
        let id = tx.last_insert_rowid();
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
    pub fn search(&self, query: &str, limit: usize, ticket: &Ticket) -> Result<Vec<SourceHit>> {
        self.search_scoped(query, limit, &[], ticket)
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
        let terms = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() > 1)
            .take(64)
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(" OR ");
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
            "SELECT id,title,source_path,chunk_count,mime_type,byte_size,content_hash FROM documents WHERE id=?1",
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
