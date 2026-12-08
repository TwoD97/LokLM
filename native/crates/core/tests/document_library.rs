#![cfg(feature = "storage")]
use loklm_core::{chunking::chunk_pages, models::EMBEDDING_DIM, session::Sessions, store::{LibrarySort, Store}};

#[test]
fn retry_promotes_only_the_failed_placeholder_without_changing_its_identity() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let key = [94; 32];
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let ready = store.import_text("ready.txt", "Ready", "Existing passages.", &ticket).unwrap();
    for source in ["broken.txt", "broken.txt", "ready.txt"] {
        store.record_failed_import(source, source, Some("text/plain"), &ticket).unwrap();
    }
    let documents = store.list(&ticket).unwrap();
    assert_eq!(documents.len(), 2);
    assert_eq!(documents[0].id, ready);
    assert_eq!(documents[0].status, "ready");
    assert_eq!(documents[1].status, "failed");
    assert_eq!(documents[1].chunk_count, 0);
    let failed = documents[1].id;
    drop(store);

    let mut store = Store::open(&path, &key, false).unwrap();
    let fixed = store.import_text("broken.txt", "Fixed", "Corrected passages.", &ticket).unwrap();
    assert_eq!(failed, fixed);
    let documents = store.list(&ticket).unwrap();
    assert_eq!(documents.len(), 2);
    assert_eq!(documents[1].status, "ready");
    assert_eq!(store.document_page(fixed, 0, None, &ticket).unwrap().chunks.len(), 1);
}

#[test]
fn opt_in_vectors_are_plain_but_retrieval_and_cascades_are_bound_to_encrypted_metadata() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let vector_file = root.path().join("native-vectors.sqlite");
    let key = [93; 32];
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open_with_vector_storage(&path, &key, true, true).unwrap();
    let id = store.import_text("test.txt", "Synthetic", "Only the encrypted database holds these words.", &ticket).unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let chunk = store.document_page(id, 0, None, &ticket).unwrap().chunks[0].chunk_id;
    let vector = [0.5, 0.6, 0.7];
    let fingerprint = "b".repeat(64);
    let input = store.embedding_input(chunk, &ticket).unwrap();
    store.put_provider_vector_for_input(&input, &fingerprint, &vector, 3, &ticket).unwrap();
    assert_eq!(store.native_vector_storage(&ticket).unwrap(), (1, 12));
    assert_eq!(
        store.plaintext_vector_file_bytes(&ticket).unwrap(),
        Some(std::fs::metadata(&vector_file).unwrap().len() as i64)
    );
    drop(store);

    let vectors = rusqlite::Connection::open(&vector_file).unwrap();
    let bytes: Vec<u8> = vectors.query_row("SELECT vector FROM plaintext_native_vectors", [], |row| row.get(0)).unwrap();
    assert_eq!(bytes.len(), 12);
    let private = b"Only the encrypted database holds these words.";
    assert!(!std::fs::read(&vector_file).unwrap().windows(private.len()).any(|window| window == private));
    let raw = rusqlite::Connection::open(&path).unwrap();
    assert!(raw.query_row("SELECT count(*) FROM documents", [], |row| row.get::<_, i64>(0)).is_err());
    drop(raw);
    let mut store = Store::open_with_vector_storage(&path, &key, false, true).unwrap();
    assert_eq!(store.dense_provider_scoped(&vector, &fingerprint, 5, &[], 3, &ticket).unwrap()[0].chunk_id, chunk);
    vectors.execute("UPDATE plaintext_native_vectors SET vector=zeroblob(12)", []).unwrap();
    assert!(store.dense_provider_scoped(&vector, &fingerprint, 5, &[], 3, &ticket).is_err());
    store.remove_document(id, &ticket).unwrap();
    let remaining: i64 = vectors.query_row("SELECT count(*) FROM plaintext_native_vectors", [], |row| row.get(0)).unwrap();
    assert_eq!(remaining, 0);
}

#[test]
fn library_search_sorts_documents_and_filters_before_returning_passages() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let key = [92; 32];
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let apple = store.import_text("apple.txt", "Äpfel", "Violet is a colour.", &ticket).unwrap();
    let zebra = store.import_text("zebra.txt", "Zebra", "Violet is also found here.", &ticket).unwrap();
    let titled = store.import_text("title.txt", "Violet notebook", "A different source.", &ticket).unwrap();
    drop(store);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(&format!("PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\";", hex::encode(key))).unwrap();
    db.execute("UPDATE documents SET added_at=id", []).unwrap();
    drop(db);
    let store = Store::open(&path, &key, false).unwrap();
    let ids = |date, sort| store.search_library("violet",date,sort,&ticket).unwrap()
        .into_iter().map(|hit|hit.document_id).collect::<Vec<_>>();
    assert_eq!(ids(None,LibrarySort::Filename), [apple,titled,zebra]);
    assert_eq!(ids(None,LibrarySort::Added), [titled,zebra,apple]);
    assert_eq!(ids(Some(zebra),LibrarySort::Filename), [titled,zebra]);
    assert_eq!(ids(None,LibrarySort::Relevance)[0], titled);
    let (documents, source_bytes, database_bytes)=store.storage_details(&ticket).unwrap();
    assert_eq!(documents, 3);
    assert!(source_bytes>0 && database_bytes>0);
}

#[test]
fn ordered_bounded_reader_and_atomic_removal_preserve_other_documents_and_original_file() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let original = root.path().join("original.txt");
    std::fs::write(&original, "Original file remains untouched").unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let t = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[92; 32], true).unwrap();
    let pages = (1..=45)
        .map(|p| (p, format!("Berlin source page {p}")))
        .collect::<Vec<_>>();
    let chunks = chunk_pages(&pages);
    let id = store
        .import_chunks(
            original.to_str().unwrap(),
            "Synthetic pages",
            "text/plain",
            1000,
            &"a".repeat(64),
            &chunks,
            &t,
        )
        .unwrap();
    let other = store
        .import_text(
            "synthetic://other.md",
            "Retained",
            "Retained London document",
            &t,
        )
        .unwrap();
    let first = store.document_page(id, 0, None, &t).unwrap();
    assert_eq!(first.total, 45);
    assert_eq!(first.chunks.len(), 20);
    assert_eq!(first.chunks[0].page_from, Some(1));
    let next = store.document_page(id, 20, None, &t).unwrap();
    assert_eq!(next.chunks[0].page_from, Some(21));
    assert_eq!(next.chunks.last().unwrap().page_from, Some(40));
    let last = store.document_page(id, 40, None, &t).unwrap();
    assert_eq!(last.chunks.len(), 5);
    let anchor = last.chunks[3].chunk_id;
    assert_eq!(
        store.document_page(id, 0, Some(anchor), &t).unwrap().offset,
        40
    );
    assert!(store.document_page(other, 0, Some(anchor), &t).is_err());
    assert!(store.document_page(id, 45, None, &t).is_err());
    assert!(store.document_page(id, usize::MAX, None, &t).is_err());
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(store.document_page(id, 0, None, &cancelled).is_err());
    assert!(store.remove_document(id, &cancelled).is_err());
    assert_eq!(store.document_page(id, 0, None, &t).unwrap().total, 45);

    assert_eq!(store.stored_native_vectors(&t).unwrap(), 0);
    assert_eq!(store.native_vector_storage(&t).unwrap(), (0, 0));
    store.initialize_native_index(&t).unwrap();
    let fingerprint = "b".repeat(64);
    let mut vector = vec![0.; EMBEDDING_DIM];
    vector[0] = 1.;
    store
        .put_vector_for_input(
            &store.embedding_input(anchor, &t).unwrap(),
            &fingerprint,
            &vector,
            &t,
        )
        .unwrap();
    let retained_chunk = store.document_page(other, 0, None, &t).unwrap().chunks[0].chunk_id;
    store
        .put_vector_for_input(
            &store.embedding_input(retained_chunk, &t).unwrap(),
            &fingerprint,
            &vector,
            &t,
        )
        .unwrap();
    assert_eq!(store.stored_native_vectors(&t).unwrap(), 2);
    assert_eq!(store.native_vector_storage(&t).unwrap(), (2, (2 * EMBEDDING_DIM * 4) as i64));
    store.remove_document(id, &t).unwrap();
    store.remove_document(id, &t).unwrap();
    assert!(store.source(anchor, &t).is_err());
    assert!(store.document_page(id, 0, None, &t).is_err());
    assert!(store.search("Berlin", 50, &t).unwrap().is_empty());
    assert_eq!(store.search("London", 8, &t).unwrap().len(), 1);
    let vectors = store.dense(&vector, &fingerprint, 50, &t).unwrap();
    assert_eq!(vectors.len(), 1);
    assert_eq!(vectors[0].chunk_id, retained_chunk);
    // An already computed embedding cannot resurrect a retired chunk.
    assert!(store.put_vector(anchor, &fingerprint, &vector, &t).is_err());
    drop(store);
    let mut store = Store::open(&path, &[92; 32], false).unwrap();
    assert_eq!(store.stored_native_vectors(&t).unwrap(), 1);
    let remote_fingerprint = "d".repeat(64);
    let input = store.embedding_input(retained_chunk, &t).unwrap();
    assert!(store.put_provider_vector_for_input(&input, &remote_fingerprint, &[1., 0.], 3, &t).is_err());
    store.put_provider_vector_for_input(&input, &remote_fingerprint, &[1., 0., 0.], 3, &t).unwrap();
    let hits = store.dense_provider_scoped(&[1., 0., 0.], &remote_fingerprint, 25, &[other], 3, &t).unwrap();
    assert_eq!(hits[0].chunk_id, retained_chunk);
    assert_eq!(store.stored_native_vectors(&t).unwrap(), 2);
    assert_eq!(store.list(&t).unwrap().len(), 1);
    assert_eq!(
        store.document_page(other, 0, None, &t).unwrap().chunks[0].text,
        "Retained London document"
    );
    assert_eq!(
        std::fs::read_to_string(original).unwrap(),
        "Original file remains untouched"
    );
    sessions.revoke();
    assert!(store.document_page(other, 0, None, &t).is_err());
    assert!(store.remove_document(other, &t).is_err());
}

#[test]
fn original_database_reader_preserves_original_chunk_provenance_and_cascades_citations() {
    let f: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/synthetic-credentials.json")).unwrap();
    let vault = loklm_core::vault::Vault::decode(
        include_bytes!("fixtures/original-v6.vault"),
        f["password"].as_str().unwrap().as_bytes(),
        false,
    )
    .unwrap();
    let (_, key) = vault
        .workspace_key(f["workspaceId"].as_u64().unwrap())
        .unwrap();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("original-copy.db");
    std::fs::write(&path, include_bytes!("fixtures/original-meta.db")).unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, false).unwrap();
    let doc = store.list(&ticket).unwrap().remove(0);
    let page = store.document_page(doc.id, 0, None, &ticket).unwrap();
    assert_eq!(page.total, 1);
    let source = store.search("Berlin", 8, &ticket).unwrap().remove(0);
    assert_eq!(
        serde_json::to_value(&page.chunks[0]).unwrap()["heading_path"],
        serde_json::to_value(&source).unwrap()["heading_path"]
    );
    assert_eq!(page.chunks[0].text, source.text);
    assert_eq!(page.chunks[0].page_from, Some(2));
    // Add dependent data through the original schema, then exercise the native
    // removal on the copied fixture. This verifies real foreign-key cascades.
    drop(store);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\"; PRAGMA foreign_keys=ON;",
        hex::encode(&key)
    ))
    .unwrap();
    db.execute(
        "INSERT INTO conversations(id,title) VALUES(712,'Synthetic')",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO messages(id,conversation_id,role,content) VALUES(713,712,'assistant','Synthetic citation')", []).unwrap();
    db.execute(
        "INSERT INTO citations(message_id,chunk_id) VALUES(713,?1)",
        [source.chunk_id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO document_tags(document_id,tag) VALUES(?1,'synthetic')",
        [doc.id],
    )
    .unwrap();
    db.execute_batch("CREATE TRIGGER synthetic_remove_failure BEFORE DELETE ON chunks BEGIN SELECT RAISE(ABORT,'synthetic storage failure'); END;").unwrap();
    drop(db);
    store = Store::open(&path, &key, false).unwrap();
    assert!(store.remove_document(doc.id, &ticket).is_err());
    assert_eq!(
        store
            .document_page(doc.id, 0, None, &ticket)
            .unwrap()
            .chunks[0]
            .text,
        source.text
    );
    assert_eq!(store.search("Berlin", 8, &ticket).unwrap().len(), 1);
    drop(store);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\"; DROP TRIGGER synthetic_remove_failure;",
        hex::encode(&key)
    ))
    .unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM citations WHERE message_id=713",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    drop(db);
    store = Store::open(&path, &key, false).unwrap();
    store.remove_document(doc.id, &ticket).unwrap();
    drop(store);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\"",
        hex::encode(&key)
    ))
    .unwrap();
    for table in ["documents", "chunks", "citations", "document_tags"] {
        assert_eq!(
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0,
            "{table}"
        );
    }
    assert_eq!(
        db.query_row("SELECT count(*) FROM messages WHERE id=713", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
