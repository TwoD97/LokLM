#![cfg(feature = "storage")]
use loklm_core::{models::EMBEDDING_DIM, session::Sessions, store::Store};

#[test]
fn selection_precedes_lexical_and_dense_limits_and_missing_ids_never_widen() {
    let root = tempfile::tempdir().unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&root.path().join("meta.db"), &[62; 32], true).unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let fingerprint = "a".repeat(64);
    let mut query = vec![0.; EMBEDDING_DIM];
    query[0] = 1.;
    // More globally stronger hits than either desktop candidate limit.
    for i in 0..24 {
        let id = store
            .import_text(
                &format!("synthetic://decoy-{i}"),
                "Other document",
                "needle",
                &ticket,
            )
            .unwrap();
        let chunk = store.document_page(id, 0, None, &ticket).unwrap().chunks[0].chunk_id;
        store
            .put_vector_for_input(
                &store.embedding_input(chunk, &ticket).unwrap(),
                &fingerprint,
                &query,
                &ticket,
            )
            .unwrap();
    }
    let selected = store
        .import_text(
            "synthetic://selected",
            "Selected document",
            &format!("needle {}", "background ".repeat(70)),
            &ticket,
        )
        .unwrap();
    let chunk = store
        .document_page(selected, 0, None, &ticket)
        .unwrap()
        .chunks[0]
        .chunk_id;
    let mut weaker = vec![0.; EMBEDDING_DIM];
    weaker[0] = 0.6;
    weaker[1] = 0.8;
    store
        .put_vector_for_input(
            &store.embedding_input(chunk, &ticket).unwrap(),
            &fingerprint,
            &weaker,
            &ticket,
        )
        .unwrap();

    // Reproduce the previous post-limit filter starvation using existing APIs.
    assert!(
        store
            .search("needle", 16, &ticket)
            .unwrap()
            .iter()
            .all(|h| h.document_id != selected)
    );
    assert!(
        store
            .dense(&query, &fingerprint, 16, &ticket)
            .unwrap()
            .iter()
            .all(|h| h.chunk_id != chunk)
    );
    let lexical = store
        .search_scoped("needle", 16, &[selected], &ticket)
        .unwrap();
    let dense = store
        .dense_scoped(&query, &fingerprint, 16, &[selected], &ticket)
        .unwrap();
    assert_eq!(lexical.len(), 1);
    assert_eq!(lexical[0].chunk_id, chunk);
    assert_eq!(dense.len(), 1);
    assert_eq!(dense[0].chunk_id, chunk);
    assert_eq!(
        store
            .search_scoped("needle", 16, &[selected, selected], &ticket)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store
            .dense_scoped(&query, &fingerprint, 16, &[], &ticket)
            .unwrap(),
        store.dense(&query, &fingerprint, 16, &ticket).unwrap()
    );
    assert_eq!(
        store
            .search_scoped("needle", 16, &[], &ticket)
            .unwrap()
            .iter()
            .map(|h| h.chunk_id)
            .collect::<Vec<_>>(),
        store
            .search("needle", 16, &ticket)
            .unwrap()
            .iter()
            .map(|h| h.chunk_id)
            .collect::<Vec<_>>()
    );
    store.remove_document(selected, &ticket).unwrap();
    assert!(
        store
            .search_scoped("needle", 16, &[selected], &ticket)
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .dense_scoped(&query, &fingerprint, 16, &[selected], &ticket)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn unrelated_missing_vectors_do_not_block_an_indexed_document_selection() {
    let root = tempfile::tempdir().unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&root.path().join("meta.db"), &[63; 32], true).unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let other = store
        .import_text("synthetic://other", "Other", "Unindexed", &ticket)
        .unwrap();
    let selected = store
        .import_text("synthetic://selected", "Selected", "Indexed", &ticket)
        .unwrap();
    let fingerprint = "b".repeat(64);
    let pending = store
        .pending_vectors_scoped(&fingerprint, 1, &[selected], &ticket)
        .unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].document_id, selected);
    let mut vector = vec![0.; EMBEDDING_DIM];
    vector[0] = 1.;
    store
        .put_vector_for_input(
            &store.embedding_input(pending[0].chunk_id, &ticket).unwrap(),
            &fingerprint,
            &vector,
            &ticket,
        )
        .unwrap();
    assert!(
        store
            .pending_vectors_scoped(&fingerprint, 1, &[selected], &ticket)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store.pending_vectors(&fingerprint, 1, &ticket).unwrap()[0].document_id,
        other
    );
    assert_eq!(
        store
            .pending_vectors_scoped(&"c".repeat(64), 1, &[selected], &ticket)
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .pending_vectors_scoped(&fingerprint, 1, &[i64::MAX], &ticket)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn scoped_reads_reject_invalid_ids_and_cancelled_or_locked_tickets() {
    let root = tempfile::tempdir().unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let store = Store::open(&root.path().join("meta.db"), &[64; 32], true).unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let mut vector = vec![0.; EMBEDDING_DIM];
    vector[0] = 1.;
    let fingerprint = "d".repeat(64);
    for scope in [vec![0], vec![-1]] {
        assert!(store.search_scoped("needle", 16, &scope, &ticket).is_err());
        assert!(
            store
                .dense_scoped(&vector, &fingerprint, 16, &scope, &ticket)
                .is_err()
        );
        assert!(
            store
                .pending_vectors_scoped(&fingerprint, 1, &scope, &ticket)
                .is_err()
        );
    }
    ticket.cancel();
    assert!(store.search_scoped("needle", 16, &[1], &ticket).is_err());
    assert!(
        store
            .dense_scoped(&vector, &fingerprint, 16, &[1], &ticket)
            .is_err()
    );
    assert!(
        store
            .pending_vectors_scoped(&fingerprint, 1, &[1], &ticket)
            .is_err()
    );
    let fresh = sessions.ticket().unwrap();
    sessions.revoke();
    assert!(store.search_scoped("needle", 16, &[1], &fresh).is_err());
    assert!(
        store
            .dense_scoped(&vector, &fingerprint, 16, &[1], &fresh)
            .is_err()
    );
    assert!(
        store
            .pending_vectors_scoped(&fingerprint, 1, &[1], &fresh)
            .is_err()
    );
}
