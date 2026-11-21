#![cfg(feature = "storage")]
use loklm_core::{
    chunking::{CHUNKER_VERSION, chunk_pages},
    models::EMBEDDING_DIM,
    session::Sessions,
    store::Store,
};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
fn sessions() -> Sessions {
    let s = Sessions::default();
    s.publish(s.epoch()).unwrap();
    s
}
fn raw(path: &Path, key: &[u8]) -> Connection {
    let db = Connection::open(path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\"; PRAGMA foreign_keys=ON;",
        hex::encode(key)
    ))
    .unwrap();
    db
}
fn vector() -> Vec<f32> {
    let mut v = vec![0.; EMBEDDING_DIM];
    v[0] = 1.;
    v
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
#[test]
fn original_sqlite_rows_and_lossless_input_survive_encrypted_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let key = [71; 32];
    let session = sessions();
    let t = session.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let f: Value =
        serde_json::from_str(include_str!("fixtures/original-document-chunks.json")).unwrap();
    let mut ids = vec![];
    for case in f["cases"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let chunks = if case["kind"] == "markdown" {
            loklm_core::chunking::chunk_markdown(text)
        } else {
            chunk_pages(&[(1, text.to_owned())])
        };
        if chunks.is_empty() {
            continue;
        }
        let source = format!("synthetic://{}", case["name"].as_str().unwrap());
        let id = store
            .import_chunks(
                &source,
                "Original fixture",
                "text/plain",
                text.len(),
                &hex::encode(Sha256::digest(text.as_bytes())),
                &chunks,
                &t,
            )
            .unwrap();
        ids.push((id, case.clone()));
    }
    drop(store);
    let bytes = std::fs::read(&path).unwrap();
    assert_ne!(&bytes[..16], b"SQLite format 3\0");
    let store = Store::open(&path, &key, false).unwrap();
    let db = raw(&path, &key);
    for (id, case) in ids {
        let page = store.document_page(id, 0, None, &t).unwrap();
        assert_eq!(page.total, case["stored"].as_array().unwrap().len());
        for (i, c) in page.chunks.iter().enumerate() {
            let input = store.embedding_input(c.chunk_id, &t).unwrap();
            assert_eq!(input.version(), CHUNKER_VERSION);
            assert_eq!(json!(input.utf16()), case["chunks"][i]["text_utf16"]);
            let stored=db.query_row("SELECT ordinal,text,hex(text),token_count,page_from,page_to,heading_path FROM chunks WHERE id=?1",[c.chunk_id],|r| Ok(json!({"ordinal":r.get::<_,i64>(0)?,"text":r.get::<_,String>(1)?,"text_hex":r.get::<_,String>(2)?,"token_count":r.get::<_,i64>(3)?,"page_from":r.get::<_,Option<i64>>(4)?,"page_to":r.get::<_,Option<i64>>(5)?,"heading_path":r.get::<_,Option<String>>(6)?}))).unwrap();
            assert_eq!(stored, case["stored"][i], "{}:{i}", case["name"]);
        }
    }
}
#[test]
fn raw_bytes_idempotency_atomic_failure_cancellation_and_legacy_preservation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let key = [72; 32];
    let session = sessions();
    let t = session.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let db = raw(&path, &key);
    // Old rows deliberately carry no native provenance, including their old token estimate.
    db.execute_batch("INSERT INTO documents(title,source_path,status,chunk_count) VALUES('Old','old.txt','ready',1); INSERT INTO chunks(document_id,ordinal,text,token_count,page_from,page_to) VALUES(1,0,'Original Berlin source',99,7,7);").unwrap();
    db.execute_batch("INSERT INTO conversations(title) VALUES('Original chat'); INSERT INTO messages(conversation_id,role,content) VALUES(1,'assistant','Original answer [doc:1, chunk:1]'); INSERT INTO citations(message_id,chunk_id,score) VALUES(1,1,0.75);").unwrap();
    let citation_before: (i64, i64, f64) = db
        .query_row(
            "SELECT message_id,chunk_id,score FROM citations WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let old = store.embedding_input(1, &t).unwrap();
    assert_eq!(old.version(), "legacy-stored-text-v1");
    store.initialize_native_index(&t).unwrap();
    let fp = "a".repeat(64);
    store.put_vector(1, &fp, &vector(), &t).unwrap();
    let old_vector: Vec<u8> = db
        .query_row(
            "SELECT vector FROM native_vectors_v1 WHERE chunk_id=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let bytes = b"\xef\xbb\xbfGr\xff Berlin\0 text";
    let id = store
        .import_text_bytes("new.txt", "Raw", bytes, &t)
        .unwrap();
    assert_eq!(
        store
            .import_text_bytes("new.txt", "Ignored title", bytes, &t)
            .unwrap(),
        id
    );
    assert!(
        store
            .import_text_bytes("new.txt", "Changed", b"other", &t)
            .is_err()
    );
    let doc = store.document_page(id, 0, None, &t).unwrap();
    assert_eq!(
        doc.document.content_hash,
        Some(hex::encode(Sha256::digest(bytes)))
    );
    assert_eq!(doc.document.byte_size, Some(bytes.len() as i64));
    assert_eq!(doc.chunks[0].text, "Gr\u{fffd} Berlin text");
    assert!(
        store
            .embedding_input(doc.chunks[0].chunk_id, &t)
            .unwrap()
            .utf16()
            .contains(&0)
    );
    let before = (
        count(&db, "documents"),
        count(&db, "chunks"),
        count(&db, "native_chunk_provenance_v1"),
    );
    db.execute_batch("CREATE TRIGGER fail_second_provenance BEFORE INSERT ON native_chunk_provenance_v1 WHEN (SELECT ordinal FROM chunks WHERE id=NEW.chunk_id)=1 BEGIN SELECT RAISE(ABORT,'synthetic second sidecar failure'); END;").unwrap();
    let chunks = chunk_pages(&[(1, "one".into()), (2, "two".into())]);
    assert!(
        store
            .import_chunks(
                "failed.txt",
                "failed",
                "text/plain",
                9,
                &"b".repeat(64),
                &chunks,
                &t
            )
            .is_err()
    );
    assert_eq!(
        before,
        (
            count(&db, "documents"),
            count(&db, "chunks"),
            count(&db, "native_chunk_provenance_v1")
        )
    );
    db.execute_batch("DROP TRIGGER fail_second_provenance")
        .unwrap();
    let cancel = session.ticket().unwrap();
    cancel.cancel();
    assert!(
        store
            .import_text("cancel.txt", "Cancel", "cancelled", &cancel)
            .is_err()
    );
    assert_eq!(count(&db, "documents"), before.0);
    assert_eq!(
        db.query_row(
            "SELECT message_id,chunk_id,score FROM citations WHERE id=1",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?
            ))
        )
        .unwrap(),
        citation_before
    );
    assert_eq!(
        db.query_row("SELECT token_count FROM chunks WHERE id=1", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        99
    );
    assert_eq!(
        db.query_row(
            "SELECT vector FROM native_vectors_v1 WHERE chunk_id=1",
            [],
            |r| r.get::<_, Vec<u8>>(0)
        )
        .unwrap(),
        old_vector
    );
    assert_eq!(
        store.search("Original", 5, &t).unwrap()[0].page_from,
        Some(7)
    );
    assert_eq!(store.dense(&vector(), &fp, 5, &t).unwrap()[0].chunk_id, 1);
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
fn vector_admission_is_snapshot_bound_fail_closed_and_cascades() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let key = [73; 32];
    let session = sessions();
    let t = session.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    store.initialize_native_index(&t).unwrap();
    let db = raw(&path, &key);
    let fp = "b".repeat(64);
    let id = store
        .import_text("good.txt", "Good", "Berlin source", &t)
        .unwrap();
    let chunk = store.document_page(id, 0, None, &t).unwrap().chunks[0].chunk_id;
    let input = store.embedding_input(chunk, &t).unwrap();
    db.execute("UPDATE chunks SET text='changed' WHERE id=?1", [chunk])
        .unwrap();
    assert!(
        store
            .put_vector_for_input(&input, &fp, &vector(), &t)
            .is_err()
    );
    db.execute(
        "UPDATE chunks SET text='Berlin source' WHERE id=?1",
        [chunk],
    )
    .unwrap();
    assert!(store.put_vector(chunk, &fp, &vector(), &t).is_err());
    let bad = store
        .import_text("nul.txt", "NUL", "NUL\0 source", &t)
        .unwrap();
    assert!(store.preflight_pending_inputs(&fp, &t).is_err());
    assert_eq!(count(&db, "native_vectors_v1"), 0);
    store.remove_document(bad, &t).unwrap();
    let astral = store
        .import_text(
            "astral.txt",
            "Astral",
            &format!("x{}", "😀".repeat(1100)),
            &t,
        )
        .unwrap();
    assert!(store.preflight_pending_inputs(&fp, &t).is_err());
    assert_eq!(count(&db, "native_vectors_v1"), 0);
    store.remove_document(astral, &t).unwrap();
    store.preflight_pending_inputs(&fp, &t).unwrap();
    // A snapshot from another connection/workspace is never authority for this store.
    let mut other = Store::open(&dir.path().join("other.db"), &key, true).unwrap();
    other.initialize_native_index(&t).unwrap();
    other
        .import_text("same.txt", "Same", "Berlin source", &t)
        .unwrap();
    assert!(
        other
            .put_vector_for_input(&input, &fp, &vector(), &t)
            .is_err()
    );
    db.execute(
        "UPDATE native_chunk_provenance_v1 SET input_sha256=?1 WHERE chunk_id=?2",
        params!["f".repeat(64), chunk],
    )
    .unwrap();
    assert!(
        store
            .put_vector_for_input(&input, &fp, &vector(), &t)
            .is_err()
    );
    assert_eq!(count(&db, "native_vectors_v1"), 0);
    db.execute(
        "UPDATE native_chunk_provenance_v1 SET input_sha256=?1 WHERE chunk_id=?2",
        params![input.digest(), chunk],
    )
    .unwrap();
    let cancel = session.ticket().unwrap();
    cancel.cancel();
    assert!(
        store
            .put_vector_for_input(&input, &fp, &vector(), &cancel)
            .is_err()
    );
    store
        .put_vector_for_input(&input, &fp, &vector(), &t)
        .unwrap();
    assert_eq!(count(&db, "native_vector_inputs_v1"), 1);
    db.execute(
        "DELETE FROM native_vector_inputs_v1 WHERE chunk_id=?1",
        [chunk],
    )
    .unwrap();
    assert!(store.dense(&vector(), &fp, 5, &t).is_err());
    store
        .put_vector_for_input(&input, &fp, &vector(), &t)
        .unwrap();
    db.execute(
        "DELETE FROM native_chunk_provenance_v1 WHERE chunk_id=?1",
        [chunk],
    )
    .unwrap();
    assert!(store.embedding_input(chunk, &t).is_err());
    assert!(store.dense(&vector(), &fp, 5, &t).is_err());
    // Deletion invalidates even a once-valid snapshot and cascades both sidecars.
    store.remove_document(id, &t).unwrap();
    assert!(
        store
            .put_vector_for_input(&input, &fp, &vector(), &t)
            .is_err()
    );
    assert_eq!(count(&db, "native_vectors_v1"), 0);
    assert_eq!(count(&db, "native_vector_inputs_v1"), 0);
    assert_eq!(count(&db, "native_chunk_provenance_v1"), 0);
    session.revoke();
    assert!(store.import_text("locked", "Locked", "text", &t).is_err());
}
#[test]
fn partial_schema_initialization_rolls_back_without_touching_sources() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let key = [74; 32];
    let session = sessions();
    let t = session.ticket().unwrap();
    let store = Store::open(&path, &key, true).unwrap();
    let db = raw(&path, &key);
    db.execute_batch("CREATE TABLE native_vector_inputs_v1(chunk_id INTEGER);")
        .unwrap();
    assert!(store.initialize_native_index(&t).is_err());
    assert_eq!(db.query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('native_vectors_v1','native_chunk_provenance_v1')",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    assert_eq!(count(&db, "documents"), 0);
    assert_eq!(count(&db, "chunks"), 0);
}

#[test]
fn cancellation_during_write_transaction_rolls_back_all_new_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let key = [75; 32];
    let session = sessions();
    let t = session.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    store.initialize_native_index(&t).unwrap();
    let db = raw(&path, &key);
    db.busy_timeout(std::time::Duration::ZERO).unwrap();
    let chunks = chunk_pages(
        &(1..=20000)
            .map(|i| (i, format!("Synthetic cancellation page {i}")))
            .collect::<Vec<_>>(),
    );
    let cancel = t.clone();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let finished = done.clone();
    let worker = std::thread::spawn(move || {
        let result = store.import_chunks(
            "cancel-in-flight.pdf",
            "Cancel",
            "application/pdf",
            1024,
            &"e".repeat(64),
            &chunks,
            &t,
        );
        finished.store(true, std::sync::atomic::Ordering::SeqCst);
        result
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut observed_writer = false;
    while std::time::Instant::now() < deadline && !done.load(std::sync::atomic::Ordering::SeqCst) {
        match db.execute_batch("BEGIN IMMEDIATE") {
            Ok(()) => {
                db.execute_batch("ROLLBACK").unwrap();
            }
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::DatabaseBusy =>
            {
                observed_writer = true;
                cancel.cancel();
                break;
            }
            Err(e) => panic!("unexpected writer probe: {e}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    cancel.cancel();
    let result = worker.join().unwrap();
    assert!(
        observed_writer,
        "must observe the import write transaction, not merely pre-cancel"
    );
    assert!(matches!(result, Err(loklm_core::Error::Revoked)));
    assert_eq!(count(&db, "documents"), 0);
    assert_eq!(count(&db, "chunks"), 0);
    assert_eq!(count(&db, "native_chunk_provenance_v1"), 0);
}

#[test]
fn vector_binding_schema_requires_composite_key_and_cascade_before_commit() {
    for malformed in [
        "CREATE TABLE native_vector_inputs_v1(chunk_id INTEGER NOT NULL, fingerprint TEXT NOT NULL, input_sha256 TEXT NOT NULL, PRIMARY KEY(chunk_id,fingerprint));",
        "CREATE TABLE native_vector_inputs_v1(chunk_id INTEGER NOT NULL, fingerprint TEXT NOT NULL, input_sha256 TEXT NOT NULL, PRIMARY KEY(chunk_id,fingerprint), FOREIGN KEY(chunk_id,fingerprint) REFERENCES native_vectors_v1(chunk_id,fingerprint));",
        "CREATE TABLE native_vector_inputs_v1(chunk_id INTEGER NOT NULL PRIMARY KEY, fingerprint TEXT NOT NULL, input_sha256 TEXT NOT NULL, FOREIGN KEY(chunk_id,fingerprint) REFERENCES native_vectors_v1(chunk_id,fingerprint) ON DELETE CASCADE);",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("meta.db");
        let key = [76; 32];
        let session = sessions();
        let ticket = session.ticket().unwrap();
        let store = Store::open(&path, &key, true).unwrap();
        let db = raw(&path, &key);
        db.execute_batch(malformed).unwrap();
        assert!(matches!(
            store.initialize_native_index(&ticket),
            Err(loklm_core::Error::Unsupported(_))
        ));
        assert_eq!(db.query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('native_vectors_v1','native_chunk_provenance_v1')", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert_eq!(count(&db, "documents"), 0);
        assert_eq!(count(&db, "chunks"), 0);
        // Preserve the unknown table for diagnosis; never silently repair it.
        assert_eq!(
            db.query_row(
                "SELECT sql FROM sqlite_master WHERE name='native_vector_inputs_v1'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            malformed.trim_end_matches(';')
        );
    }
}
