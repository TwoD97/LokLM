#![cfg(feature = "storage")]
use loklm_core::{session::Sessions, store::Store, vault::Vault};

fn sql(path: &std::path::Path, key: &[u8], statement: &str) {
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher'; PRAGMA key=\"x'{}'\"; {statement}",
        hex::encode(key)
    ))
    .unwrap();
}

#[test]
fn regenerate_removes_only_the_unchanged_latest_pair_atomically() {
    // Matches the original conversation-turn-regenerate integration fixture:
    // final adjacent pair, citation cascade, second-delete rollback and reopen.
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let key = [64; 32];
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let doc = store
        .import_text(
            "synthetic://source.md",
            "Synthetic source",
            "ALPHA-47",
            &ticket,
        )
        .unwrap();
    let hit = store.search("ALPHA", 8, &ticket).unwrap().remove(0);
    let conversation = store.create_conversation("Regenerate", &ticket).unwrap();
    store
        .append_user_message(conversation, "First question", &ticket)
        .unwrap();
    store
        .append_assistant_message(conversation, "First answer", &[], &ticket)
        .unwrap();
    let user = store
        .append_user_message(conversation, "Retry this question", &ticket)
        .unwrap();
    let assistant = store
        .append_assistant_message(
            conversation,
            &format!("ALPHA-47 [doc:{doc}, chunk:{}]", hit.chunk_id),
            std::slice::from_ref(&hit),
            &ticket,
        )
        .unwrap();
    let before = store
        .conversation_page(conversation, None, &ticket)
        .unwrap();
    let revision = before.revision.unwrap();
    for (c, u, a) in [
        (conversation, 1, 2),
        (conversation, user, user),
        (conversation, assistant, user),
        (99999, user, assistant),
        (0, user, assistant),
    ] {
        assert!(
            store
                .delete_latest_turn(c, u, a, &revision, &ticket)
                .is_err()
        );
        assert_eq!(
            store
                .conversation_page(conversation, None, &ticket)
                .unwrap()
                .conversation
                .message_count,
            4
        );
    }
    sql(
        &path,
        &key,
        &format!(
            "CREATE TRIGGER synthetic_second_delete BEFORE DELETE ON messages WHEN OLD.id={user} BEGIN SELECT RAISE(ABORT,'Synthetic second-delete failure'); END;"
        ),
    );
    assert!(
        store
            .delete_latest_turn(conversation, user, assistant, &revision, &ticket)
            .is_err()
    );
    drop(store);
    let mut store = Store::open(&path, &key, false).unwrap();
    let restored = store
        .conversation_page(conversation, None, &ticket)
        .unwrap();
    assert_eq!(restored.revision.as_deref(), Some(revision.as_str()));
    assert_eq!(restored.messages.last().unwrap().hits.len(), 1);
    sql(&path, &key, "DROP TRIGGER synthetic_second_delete;");
    store
        .delete_latest_turn(conversation, user, assistant, &revision, &ticket)
        .unwrap();
    assert!(
        store
            .delete_latest_turn(conversation, user, assistant, &revision, &ticket)
            .is_err()
    );
    drop(store);
    let store = Store::open(&path, &key, false).unwrap();
    let after = store
        .conversation_page(conversation, None, &ticket)
        .unwrap();
    assert_eq!(
        after
            .messages
            .iter()
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>(),
        ["First question", "First answer"]
    );
    assert_eq!(
        store.source(hit.chunk_id, &ticket).unwrap().document_id,
        doc
    );
    sql(
        &path,
        &key,
        "CREATE TEMP TABLE synthetic_assert(n INTEGER CHECK(n=0)); INSERT INTO synthetic_assert SELECT COUNT(*) FROM citations;",
    );
}

#[test]
fn regeneration_revision_covers_hidden_history_and_revocation_without_deleting() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let key = [65; 32];
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, true).unwrap();
    let conversation = store
        .create_conversation("Paged regeneration", &ticket)
        .unwrap();
    for n in 0..31 {
        store
            .append_user_message(conversation, &format!("Question {n}"), &ticket)
            .unwrap();
        store
            .append_assistant_message(conversation, &format!("Answer {n}"), &[], &ticket)
            .unwrap();
    }
    let page = store
        .conversation_page(conversation, None, &ticket)
        .unwrap();
    assert!(page.has_older);
    let user = page.messages[48].id;
    let assistant = page.messages[49].id;
    let old = page.revision.unwrap();
    assert!(
        store
            .conversation_page(conversation, Some(page.messages[0].id), &ticket)
            .unwrap()
            .revision
            .is_none()
    );
    sql(
        &path,
        &key,
        "UPDATE messages SET content='Changed stored prefix' WHERE id=2;",
    );
    assert!(
        store
            .delete_latest_turn(conversation, user, assistant, &old, &ticket)
            .is_err()
    );
    let revised = store
        .conversation_page(conversation, None, &ticket)
        .unwrap()
        .revision
        .unwrap();
    assert_ne!(old, revised);
    let other = store.create_conversation("Other", &ticket).unwrap();
    assert!(
        store
            .delete_latest_turn(other, user, assistant, &revised, &ticket)
            .is_err()
    );
    store
        .append_user_message(conversation, "Newer incomplete question", &ticket)
        .unwrap();
    assert!(
        store
            .delete_latest_turn(conversation, user, assistant, &revised, &ticket)
            .is_err()
    );
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(matches!(
        store.delete_latest_turn(conversation, user, assistant, &revised, &cancelled),
        Err(loklm_core::Error::Revoked)
    ));
    assert_eq!(
        store
            .conversation_page(conversation, None, &ticket)
            .unwrap()
            .conversation
            .message_count,
        63
    );
    sessions.revoke();
    assert!(matches!(
        store.delete_latest_turn(conversation, user, assistant, &revised, &ticket),
        Err(loklm_core::Error::Revoked)
    ));
}

#[test]
fn oversized_regeneration_snapshot_keeps_history_readable_and_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let key = [66; 32];
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let store = Store::open(&path, &key, true).unwrap();
    sql(
        &path,
        &key,
        "INSERT INTO conversations(id,title) VALUES(1,'Bounded preflight'); WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<16385) INSERT INTO messages(conversation_id,role,content) SELECT 1,'assistant','Synthetic' FROM n;",
    );
    let page = store.conversation_page(1, None, &ticket).unwrap();
    assert_eq!(page.conversation.message_count, 16385);
    assert_eq!(page.messages.len(), 50);
    assert!(page.revision.is_none());
}

#[test]
fn encrypted_turns_keep_only_persisted_citations_and_rollback_partial_answers() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let t = sessions.ticket().unwrap();
    let key = [61; 32];
    let mut store = Store::open(&path, &key, true).unwrap();
    let doc = store
        .import_text(
            "synthetic://berlin.md",
            "Berlin",
            "Berlin code ALPHA-47.",
            &t,
        )
        .unwrap();
    let source = store.search("Berlin", 8, &t).unwrap().remove(0);
    let conversation = store
        .create_conversation("Bilingual conversation", &t)
        .unwrap();
    store
        .append_user_message(conversation, "What is the Berlin code?", &t)
        .unwrap();
    let answer = format!("ALPHA-47 [doc:{doc}, chunk:{}]", source.chunk_id);
    sql(
        &path,
        &key,
        "CREATE TRIGGER synthetic_citation_failure BEFORE INSERT ON citations BEGIN SELECT RAISE(ABORT,'synthetic citation storage failure'); END;",
    );
    assert!(
        store
            .append_assistant_message(conversation, &answer, std::slice::from_ref(&source), &t)
            .is_err()
    );
    assert_eq!(
        store
            .conversation_page(conversation, None, &t)
            .unwrap()
            .messages
            .len(),
        1
    );
    sql(&path, &key, "DROP TRIGGER synthetic_citation_failure;");
    let mut wrong = source.clone();
    wrong.document_id += 1;
    let wrong_answer = format!(
        "ALPHA-47 [doc:{}, chunk:{}]",
        wrong.document_id, wrong.chunk_id
    );
    assert!(
        store
            .append_assistant_message(conversation, &wrong_answer, &[wrong], &t)
            .is_err()
    );
    assert_eq!(
        store
            .conversation_page(conversation, None, &t)
            .unwrap()
            .messages
            .len(),
        1
    );
    store
        .append_assistant_message(conversation, &answer, std::slice::from_ref(&source), &t)
        .unwrap();
    store
        .append_assistant_message(
            conversation,
            &format!("Literal only: `{answer}`"),
            std::slice::from_ref(&source),
            &t,
        )
        .unwrap();
    let page = store.conversation_page(conversation, None, &t).unwrap();
    assert_eq!(page.messages[1].citations.len(), 1);
    assert_eq!(page.messages[1].hits[0].text, source.text);
    assert!(page.messages[2].citations.is_empty());
    assert!(page.messages[2].hits.is_empty());
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(
        store
            .append_user_message(conversation, "Cancelled", &cancelled)
            .is_err()
    );
    assert!(store.remove_conversation(conversation, &cancelled).is_err());
    assert!(
        store
            .conversation_page(conversation, None, &cancelled)
            .is_err()
    );
    drop(store);
    let mut store = Store::open(&path, &key, false).unwrap();
    assert_eq!(
        store.conversation_history(conversation, &t).unwrap().len(),
        3
    );
    store.remove_document(doc, &t).unwrap();
    let page = store.conversation_page(conversation, None, &t).unwrap();
    assert_eq!(page.messages[1].content, answer);
    assert!(page.messages[1].hits.is_empty());
    assert!(page.messages[1].citations.is_empty());
    let next = store
        .import_text(
            "synthetic://berlin.md",
            "New revision",
            "Berlin code BETA-49.",
            &t,
        )
        .unwrap();
    assert_ne!(next, doc);
    assert!(
        store
            .conversation_page(conversation, None, &t)
            .unwrap()
            .messages[1]
            .citations
            .is_empty()
    );
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(8).any(|b| b == b"ALPHA-47"));
    sessions.revoke();
    assert!(store.conversation_page(conversation, None, &t).is_err());
    assert!(
        store
            .rename_conversation(conversation, "Denied", &t)
            .is_err()
    );
}

#[test]
fn conversation_and_message_pages_are_ordered_scoped_and_deletion_preserves_sources() {
    let root = tempfile::tempdir().unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let t = sessions.ticket().unwrap();
    let mut store = Store::open(&root.path().join("one.db"), &[62; 32], true).unwrap();
    let id = store.create_conversation("First", &t).unwrap();
    store
        .import_text(
            "synthetic://retained.txt",
            "Retained",
            "Source stays after chat deletion",
            &t,
        )
        .unwrap();
    for n in 0..60 {
        store
            .append_user_message(id, &format!("Question {n}"), &t)
            .unwrap();
    }
    let page = store.conversation_page(id, None, &t).unwrap();
    assert_eq!(page.conversation.message_count, 60);
    assert_eq!(page.messages.len(), 50);
    assert_eq!(page.messages[0].content, "Question 10");
    assert_eq!(page.messages[49].content, "Question 59");
    assert!(page.has_older);
    assert!(page.is_latest);
    let older = store
        .conversation_page(id, Some(page.messages[0].id), &t)
        .unwrap();
    assert_eq!(older.messages.len(), 10);
    assert_eq!(older.messages[0].content, "Question 0");
    assert!(!older.has_older);
    for n in 0..54 {
        store
            .create_conversation(&format!("Other {n}"), &t)
            .unwrap();
    }
    let list = store.conversations(0, &t).unwrap();
    assert_eq!(list.total, 55);
    assert_eq!(list.items.len(), 50);
    let rest = store.conversations(50, &t).unwrap();
    assert_eq!(rest.items.len(), 5);
    assert!(
        rest.items
            .iter()
            .all(|c| list.items.iter().all(|p| p.id != c.id))
    );
    assert!(store.conversations(usize::MAX, &t).is_err());
    store.rename_conversation(id, "Renamed", &t).unwrap();
    assert_eq!(
        store
            .conversation_page(id, None, &t)
            .unwrap()
            .conversation
            .title
            .as_deref(),
        Some("Renamed")
    );
    let mut other = Store::open(&root.path().join("two.db"), &[63; 32], true).unwrap();
    let other_id = other.create_conversation("Other workspace", &t).unwrap();
    assert_eq!(other_id, id);
    other
        .append_user_message(other_id, "Other workspace private message", &t)
        .unwrap();
    assert_eq!(
        other
            .conversation_page(other_id, None, &t)
            .unwrap()
            .messages
            .len(),
        1
    );
    store.remove_conversation(id, &t).unwrap();
    store.remove_conversation(id, &t).unwrap();
    assert!(store.conversation_page(id, None, &t).is_err());
    assert_eq!(
        other
            .conversation_page(other_id, None, &t)
            .unwrap()
            .messages
            .len(),
        1
    );
    assert_eq!(store.search("Source", 8, &t).unwrap().len(), 1);
    assert!(store.append_user_message(id, "Removed parent", &t).is_err());
}

#[test]
fn original_electron_history_and_citation_rows_are_read_without_rewriting() {
    let f: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/synthetic-credentials.json")).unwrap();
    let vault = Vault::decode(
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
    let t = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, false).unwrap();
    let list = store.conversations(0, &t).unwrap();
    assert_eq!(list.total, 1);
    let page = store.conversation_page(list.items[0].id, None, &t).unwrap();
    assert_eq!(
        page.conversation.title.as_deref(),
        Some("Synthetic citations")
    );
    assert_eq!(page.messages[0].content, "What is the code?");
    assert_eq!(page.messages[1].content, "ALPHA-47 [1]");
    // Legacy numbered text stays verbatim. Its persisted source remains available
    // through the separate saved-source list; no guessed inline alias is added.
    assert_eq!(page.messages[1].hits.len(), 1);
    assert!(page.messages[1].citations.is_empty());
    assert_eq!(page.messages[1].hits[0].page_from, Some(2));
    assert_eq!(
        page.conversation.active_document_ids,
        vec![page.messages[1].hits[0].document_id]
    );
    store
        .rename_conversation(page.conversation.id, "Original renamed", &t)
        .unwrap();
    drop(store);
    let store = Store::open(&path, &key, false).unwrap();
    let reopened = store.conversation_page(list.items[0].id, None, &t).unwrap();
    assert_eq!(reopened.messages[1].content, "ALPHA-47 [1]");
    assert_eq!(reopened.messages[1].hits.len(), 1);
}
