#![cfg(feature = "storage")]
use loklm_core::{
    session::Sessions,
    store::{RevisionInput, RevisionMode, Store},
    translation,
};

fn session() -> Sessions {
    let s = Sessions::default();
    s.publish(s.epoch()).unwrap();
    s
}

#[test]
fn generated_source_is_durable_before_indexing_and_never_replaces_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let key = [117; 32];
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let original = store
        .import_text(
            "original.txt",
            "original.txt",
            "Original ALPHA-19 source.",
            &ticket,
        )
        .unwrap();
    let original_revision = store.document_revision(original, &ticket).unwrap();
    let text = "# Übersetzung\n\n**ALPHA-19** bleibt erhalten. 😀\n";
    let title = translation::saved_title("original.txt", "de").unwrap();
    let id = store
        .create_generated_markdown(&title, text, &ticket)
        .unwrap();
    let snapshot = store.document_revision(id, &ticket).unwrap();
    assert_eq!(snapshot.generated_text(), Some(text));
    assert!(snapshot.source_path().starts_with("loklm-generated:"));
    assert_eq!(snapshot.title(), "original (de).md");
    assert!(
        store
            .document_page(id, 0, None, &ticket)
            .unwrap()
            .chunks
            .is_empty()
    );
    // Failed indexing cannot roll back the already persisted source.
    assert!(
        store
            .revise_document(
                &snapshot,
                RevisionMode::Reindex,
                RevisionInput {
                    source_bytes: text.as_bytes(),
                    chunks: None,
                    source_mtime: None
                },
                &ticket
            )
            .is_err()
    );
    assert_eq!(
        store
            .document_revision(id, &ticket)
            .unwrap()
            .generated_text(),
        Some(text)
    );
    drop(store);
    let mut store = Store::open(&path, &key, false).unwrap();
    let snapshot = store.document_revision(id, &ticket).unwrap();
    assert_eq!(snapshot.generated_text(), Some(text));
    let chunks = loklm_core::chunking::chunk_markdown_checked(text, &ticket).unwrap();
    store
        .revise_document(
            &snapshot,
            RevisionMode::Reindex,
            RevisionInput {
                source_bytes: text.as_bytes(),
                chunks: Some(&chunks),
                source_mtime: None,
            },
            &ticket,
        )
        .unwrap();
    let (saved_title, indexed) = store.translation_document_text(id, &ticket).unwrap();
    assert_eq!(saved_title, title);
    assert_eq!(
        indexed,
        chunks
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    assert_eq!(
        store.document_revision(original, &ticket).unwrap().digest(),
        original_revision.digest()
    );
    assert_eq!(
        store
            .document_revision(id, &ticket)
            .unwrap()
            .generated_text(),
        Some(text)
    );
    let second = store
        .create_generated_markdown(&title, text, &ticket)
        .unwrap();
    assert_ne!(id, second);
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    let count = store.list(&ticket).unwrap().len();
    assert!(
        store
            .create_generated_markdown("not-saved.md", text, &cancelled)
            .is_err()
    );
    assert_eq!(store.list(&ticket).unwrap().len(), count);
    assert!(store.translation_document_text(id, &cancelled).is_err());
    drop(store);
    let bytes = std::fs::read(path).unwrap();
    assert!(!bytes.windows(text.len()).any(|w| w == text.as_bytes()));
}

#[test]
fn translation_document_join_limits_reject_without_truncating_or_mutating() {
    let dir = tempfile::tempdir().unwrap();
    let s = session();
    let t = s.ticket().unwrap();
    let mut store = Store::open(&dir.path().join("meta.db"), &[118; 32], true).unwrap();
    let input = "translation long text ".repeat(12_000);
    let id = store
        .import_text("long.txt", "long.txt", &input, &t)
        .unwrap();
    let before = store.document_revision(id, &t).unwrap();
    assert!(
        store
            .translation_document_text(id, &t)
            .unwrap_err()
            .to_string()
            .contains("limit")
    );
    assert_eq!(
        store.document_revision(id, &t).unwrap().digest(),
        before.digest()
    );
    assert!(store.translation_document_text(i64::MAX, &t).is_err());
    for (title, text) in [
        ("", "source"),
        ("bad\0title", "source"),
        ("valid.md", "\u{feff} \n"),
    ] {
        assert!(store.create_generated_markdown(title, text, &t).is_err());
    }
    assert_eq!(store.list(&t).unwrap().len(), 1);
}

#[test]
fn original_translation_filename_boundaries() {
    for (title, target, want) in [
        ("report.PDF", "de", "report (de).md"),
        ("a/b:c?\n.txt", "fr", "a_b_c__ (fr).md"),
        ("  .pdf", "en", "document (en).md"),
        ("notes.extensionlong", "en", "notes.extensionlong (en).md"),
        ("name.md", "iw", "name (iw).md"),
    ] {
        assert_eq!(translation::saved_title(title, target).unwrap(), want);
    }
    assert_eq!(
        translation::saved_title(&("a".repeat(99) + "😀.txt"), "de").unwrap(),
        "a".repeat(99) + "� (de).md"
    );
    assert!(translation::saved_title("name.txt", "not-a-language").is_err());
}

#[test]
fn saved_translation_embedding_scope_covers_only_the_new_document() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.db");
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[23; 32], true).unwrap();
    let original = store
        .import_text(
            "original.md",
            "original.md",
            "# Original\n\nALPHA-19 source paragraph.\n\n## Second\n\nAnother paragraph.\n",
            &ticket,
        )
        .unwrap();
    let text = "# Übersetzung\n\n**ALPHA-19** Absatz.\n\n## Zweiter\n\nNoch ein Absatz.\n";
    let id = store
        .create_generated_markdown("original (de).md", text, &ticket)
        .unwrap();
    let snapshot = store.document_revision(id, &ticket).unwrap();
    let chunks = loklm_core::chunking::chunk_markdown_checked(text, &ticket).unwrap();
    store
        .revise_document(
            &snapshot,
            RevisionMode::Reindex,
            RevisionInput {
                source_bytes: text.as_bytes(),
                chunks: Some(&chunks),
                source_mtime: None,
            },
            &ticket,
        )
        .unwrap();
    store.initialize_native_index(&ticket).unwrap();
    let fingerprint = "synthetic-fingerprint-not-a-model";
    // Automatic embedding after save must touch only the saved document; the
    // original and any other unembedded documents wait for the workspace index.
    let scoped = store
        .pending_vectors_scoped(fingerprint, 8, &[id], &ticket)
        .unwrap();
    assert_eq!(scoped.len(), chunks.len());
    assert!(scoped.iter().all(|hit| hit.document_id == id));
    let all = store.pending_vectors(fingerprint, 1000, &ticket).unwrap();
    assert!(all.iter().any(|hit| hit.document_id == original));
    assert_eq!(all.len(), scoped.len() + store.document_page(original, 0, None, &ticket).unwrap().chunks.len());
    // A revoked ticket neither lists nor stores vectors.
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(store.pending_vectors_scoped(fingerprint, 8, &[id], &cancelled).is_err());
    assert_eq!(store.document_revision(original, &ticket).unwrap().generated_text(), None);
}
