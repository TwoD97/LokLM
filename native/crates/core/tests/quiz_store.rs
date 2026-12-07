#![cfg(feature = "storage")]
use loklm_core::{quiz, session::Sessions, store::Store};
use sha2::{Digest, Sha256};

const ORIGINAL: &[u8] = include_bytes!(
    "../../../../docs/migration/evidence/quiz-workspace-reference-20261201-r2/original-quiz.db"
);
fn session() -> Sessions {
    let s = Sessions::default();
    s.publish(s.epoch()).unwrap();
    s
}
fn sql(path: &std::path::Path, statement: &str) {
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher';PRAGMA key=\"x'{}'\";PRAGMA foreign_keys=ON;{statement}",
        "42".repeat(32)
    ))
    .unwrap();
}
fn questions() -> Vec<quiz::UnitQuestion> {
    vec![quiz::UnitQuestion {
        question: quiz::Question {
            stem: "When does ALPHA-47 start?".into(),
            options: ["Monday", "Tuesday", "Wednesday", "Friday"].map(str::to_string),
            correct_index: 0,
            explanation: "The synthetic source says Monday.".into(),
            source_chunk_ids: vec![1],
        },
        theme_title: "Timing".into(),
    }]
}

#[test]
fn original_encrypted_capture_roundtrips_and_completed_submission_is_atomic() {
    assert_eq!(
        hex::encode(Sha256::digest(ORIGINAL)),
        "60bf2f2d25b8d435ae738237bd72b64b00a9487a136613140004ae0d988ddf33"
    );
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    std::fs::write(&path, ORIGINAL).unwrap();
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[0x42; 32], false).unwrap();
    let full = store.quiz_get(1, &ticket).unwrap();
    assert_eq!(full.deck.name, "Synthetic ALPHA-47");
    assert_eq!(full.questions.len(), 2);
    let old_history = store.quiz_attempts(1, 0, &ticket).unwrap();
    assert_eq!(old_history["total"], 2);
    assert!(
        old_history["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["answers"].as_array().unwrap().is_empty())
    );
    let start = store
        .quiz_start_attempt(1, &full.revision, &ticket)
        .unwrap();
    let answers = full
        .questions
        .iter()
        .rev()
        .map(|q| quiz::SubmittedAnswer {
            question_id: q.id,
            selected_index: q.correct_index,
        })
        .collect::<Vec<_>>();
    for wrong in [
        vec![],
        vec![answers[0].clone()],
        vec![answers[0].clone(), answers[0].clone()],
        vec![
            quiz::SubmittedAnswer {
                question_id: 999,
                selected_index: 0,
            },
            answers[1].clone(),
        ],
        vec![
            quiz::SubmittedAnswer {
                question_id: answers[0].question_id,
                selected_index: 4,
            },
            answers[1].clone(),
        ],
    ] {
        assert!(
            store
                .quiz_finish_attempt(1, start.attempt.id, &full.revision, &wrong, &ticket)
                .is_err()
        );
        assert_eq!(store.quiz_attempts(1, 0, &ticket).unwrap(), old_history);
    }
    let done = store
        .quiz_finish_attempt(1, start.attempt.id, &full.revision, &answers, &ticket)
        .unwrap();
    assert_eq!(done.score, Some(2));
    let repeated = store
        .quiz_finish_attempt(1, start.attempt.id, &full.revision, &answers, &ticket)
        .unwrap();
    assert_eq!(
        serde_json::to_value(&done).unwrap(),
        serde_json::to_value(repeated).unwrap()
    );
    let mut changed = answers.clone();
    changed[0].selected_index = (changed[0].selected_index + 1) % 4;
    assert!(
        store
            .quiz_finish_attempt(1, start.attempt.id, &full.revision, &changed, &ticket)
            .is_err()
    );
    drop(store);
    let store = Store::open(&path, &[0x42; 32], false).unwrap();
    assert_eq!(store.quiz_attempts(1, 0, &ticket).unwrap()["total"], 3);
    assert_eq!(store.quiz_get(1, &ticket).unwrap().revision, full.revision);
    // Legacy two-option record remains readable, but new four-option attempts refuse it.
    assert_eq!(
        store.quiz_get(2, &ticket).unwrap().questions[0]
            .options
            .len(),
        2
    );
}

#[test]
fn automatic_and_translated_decks_use_their_persisted_language_in_both_prompts() {
    let root = tempfile::tempdir().unwrap();
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&root.path().join("meta.db"), &[0x42; 32], true).unwrap();

    for (source_language, text) in [
        ("en", "The code ALPHA-47 starts Monday."),
        ("de", "Das Projekt BETA-62 beginnt am Mittwoch."),
    ] {
        let document = store
            .import_text(
                &format!("synthetic://{source_language}.md"),
                "Synthetic",
                text,
                &ticket,
            )
            .unwrap();
        let other_language = if source_language == "en" { "de" } else { "en" };
        for (request, expected) in [("auto", source_language), (other_language, other_language)] {
            let created = store
                .quiz_create("Language test", &[document], request, &ticket)
                .unwrap();
            let generation = store
                .quiz_begin_generation(created.deck.id, &created.revision, &ticket)
                .unwrap();
            let deck = &generation.view().deck;
            assert_eq!(deck.language, expected);
            let plan = quiz::plan_quiz(generation.material().documents()).unwrap();
            let prompts = quiz::prepare_unit(deck.output_language().unwrap(), &plan.units[0])
                .unwrap()
                .unwrap();
            let (system_start, prompt_start) = if expected == "en" {
                ("You are LokLM", "Write multiple-choice questions")
            } else {
                ("Du bist LokLM", "Du schreibst Multiple-Choice-Fragen")
            };
            assert!(prompts.system_prompt.starts_with(system_start));
            let exact_identifier_rule = if expected == "en" {
                "Copy names and identifiers exactly"
            } else {
                "Übernimm Namen und Kennungen genau"
            };
            assert!(prompts.system_prompt.contains(exact_identifier_rule));
            assert!(prompts.prompt.starts_with(prompt_start));
            assert!(prompts.prompt.contains(text));
        }
    }
}

#[test]
fn publication_rolls_back_faults_and_rejects_source_or_connection_changes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[0x42; 32], true).unwrap();
    let document = store
        .import_text(
            "synthetic://alpha.md",
            "Synthetic material",
            "The code ALPHA-47 starts Monday.",
            &ticket,
        )
        .unwrap();
    let deck = store
        .quiz_create("Quiz", &[document], "auto", &ticket)
        .unwrap();
    let generation = store
        .quiz_begin_generation(deck.deck.id, &deck.revision, &ticket)
        .unwrap();
    let mut accepted = questions();
    accepted[0].theme_title = quiz::plan_quiz(generation.material().documents())
        .unwrap()
        .units[0]
        .title
        .clone();
    accepted[0].question.source_chunk_ids = vec![generation.material().documents()[0].chunks[0].id];
    sql(
        &path,
        "CREATE TRIGGER reject_ready BEFORE UPDATE OF status ON quiz_decks WHEN NEW.status='ready' BEGIN SELECT RAISE(ABORT,'injected');END;",
    );
    assert!(
        store
            .quiz_complete_generation(&generation, &accepted, &ticket)
            .is_err()
    );
    assert_eq!(
        store.quiz_get(deck.deck.id, &ticket).unwrap().revision,
        deck.revision
    );
    sql(&path, "DROP TRIGGER reject_ready;");
    let foreign = root.path().join("other.db");
    let mut other = Store::open(&foreign, &[0x42; 32], true).unwrap();
    assert!(
        other
            .quiz_complete_generation(&generation, &accepted, &ticket)
            .is_err()
    );
    sql(&path, "UPDATE chunks SET text='Changed source' WHERE id=1;");
    assert!(
        store
            .quiz_complete_generation(&generation, &accepted, &ticket)
            .is_err()
    );
    assert_eq!(
        store.quiz_get(deck.deck.id, &ticket).unwrap().revision,
        deck.revision
    );
    store
        .quiz_fail_generation(&generation, "Source changed", &ticket)
        .unwrap();
    let failed = store.quiz_get(deck.deck.id, &ticket).unwrap();
    assert_eq!(failed.deck.status, "failed");
    let retried = store
        .quiz_retry(deck.deck.id, &failed.revision, &ticket)
        .unwrap();
    let next = store
        .quiz_begin_generation(deck.deck.id, &retried.revision, &ticket)
        .unwrap();
    let done = store
        .quiz_complete_generation(&next, &accepted, &ticket)
        .unwrap();
    assert_eq!(done.deck.question_count, 1);
    assert!(
        store
            .quiz_fail_generation(&generation, "late old failure", &ticket)
            .is_err()
    );
    assert_eq!(
        store.quiz_get(deck.deck.id, &ticket).unwrap().deck.status,
        "ready"
    );
}

#[test]
fn cancellation_stale_finish_delete_and_workspace_ids_do_not_authorize_mutations() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    std::fs::write(&path, ORIGINAL).unwrap();
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[0x42; 32], false).unwrap();
    let view = store.quiz_get(1, &ticket).unwrap();
    let attempt = store
        .quiz_start_attempt(1, &view.revision, &ticket)
        .unwrap();
    let answers = view
        .questions
        .iter()
        .map(|q| quiz::SubmittedAnswer {
            question_id: q.id,
            selected_index: q.correct_index,
        })
        .collect::<Vec<_>>();
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(
        store
            .quiz_finish_attempt(1, attempt.attempt.id, &view.revision, &answers, &cancelled)
            .is_err()
    );
    assert!(store.quiz_delete(1, &view.revision, &cancelled).is_err());
    assert!(
        store
            .quiz_finish_attempt(2, attempt.attempt.id, &view.revision, &answers, &ticket)
            .is_err()
    );
    sql(
        &path,
        "UPDATE quiz_questions SET explanation='Changed explanation' WHERE deck_id=1 AND ordinal=0;",
    );
    assert!(
        store
            .quiz_finish_attempt(1, attempt.attempt.id, &view.revision, &answers, &ticket)
            .is_err()
    );
    let current = store.quiz_get(1, &ticket).unwrap();
    store.quiz_delete(1, &current.revision, &ticket).unwrap();
    assert!(store.quiz_get(1, &ticket).is_err());
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(&format!(
        "PRAGMA cipher='sqlcipher';PRAGMA key=\"x'{}'\";",
        "42".repeat(32)
    ))
    .unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM quiz_attempts WHERE deck_id=1",
            [],
            |r| r.get::<_, usize>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM quiz_questions WHERE deck_id=1",
            [],
            |r| r.get::<_, usize>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn generation_identity_survives_neither_retry_nor_delete_recreate() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[0x42; 32], true).unwrap();
    let doc = store
        .import_text(
            "synthetic://aba.md",
            "Synthetic material",
            "The code ALPHA-47 starts Monday.",
            &ticket,
        )
        .unwrap();
    let first = store.quiz_create("ABA", &[doc], "en", &ticket).unwrap();
    let old = store
        .quiz_begin_generation(first.deck.id, &first.revision, &ticket)
        .unwrap();
    assert!(
        store
            .quiz_begin_generation(first.deck.id, &first.revision, &ticket)
            .is_err()
    );
    let mut accepted = questions();
    accepted[0].theme_title = quiz::plan_quiz(old.material().documents()).unwrap().units[0]
        .title
        .clone();
    accepted[0].question.source_chunk_ids = vec![old.material().documents()[0].chunks[0].id];
    store.quiz_fail_generation(&old, "failed", &ticket).unwrap();
    let failed = store.quiz_get(first.deck.id, &ticket).unwrap();
    let retry = store
        .quiz_retry(first.deck.id, &failed.revision, &ticket)
        .unwrap();
    assert_eq!(
        retry.revision, first.revision,
        "This is the actual content-digest ABA"
    );
    let current = store
        .quiz_begin_generation(first.deck.id, &retry.revision, &ticket)
        .unwrap();
    assert!(
        store
            .quiz_complete_generation(&old, &accepted, &ticket)
            .is_err()
    );
    assert!(
        store
            .quiz_fail_generation(&old, "stale failure", &ticket)
            .is_err()
    );
    assert!(
        store
            .quiz_fail_pending(first.deck.id, &retry.revision, "unowned failure", &ticket)
            .is_err()
    );
    assert_eq!(
        store.quiz_get(first.deck.id, &ticket).unwrap().revision,
        retry.revision
    );
    store
        .quiz_delete(first.deck.id, &retry.revision, &ticket)
        .unwrap();
    let replacement = store.quiz_create("ABA", &[doc], "en", &ticket).unwrap();
    assert_ne!(
        replacement.deck.id, first.deck.id,
        "Original schema uses AUTOINCREMENT"
    );
    assert!(
        store
            .quiz_complete_generation(&current, &accepted, &ticket)
            .is_err()
    );
    assert!(
        store
            .quiz_fail_generation(&current, "deleted", &ticket)
            .is_err()
    );
    // Explicit synthetic restoration of the same original row proves that even
    // byte-identical metadata cannot resurrect a retired generation identity.
    sql(
        &path,
        &format!(
            "INSERT INTO quiz_decks(id,name,document_ids,question_count,status,language,created_at) VALUES({},'ABA','[{}]',0,'generating','en',{});",
            first.deck.id, doc, first.deck.created_at
        ),
    );
    let restored = store.quiz_get(first.deck.id, &ticket).unwrap();
    assert_eq!(restored.revision, first.revision);
    let fresh = store
        .quiz_begin_generation(first.deck.id, &restored.revision, &ticket)
        .unwrap();
    assert!(
        store
            .quiz_complete_generation(&current, &accepted, &ticket)
            .is_err()
    );
    assert!(
        store
            .quiz_fail_generation(&current, "restored", &ticket)
            .is_err()
    );
    assert_eq!(
        store
            .quiz_complete_generation(&fresh, &accepted, &ticket)
            .unwrap()
            .deck
            .status,
        "ready"
    );
}

#[test]
fn direct_malformed_public_question_inputs_cannot_publish_partial_ready_decks() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[0x42; 32], true).unwrap();
    let doc = store
        .import_text(
            "synthetic://malformed.md",
            "Synthetic material",
            "The code ALPHA-47 starts Monday.",
            &ticket,
        )
        .unwrap();
    let deck = store
        .quiz_create("Validation", &[doc], "en", &ticket)
        .unwrap();
    let generation = store
        .quiz_begin_generation(deck.deck.id, &deck.revision, &ticket)
        .unwrap();
    let mut valid = questions().remove(0);
    valid.theme_title = quiz::plan_quiz(generation.material().documents())
        .unwrap()
        .units[0]
        .title
        .clone();
    valid.question.source_chunk_ids = vec![generation.material().documents()[0].chunks[0].id];
    let cases: Vec<fn(&mut quiz::UnitQuestion)> = vec![
        |q| q.question.options[0] = String::new(),
        |q| q.question.options[1] = q.question.options[0].clone(),
        |q| q.question.options[0] = "x".repeat(141),
        |q| q.question.stem = "x".repeat(221),
        |q| q.question.stem = "short".into(),
        |q| q.question.explanation = " ".repeat(12),
        |q| q.question.explanation = "x".repeat(281),
        |q| q.question.correct_index = 4,
        |q| q.question.source_chunk_ids.clear(),
        |q| q.question.source_chunk_ids.push(999999),
        |q| q.theme_title = "Foreign unit".into(),
        |q| q.question.options[0] = "All of the above".into(),
    ];
    for mutate in cases {
        let mut malformed = valid.clone();
        malformed.question.stem = "Another synthetic question?".into();
        mutate(&mut malformed);
        assert!(
            store
                .quiz_complete_generation(&generation, &[valid.clone(), malformed], &ticket)
                .is_err()
        );
        let actual = store.quiz_get(deck.deck.id, &ticket).unwrap();
        assert!(actual.questions.is_empty());
        assert_eq!(actual.deck.status, "generating");
        assert_eq!(actual.revision, deck.revision);
    }
    let ready = store
        .quiz_complete_generation(&generation, &[valid], &ticket)
        .unwrap();
    assert_eq!(ready.questions.len(), 1);
}

#[test]
fn a_fresh_ticket_cannot_revive_cancelled_generation_publication() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("meta.db");
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &[0x42; 32], true).unwrap();
    let doc = store
        .import_text(
            "synthetic://cancel.md",
            "Synthetic material",
            "The code ALPHA-47 starts Monday.",
            &ticket,
        )
        .unwrap();
    let deck = store
        .quiz_create("Cancellation", &[doc], "en", &ticket)
        .unwrap();
    let generation = store
        .quiz_begin_generation(deck.deck.id, &deck.revision, &ticket)
        .unwrap();
    let mut accepted = questions();
    accepted[0].theme_title = quiz::plan_quiz(generation.material().documents())
        .unwrap()
        .units[0]
        .title
        .clone();
    accepted[0].question.source_chunk_ids = vec![generation.material().documents()[0].chunks[0].id];
    ticket.cancel();
    let cleanup = sessions.ticket().unwrap();
    assert!(
        store
            .quiz_complete_generation(&generation, &accepted, &cleanup)
            .is_err()
    );
    assert!(
        store
            .quiz_get(deck.deck.id, &cleanup)
            .unwrap()
            .questions
            .is_empty()
    );
    store
        .quiz_fail_generation(&generation, "cancelled", &cleanup)
        .unwrap();
    assert_eq!(
        store.quiz_get(deck.deck.id, &cleanup).unwrap().deck.status,
        "failed"
    );
}

/// Scheduled separately: real Argon2 for this committed PUBLIC synthetic vault,
/// never discovery of an installed account or user credentials. Not run by the
/// normal focused storage tests. Output path must not already exist.
#[test]
#[ignore = "Explicit synthetic normal-app fixture preparation; requires an assigned CPU slot and LOKLM_QUIZ_FIXTURE_OUT"]
fn export_synthetic_normal_quiz_fixture() {
    use loklm_core::vault::Vault;
    use serde_json::{Value, json};
    let output = std::path::PathBuf::from(
        std::env::var_os("LOKLM_QUIZ_FIXTURE_OUT")
            .expect("Set a fresh synthetic fixture directory"),
    );
    std::fs::create_dir(&output).expect("Output must be fresh; never overwrite a fixture");
    let original_vault = include_bytes!("fixtures/original-v6.vault");
    let original_db = include_bytes!("fixtures/original-meta.db");
    let credentials: Value =
        serde_json::from_str(include_str!("fixtures/synthetic-credentials.json")).unwrap();
    let vault = Vault::decode(
        original_vault,
        credentials["password"].as_str().unwrap().as_bytes(),
        false,
    )
    .unwrap();
    let workspace = credentials["workspaceId"].as_u64().unwrap();
    let (dir, key) = vault.workspace_key(workspace).unwrap();
    assert_eq!(dir, "ws-1");
    let root = output.join("vault");
    std::fs::create_dir_all(root.join("workspaces").join(&dir)).unwrap();
    std::fs::write(root.join("loklm.vault"), original_vault).unwrap();
    let path = root.join("workspaces").join(&dir).join("meta.db");
    std::fs::write(&path, original_db).unwrap();
    let sessions = session();
    let ticket = sessions.ticket().unwrap();
    let mut store = Store::open(&path, &key, false).unwrap();
    let before = store.list(&ticket).unwrap();
    let document = store
        .import_text(
            "synthetic://quiz-alpha.md",
            "Quiz ALPHA-47",
            "The ALPHA-47 project starts Monday, is checked Tuesday, and finishes Friday.",
            &ticket,
        )
        .unwrap();
    let pending = store
        .quiz_create("Synthetic ALPHA-47", &[document], "en", &ticket)
        .unwrap();
    let generation = store
        .quiz_begin_generation(pending.deck.id, &pending.revision, &ticket)
        .unwrap();
    let plan = quiz::plan_quiz(generation.material().documents()).unwrap();
    let unit = &plan.units[0];
    let mut questions = Vec::new();
    for (stem, index) in [
        ("When does ALPHA-47 start?", 0),
        ("When is ALPHA-47 checked?", 1),
        ("When does ALPHA-47 finish?", 3),
    ] {
        questions.push(quiz::UnitQuestion {
            question: quiz::Question {
                stem: stem.into(),
                options: ["Monday", "Tuesday", "Wednesday", "Friday"].map(str::to_string),
                correct_index: index,
                explanation: "ALPHA-47 starts Monday, is checked Tuesday, and finishes Friday."
                    .into(),
                source_chunk_ids: vec![unit.chunks[0].id],
            },
            theme_title: unit.title.clone(),
        });
    }
    let ready = store
        .quiz_complete_generation(&generation, &questions, &ticket)
        .unwrap();
    let proof = json!({"schema":1,"synthetic":true,"uiLanguage":vault.organizer_preferences().language,"workspace":workspace,"document":document,"ready":ready,"originalDocumentIds":before.iter().map(|d|d.id).collect::<Vec<_>>(),"originalVaultSha256":hex::encode(Sha256::digest(original_vault)),"originalDbSha256":hex::encode(Sha256::digest(original_db)),"scope":"Seeded questions through real encrypted Store publication; no provider/model quality claim"});
    drop(store);
    drop(vault);
    std::fs::write(
        output.join("fixture.json"),
        serde_json::to_vec_pretty(&proof).unwrap(),
    )
    .unwrap();
    let reopened = Store::open(&path, &key, false).unwrap();
    assert_eq!(
        reopened
            .quiz_get(pending.deck.id, &ticket)
            .unwrap()
            .revision,
        ready.revision
    );
    assert_eq!(
        std::fs::read(root.join("loklm.vault")).unwrap(),
        original_vault
    );
}
