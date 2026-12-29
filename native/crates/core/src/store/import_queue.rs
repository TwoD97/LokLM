//! Only selected source bytes enter this encrypted queue. Never reopen paths
//! from a restored database. A document and its source commit together, and
//! the revision transaction retires the source only when passages are durable.
use super::*;

pub struct PendingImport {
    pub revision: DocumentRevision,
    pub bytes: Zeroizing<Vec<u8>>,
}

fn validate(db: &Connection) -> Result<()> {
    validate_shape(
        db,
        "native_imports_v1",
        &[("document_id", "INTEGER", 0, 1), ("source", "BLOB", 1, 0)],
        &[("documents", "document_id", "id")],
    )
}

pub(super) fn retire(db: &Connection, document: i64) -> Result<()> {
    if table_exists(db, "native_imports_v1")? {
        validate(db)?;
        db.execute(
            "DELETE FROM native_imports_v1 WHERE document_id=?1",
            [document],
        )?;
    }
    Ok(())
}

impl Store {
    pub fn enqueue_import(
        &mut self,
        path: &str,
        title: &str,
        mime: &str,
        bytes: &[u8],
        mtime: Option<i64>,
        ticket: &Ticket,
    ) -> Result<i64> {
        ticket.check()?;
        if bytes.len() > 16 * 1024 * 1024 || path.is_empty() || title.is_empty() {
            return Err(Error::Invalid("Invalid import source".into()));
        }
        let hash = hex::encode(Sha256::digest(bytes));
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<(i64, Option<String>, bool)> = tx.query_row(
            "SELECT id,content_hash,status='failed' AND NOT EXISTS (SELECT 1 FROM chunks WHERE document_id=documents.id)
             FROM documents WHERE source_path=?1", [path], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional()?;
        let id = match existing {
            Some((id,old,false)) if old.as_deref()==Some(&hash) => return Ok(id),
            Some((_,_,false)) => return Err(Error::Invalid("Source changed; previous revision and citations are preserved. Revision import is not available yet".into())),
            Some((id,_,true)) => {
                tx.execute("UPDATE documents SET status='pending',mime_type=?1,byte_size=?2,content_hash=?3,source_mtime=?4 WHERE id=?5",
                    params![mime,bytes.len(),hash,mtime,id])?;
                id
            }
            None => {
                tx.execute("INSERT INTO documents(title,source_path,mime_type,byte_size,status,chunk_count,content_hash,source_mtime)
                    VALUES(?1,?2,?3,?4,'pending',0,?5,?6)",params![title,path,mime,bytes.len(),hash,mtime])?;
                tx.last_insert_rowid()
            }
        };
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS native_imports_v1 (
            document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
            source BLOB NOT NULL CHECK(length(source)<=16777216))",
        )?;
        validate(&tx)?;
        tx.execute(
            "INSERT INTO native_imports_v1 VALUES(?1,?2)",
            params![id, bytes],
        )?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(id)
    }

    pub fn pending_import_count(&self, ticket: &Ticket) -> Result<usize> {
        ticket.check()?;
        if !table_exists(&self.db, "native_imports_v1")? {
            return Ok(0);
        }
        validate(&self.db)?;
        Ok(self
            .db
            .query_row("SELECT count(*) FROM native_imports_v1", [], |row| {
                row.get(0)
            })?)
    }

    pub fn next_import(&self, ticket: &Ticket) -> Result<Option<PendingImport>> {
        if self.pending_import_count(ticket)? == 0 {
            return Ok(None);
        }
        let (id,bytes) = self.db.query_row(
            "SELECT document_id,source FROM native_imports_v1 JOIN documents ON documents.id=document_id
             WHERE status='pending' AND chunk_count=0 AND generated_text IS NULL AND length(source)<=16777216
             AND NOT EXISTS (SELECT 1 FROM chunks c WHERE c.document_id=documents.id)
             ORDER BY document_id LIMIT 1", [], |row| Ok((row.get(0)?,Zeroizing::new(row.get::<_,Vec<u8>>(1)?))))?;
        let revision = self.document_revision(id, ticket)?;
        if revision.content_hash() != Some(&hex::encode(Sha256::digest(&bytes))) {
            return Err(Error::Invalid("Pending import content changed".into()));
        }
        Ok(Some(PendingImport { revision, bytes }))
    }

    pub fn fail_import(&mut self, expected: &DocumentRevision, ticket: &Ticket) -> Result<()> {
        self.with_checked_revision(expected,ticket,|tx|{
            tx.execute("UPDATE documents SET status='failed' WHERE id=?1 AND status='pending' AND chunk_count=0",
                [expected.document_id()])?;
            retire(tx, expected.document_id())
        })
    }
}
