#![cfg(feature = "storage")]
//! Synthetic SQLite storage contracts only. No parser/model/filesystem source import.
use loklm_core::{
    Error,
    chunking::{DocumentChunk, chunk_pages},
    models::EMBEDDING_DIM,
    session::Sessions,
    store::{RevisionInput, RevisionMode, RevisionOutcome, Store},
};
use rusqlite::{Connection, params};
use std::path::Path;

const KEY: [u8; 32] = [83; 32];
fn raw(path: &Path) -> Connection {
    let db = Connection::open(path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\"; PRAGMA foreign_keys=ON;",
        hex::encode(KEY)
    ))
    .unwrap();
    db
}
fn fixture() -> (tempfile::TempDir, Sessions, Store, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let store = Store::open(&dir.path().join("meta.db"), &KEY, true).unwrap();
    let db = raw(&dir.path().join("meta.db"));
    (dir, sessions, store, db)
}
fn chunks(text: &str) -> Vec<DocumentChunk> {
    chunk_pages(&[(1, text.to_owned())])
}
fn input<'a>(bytes: &'a [u8], chunks: &'a [DocumentChunk]) -> RevisionInput<'a> {
    RevisionInput {
        source_bytes: bytes,
        chunks: Some(chunks),
        source_mtime: Some(2000),
    }
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn ids(db: &Connection, document: i64) -> Vec<i64> {
    db.prepare("SELECT id FROM chunks WHERE document_id=?1 ORDER BY ordinal")
        .unwrap()
        .query_map([document], |r| r.get(0))
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap()
}
fn vector() -> Vec<f32> {
    let mut v = vec![0.; EMBEDDING_DIM];
    v[0] = 1.;
    v
}

#[test]
fn missing_source_preserves_index_citations_and_first_timestamp_after_reopen() {
    let (dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("missing.txt", "Retained", "Still readable", &ticket)
        .unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let old_ids = ids(&db, doc);
    let fp = "c".repeat(64);
    store
        .put_vector_for_input(
            &store.embedding_input(old_ids[0], &ticket).unwrap(),
            &fp,
            &vector(),
            &ticket,
        )
        .unwrap();
    db.execute_batch("INSERT INTO conversations(id,title) VALUES(1,'Keep'); INSERT INTO messages(id,conversation_id,role,content) VALUES(1,1,'assistant','Keep answer')").unwrap();
    db.execute(
        "INSERT INTO citations(message_id,chunk_id) VALUES(1,?1)",
        [old_ids[0]],
    )
    .unwrap();
    db.execute(
        "UPDATE documents SET summary='Keep summary',missing_dismissed_at=4 WHERE id=?1",
        [doc],
    )
    .unwrap();
    let original = store.document_revision(doc, &ticket).unwrap();
    assert_eq!(original.missing_at(), None);
    store.mark_document_missing(&original, &ticket).unwrap();
    let marked = store.document_revision(doc, &ticket).unwrap();
    assert!(
        marked
            .missing_at()
            .is_some_and(|timestamp| timestamp > 1_000_000_000 && timestamp < 100_000_000_000)
    );
    assert_eq!(marked.missing_dismissed_at(), Some(4));
    assert_ne!(original.digest(), marked.digest());
    assert!(store.mark_document_missing(&original, &ticket).is_err());
    db.execute("UPDATE documents SET missing_at=5 WHERE id=?1", [doc])
        .unwrap();
    let first = store.document_revision(doc, &ticket).unwrap();
    store.mark_document_missing(&first, &ticket).unwrap();
    assert_eq!(
        store.document_revision(doc, &ticket).unwrap().missing_at(),
        Some(5)
    );
    assert_eq!(ids(&db, doc), old_ids);
    assert_eq!(count(&db, "citations"), 1);
    assert_eq!(count(&db, "native_vectors_v1"), 1);
    assert_eq!(count(&db, "native_vector_inputs_v1"), 1);
    assert_eq!(store.search("readable", 10, &ticket).unwrap().len(), 1);
    assert_eq!(
        db.query_row("SELECT summary FROM documents WHERE id=?1", [doc], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "Keep summary"
    );
    drop(store);
    let reopened = Store::open(&dir.path().join("meta.db"), &KEY, false).unwrap();
    let after = reopened.document_revision(doc, &ticket).unwrap();
    assert_eq!(after.missing_at(), Some(5));
    assert_eq!(after.missing_dismissed_at(), Some(4));
    assert_eq!(after.content_hash(), original.content_hash());
    assert_eq!(
        reopened
            .document_page(doc, 0, None, &ticket)
            .unwrap()
            .chunks[0]
            .text,
        "Still readable"
    );
}

#[test]
fn missing_source_rejects_foreign_stale_cancelled_and_revoked_snapshots() {
    let (dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("source.txt", "Title", "Original", &ticket)
        .unwrap();
    let original = store.document_revision(doc, &ticket).unwrap();
    let mut reopened = Store::open(&dir.path().join("meta.db"), &KEY, false).unwrap();
    assert!(reopened.mark_document_missing(&original, &ticket).is_err());
    db.execute("UPDATE documents SET title='Changed' WHERE id=?1", [doc])
        .unwrap();
    assert!(store.mark_document_missing(&original, &ticket).is_err());
    let current = store.document_revision(doc, &ticket).unwrap();
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(matches!(
        store.mark_document_missing(&current, &cancelled),
        Err(Error::Revoked)
    ));
    sessions.revoke();
    assert!(matches!(
        store.mark_document_missing(&current, &ticket),
        Err(Error::Revoked)
    ));
    assert_eq!(
        db.query_row("SELECT missing_at FROM documents WHERE id=?1", [doc], |r| r
            .get::<_, Option<i64>>(0))
            .unwrap(),
        None
    );
    assert_eq!(count(&db, "chunks"), 1);
}

#[test]
fn replacement_collision_preflight_is_exact_and_does_not_mutate_storage() {
    let (_dir, sessions, store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    // Beyond the ordinary library page: lookup must not scan a truncated UI list.
    db.execute_batch("WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<600) INSERT INTO documents(title,source_path) SELECT 'Document '||x,'source-'||x||'.txt' FROM n").unwrap();
    let owner = db
        .query_row(
            "SELECT id FROM documents WHERE source_path='source-600.txt'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap();
    assert_eq!(
        store
            .replacement_path_owner("source-600.txt", &ticket)
            .unwrap(),
        Some(owner)
    );
    assert_eq!(
        store
            .replacement_path_owner("source-60.txt.extra", &ticket)
            .unwrap(),
        None
    );
    for path in ["".to_owned(), "bad\0path".to_owned(), "x".repeat(4097)] {
        assert!(store.replacement_path_owner(&path, &ticket).is_err());
    }
    ticket.cancel();
    assert!(matches!(
        store.replacement_path_owner("source-600.txt", &ticket),
        Err(Error::Revoked)
    ));
    assert_eq!(count(&db, "documents"), 600);
    assert_eq!(count(&db, "chunks"), 0);
}

#[test]
fn changed_refresh_retires_citations_fts_vectors_and_preserves_document_organization() {
    let (dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text(
            "source.txt",
            "Original title",
            "Retiredword Berlin",
            &ticket,
        )
        .unwrap();
    let other = store
        .import_text("other.txt", "Other", "Retainedword London", &ticket)
        .unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let old_chunk = ids(&db, doc)[0];
    let other_chunk = ids(&db, other)[0];
    let late_input = store.embedding_input(old_chunk, &ticket).unwrap();
    let fp = "a".repeat(64);
    store
        .put_vector_for_input(&late_input, &fp, &vector(), &ticket)
        .unwrap();
    store
        .put_vector_for_input(
            &store.embedding_input(other_chunk, &ticket).unwrap(),
            &fp,
            &vector(),
            &ticket,
        )
        .unwrap();
    db.execute("UPDATE documents SET added_at=123,pinned=1,source_mtime=1000,summary='Old summary',summary_embedding=x'0102',summary_embedder_identity='old-model',token_count=99,missing_at=456,missing_dismissed_at=457 WHERE id=?1", [doc]).unwrap();
    db.execute(
        "INSERT INTO document_tags(document_id,tag) VALUES(?1,'retained-tag')",
        [doc],
    )
    .unwrap();
    db.execute_batch("INSERT INTO folders(id,name) VALUES(1,'Retained folder')")
        .unwrap();
    db.execute(
        "INSERT INTO document_folders(document_id,folder_id) VALUES(?1,1)",
        [doc],
    )
    .unwrap();
    db.execute(
        "INSERT INTO conversations(id,title,active_document_ids) VALUES(1,'Saved chat',?1)",
        [format!("[{doc}]")],
    )
    .unwrap();
    db.execute_batch("INSERT INTO messages(id,conversation_id,role,content) VALUES(1,1,'assistant','Saved answer still exists')").unwrap();
    db.execute(
        "INSERT INTO citations(message_id,chunk_id,score) VALUES(1,?1,0.75)",
        [old_chunk],
    )
    .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    assert_eq!(expected.document_id(), doc);
    assert_eq!(expected.title(), "Original title");
    assert_eq!(expected.mime_type(), Some("text/plain"));
    assert_eq!(expected.source_mtime(), Some(1000));
    let prepared = chunks("Freshword Hamburg");
    let result = store
        .revise_document(
            &expected,
            RevisionMode::Refresh,
            input(b"Freshword Hamburg", &prepared),
            &ticket,
        )
        .unwrap();
    assert_eq!(
        result,
        RevisionOutcome::Reindexed {
            document_id: doc,
            chunk_count: 1,
            retired_chunks: 1,
            retired_citations: 1
        }
    );
    let fresh = ids(&db, doc)[0];
    assert!(fresh > other_chunk && fresh != old_chunk);
    assert!(store.source(old_chunk, &ticket).is_err());
    assert!(store.search("Retiredword", 10, &ticket).unwrap().is_empty());
    assert_eq!(
        store.search("Freshword", 10, &ticket).unwrap()[0].document_id,
        doc
    );
    assert_eq!(
        store
            .dense(&vector(), &fp, 10, &ticket)
            .unwrap()
            .iter()
            .map(|hit| hit.chunk_id)
            .collect::<Vec<_>>(),
        vec![other_chunk]
    );
    assert!(
        store
            .put_vector_for_input(&late_input, &fp, &vector(), &ticket)
            .is_err()
    );
    assert_eq!(count(&db, "native_vectors_v1"), 1);
    assert_eq!(count(&db, "native_vector_inputs_v1"), 1);
    assert_eq!(count(&db, "native_chunk_provenance_v1"), 2);
    assert_eq!(count(&db, "citations"), 0);
    assert_eq!(count(&db, "messages"), 1);
    assert_eq!(count(&db, "document_tags"), 1);
    assert_eq!(count(&db, "document_folders"), 1);
    type PreservedDocumentState = (
        String,
        String,
        i64,
        i64,
        i64,
        Option<String>,
        Option<Vec<u8>>,
        Option<String>,
        Option<i64>,
        Option<i64>,
    );
    let preserved: PreservedDocumentState = db.query_row("SELECT title,source_path,added_at,pinned,token_count,summary,summary_embedding,summary_embedder_identity,missing_at,missing_dismissed_at FROM documents WHERE id=?1", [doc], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?,r.get(9)?))).unwrap();
    assert_eq!(
        preserved,
        (
            "Original title".into(),
            "source.txt".into(),
            123,
            1,
            0,
            None,
            None,
            None,
            None,
            None
        )
    );
    assert_eq!(
        db.query_row(
            "SELECT active_document_ids FROM conversations WHERE id=1",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        format!("[{doc}]")
    );
    assert_eq!(
        store
            .pending_vectors_scoped(&fp, 10, &[doc], &ticket)
            .unwrap()
            .len(),
        1
    );
    drop(db);
    drop(store);
    assert_ne!(
        &std::fs::read(dir.path().join("meta.db")).unwrap()[..16],
        b"SQLite format 3\0"
    );
    let mut reopened = Store::open(&dir.path().join("meta.db"), &KEY, false).unwrap();
    assert_eq!(
        reopened.source(fresh, &ticket).unwrap().text,
        "Freshword Hamburg"
    );
    assert!(
        reopened
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"Freshword Hamburg", &prepared),
                &ticket
            )
            .is_err()
    );
    assert_eq!(reopened.list(&ticket).unwrap().len(), 2);
}

#[test]
fn unchanged_refresh_needs_no_parser_and_preserves_chunks_summary_and_vectors() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("source.txt", "Title", "Same bytes", &ticket)
        .unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let chunk = ids(&db, doc)[0];
    let fp = "b".repeat(64);
    store
        .put_vector_for_input(
            &store.embedding_input(chunk, &ticket).unwrap(),
            &fp,
            &vector(),
            &ticket,
        )
        .unwrap();
    db.execute("UPDATE documents SET summary='Keep summary',token_count=77,source_mtime=1000,missing_at=5,missing_dismissed_at=6 WHERE id=?1", [doc]).unwrap();
    db.execute_batch("INSERT INTO conversations(id,title) VALUES(1,'Chat'); INSERT INTO messages(id,conversation_id,role,content) VALUES(1,1,'assistant','Answer')").unwrap();
    db.execute(
        "INSERT INTO citations(message_id,chunk_id) VALUES(1,?1)",
        [chunk],
    )
    .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    assert_eq!(
        store
            .revise_document(
                &expected,
                RevisionMode::Refresh,
                RevisionInput {
                    source_bytes: b"Same bytes",
                    chunks: None,
                    source_mtime: Some(2000)
                },
                &ticket
            )
            .unwrap(),
        RevisionOutcome::Unchanged { document_id: doc }
    );
    assert_eq!(ids(&db, doc), vec![chunk]);
    assert_eq!(count(&db, "citations"), 1);
    assert_eq!(count(&db, "native_vectors_v1"), 1);
    assert_eq!(db.query_row("SELECT summary,token_count,source_mtime,missing_at,missing_dismissed_at FROM documents WHERE id=?1", [doc], |r| Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,Option<i64>>(3)?,r.get::<_,Option<i64>>(4)?))).unwrap(), ("Keep summary".into(),77,2000,None,None));
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Refresh,
                RevisionInput {
                    source_bytes: b"Same bytes",
                    chunks: None,
                    source_mtime: Some(3000)
                },
                &ticket
            )
            .is_err()
    );
    let current = store.document_revision(doc, &ticket).unwrap();
    for mode in [RevisionMode::Refresh, RevisionMode::Reindex] {
        assert!(
            store
                .revise_document(
                    &current,
                    mode,
                    RevisionInput {
                        source_bytes: b"Different",
                        chunks: None,
                        source_mtime: None
                    },
                    &ticket
                )
                .is_err()
        );
    }
    assert_eq!(ids(&db, doc), vec![chunk]);
}

#[test]
fn same_bytes_forced_reindex_has_new_chunk_ids_and_invalidates_old_revision() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let bytes = b"First section. Second section.";
    let doc = store
        .import_text_bytes("source.txt", "Title", bytes, &ticket)
        .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    let old_ids = ids(&db, doc);
    let prepared = chunk_pages(&[(1, "First section.".into()), (2, "Second section.".into())]);
    store
        .revise_document(
            &expected,
            RevisionMode::Reindex,
            input(bytes, &prepared),
            &ticket,
        )
        .unwrap();
    let current = store.document_revision(doc, &ticket).unwrap();
    assert_eq!(expected.content_hash(), current.content_hash());
    assert_ne!(expected.digest(), current.digest());
    let new_ids = ids(&db, doc);
    assert_eq!(new_ids.len(), 2);
    assert!(new_ids.iter().all(|id| !old_ids.contains(id)));
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(bytes, &prepared),
                &ticket
            )
            .is_err()
    );
    // Ordinary import's existing idempotency/refusal contract remains separate.
    assert_eq!(
        store
            .import_text_bytes("source.txt", "Ignored", bytes, &ticket)
            .unwrap(),
        doc
    );
    assert!(
        store
            .import_text("source.txt", "Changed", "Changed bytes", &ticket)
            .is_err()
    );
    assert_eq!(ids(&db, doc), new_ids);
}

#[test]
fn replace_source_collision_is_atomic_and_success_clears_generated_text() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("old.txt", "Old", "Original source", &ticket)
        .unwrap();
    store
        .import_text("taken.txt", "Taken", "Other source", &ticket)
        .unwrap();
    db.execute(
        "UPDATE documents SET generated_text='Explicit generated body' WHERE id=?1",
        [doc],
    )
    .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    assert_eq!(expected.generated_text(), Some("Explicit generated body"));
    let prepared = chunks("Replacement source");
    let before = ids(&db, doc);
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::ReplaceSource {
                    source_path: "taken.txt",
                    title: "Conflict",
                    mime_type: Some("text/plain")
                },
                input(b"Replacement source", &prepared),
                &ticket
            )
            .is_err()
    );
    assert_eq!(ids(&db, doc), before);
    assert_eq!(
        store.document_revision(doc, &ticket).unwrap().digest(),
        expected.digest()
    );
    let mut malformed = prepared.clone();
    malformed[0].ordinal = 5;
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::ReplaceSource {
                    source_path: "new.md",
                    title: "New",
                    mime_type: Some("text/markdown")
                },
                input(b"Replacement source", &malformed),
                &ticket
            )
            .is_err()
    );
    store
        .revise_document(
            &expected,
            RevisionMode::ReplaceSource {
                source_path: "new.md",
                title: "New",
                mime_type: Some("text/markdown"),
            },
            input(b"Replacement source", &prepared),
            &ticket,
        )
        .unwrap();
    let after = store.document_revision(doc, &ticket).unwrap();
    assert_eq!(after.source_path(), "new.md");
    assert_eq!(after.title(), "New");
    assert_eq!(after.mime_type(), Some("text/markdown"));
    assert_eq!(after.generated_text(), None);
    assert_eq!(store.list(&ticket).unwrap().len(), 2);
}

#[test]
fn foreign_stale_content_provenance_and_generated_snapshots_are_rejected() {
    let (dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("same.txt", "Title", "Original source", &ticket)
        .unwrap();
    let prepared = chunks("New source");
    let expected = store.document_revision(doc, &ticket).unwrap();
    let mut other = Store::open(&dir.path().join("other.db"), &KEY, true).unwrap();
    other
        .import_text("same.txt", "Title", "Original source", &ticket)
        .unwrap();
    assert!(
        other
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"New source", &prepared),
                &ticket
            )
            .is_err()
    );
    let chunk = ids(&db, doc)[0];
    db.execute(
        "UPDATE chunks SET text='Concurrent edit' WHERE id=?1",
        [chunk],
    )
    .unwrap();
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"New source", &prepared),
                &ticket
            )
            .is_err()
    );
    let expected = store.document_revision(doc, &ticket).unwrap();
    db.execute(
        "UPDATE native_chunk_provenance_v1 SET pre_storage_utf16=x'4100' WHERE chunk_id=?1",
        [chunk],
    )
    .unwrap();
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"New source", &prepared),
                &ticket
            )
            .is_err()
    );
    let expected = store.document_revision(doc, &ticket).unwrap();
    db.execute(
        "UPDATE documents SET generated_text='Changed generated source' WHERE id=?1",
        [doc],
    )
    .unwrap();
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"New source", &prepared),
                &ticket
            )
            .is_err()
    );
    assert_eq!(ids(&db, doc), vec![chunk]);
}

#[test]
fn insertion_failure_rolls_back_old_chunk_citation_fts_and_vector_retirement() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("source.txt", "Title", "Retainedword", &ticket)
        .unwrap();
    let chunk = ids(&db, doc)[0];
    store.initialize_native_index(&ticket).unwrap();
    let fp = "c".repeat(64);
    store
        .put_vector_for_input(
            &store.embedding_input(chunk, &ticket).unwrap(),
            &fp,
            &vector(),
            &ticket,
        )
        .unwrap();
    db.execute_batch("INSERT INTO conversations(id,title) VALUES(1,'Chat'); INSERT INTO messages(id,conversation_id,role,content) VALUES(1,1,'assistant','Answer')").unwrap();
    db.execute(
        "INSERT INTO citations(message_id,chunk_id) VALUES(1,?1)",
        [chunk],
    )
    .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    db.execute_batch("CREATE TRIGGER fail_revision BEFORE INSERT ON chunks WHEN NEW.text='Rejectword' BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;").unwrap();
    let prepared = chunk_pages(&[
        (1, "Inserted then rolled back".into()),
        (2, "Rejectword".into()),
    ]);
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"New raw source", &prepared),
                &ticket
            )
            .is_err()
    );
    assert_eq!(
        store.document_revision(doc, &ticket).unwrap().digest(),
        expected.digest()
    );
    assert_eq!(ids(&db, doc), vec![chunk]);
    assert_eq!(count(&db, "citations"), 1);
    assert_eq!(count(&db, "native_vectors_v1"), 1);
    assert_eq!(count(&db, "native_vector_inputs_v1"), 1);
    assert_eq!(store.search("Retainedword", 5, &ticket).unwrap().len(), 1);
    assert!(store.search("Inserted", 5, &ticket).unwrap().is_empty());
}

#[test]
fn legacy_unrelated_rows_are_unchanged_and_unsupported_units_remain_lexical_only() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    db.execute_batch("INSERT INTO documents(id,title,source_path,status,chunk_count) VALUES(1,'Legacy','legacy.txt','ready',1); INSERT INTO chunks(id,document_id,ordinal,text,token_count,page_from,page_to) VALUES(1,1,0,'Legacyword',99,7,7)").unwrap();
    let doc = store
        .import_text("fresh.txt", "Fresh", "Original text", &ticket)
        .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    let prepared = chunks("Nul\0word");
    store
        .revise_document(
            &expected,
            RevisionMode::Reindex,
            input(b"Nul\0word", &prepared),
            &ticket,
        )
        .unwrap();
    let fresh = ids(&db, doc)[0];
    assert!(
        store
            .embedding_input(fresh, &ticket)
            .unwrap()
            .model_text()
            .is_err()
    );
    assert_eq!(store.source(fresh, &ticket).unwrap().text, "Nulword");
    assert!(
        store
            .document_embedding_limitation(doc, &ticket)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        store.embedding_input(1, &ticket).unwrap().version(),
        "legacy-stored-text-v1"
    );
    assert_eq!(
        db.query_row(
            "SELECT token_count,page_from,page_to FROM chunks WHERE id=1",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?
            ))
        )
        .unwrap(),
        (99, 7, 7)
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM native_chunk_provenance_v1 WHERE chunk_id=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn explicitly_selected_legacy_document_can_be_revised_without_backfilling_other_rows() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    db.execute_batch("INSERT INTO documents(id,title,source_path,status,chunk_count) VALUES(1,'Selected','selected.txt','ready',1),(2,'Untouched','untouched.txt','ready',1); INSERT INTO chunks(id,document_id,ordinal,text,token_count) VALUES(1,1,0,'Old selected text',91),(2,2,0,'Untouched legacy text',92)").unwrap();
    let expected = store.document_revision(1, &ticket).unwrap();
    assert_eq!(expected.content_hash(), None);
    let prepared = chunks("New selected text");
    store
        .revise_document(
            &expected,
            RevisionMode::Reindex,
            input(b"New selected text", &prepared),
            &ticket,
        )
        .unwrap();
    assert_eq!(count(&db, "native_chunk_provenance_v1"), 1);
    assert_eq!(
        store.embedding_input(2, &ticket).unwrap().version(),
        "legacy-stored-text-v1"
    );
    assert_eq!(
        db.query_row("SELECT token_count FROM chunks WHERE id=2", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        92
    );
    assert!(ids(&db, 1)[0] > 2);
}

#[test]
fn malformed_native_cascade_schema_and_metadata_budget_refuse_before_retirement() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("source.txt", "Title", "Original text", &ticket)
        .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    let prepared = chunks("New text");
    db.execute_batch("CREATE TABLE native_vectors_v1(chunk_id INTEGER NOT NULL,fingerprint TEXT NOT NULL,content_sha256 TEXT NOT NULL,vector BLOB NOT NULL,PRIMARY KEY(chunk_id,fingerprint));").unwrap();
    assert!(
        store
            .revise_document(
                &expected,
                RevisionMode::Reindex,
                input(b"New text", &prepared),
                &ticket
            )
            .is_err()
    );
    assert_eq!(
        store.source(ids(&db, doc)[0], &ticket).unwrap().text,
        "Original text"
    );
    db.execute(
        "UPDATE documents SET title=?1 WHERE id=?2",
        params!["x".repeat(65537), doc],
    )
    .unwrap();
    assert!(store.document_revision(doc, &ticket).is_err());
}

#[test]
fn precancelled_and_revoked_revision_requests_preserve_existing_source() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("source.txt", "Title", "Original text", &ticket)
        .unwrap();
    let expected = store.document_revision(doc, &ticket).unwrap();
    let prepared = chunks("New text");
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(matches!(
        store.revise_document(
            &expected,
            RevisionMode::Reindex,
            input(b"New text", &prepared),
            &cancelled
        ),
        Err(Error::Revoked)
    ));
    sessions.revoke();
    assert!(matches!(
        store.revise_document(
            &expected,
            RevisionMode::Reindex,
            input(b"New text", &prepared),
            &ticket
        ),
        Err(Error::Revoked)
    ));
    assert_eq!(
        db.query_row("SELECT text FROM chunks WHERE document_id=?1", [doc], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Original text"
    );
}

#[test]
fn cancellation_after_observed_write_lock_rolls_back_the_whole_revision() {
    let (_dir, sessions, mut store, db) = fixture();
    let ticket = sessions.ticket().unwrap();
    let doc = store
        .import_text("source.txt", "Title", "Retainedword", &ticket)
        .unwrap();
    let old_ids = ids(&db, doc);
    let expected = store.document_revision(doc, &ticket).unwrap();
    let expected_digest = expected.digest().to_owned();
    let prepared = chunk_pages(
        &(1..=20000)
            .map(|page| (page, format!("Synthetic replacement page {page}")))
            .collect::<Vec<_>>(),
    );
    db.busy_timeout(std::time::Duration::ZERO).unwrap();
    let cancel = ticket.clone();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let finished = done.clone();
    let worker = std::thread::spawn(move || {
        let result = store.revise_document(
            &expected,
            RevisionMode::Reindex,
            input(b"Synthetic prepared source", &prepared),
            &ticket,
        );
        finished.store(true, std::sync::atomic::Ordering::SeqCst);
        (result, store)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut observed_writer = false;
    while std::time::Instant::now() < deadline && !done.load(std::sync::atomic::Ordering::SeqCst) {
        match db.execute_batch("BEGIN IMMEDIATE") {
            Ok(()) => db.execute_batch("ROLLBACK").unwrap(),
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::DatabaseBusy =>
            {
                observed_writer = true;
                cancel.cancel();
                break;
            }
            Err(error) => panic!("unexpected writer probe: {error}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    cancel.cancel();
    let (result, store) = worker.join().unwrap();
    assert!(
        observed_writer,
        "must observe admitted revision transaction, not only pre-cancel"
    );
    assert!(matches!(result, Err(Error::Revoked)));
    assert_eq!(ids(&db, doc), old_ids);
    assert_eq!(
        store
            .document_revision(doc, &sessions.ticket().unwrap())
            .unwrap()
            .digest(),
        expected_digest
    );
    assert_eq!(
        store
            .search("Retainedword", 5, &sessions.ticket().unwrap())
            .unwrap()
            .len(),
        1
    );
}
