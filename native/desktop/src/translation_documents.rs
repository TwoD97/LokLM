//! A picker request borrows the active store or opens a separate, short-lived
//! handle. No selected workspace, conversation, watcher or quiz state is changed.
use super::{
    Error, Live, Path, Request, Result, RevisionInput, RevisionMode, Runtime, Store, Ticket, Value,
    Vault, Zeroizing, embedding_provider, index_activity, json,
};
use std::sync::Mutex;

pub(super) struct Picker<'a> {
    root: &'a Path,
    activity: &'a Mutex<index_activity::Slot>,
    vault: &'a Vault,
    active: Option<u64>,
    store: Option<&'a mut Store>,
    embedder: Option<&'a loklm_inference::Model>,
}

fn choices(rows: Vec<loklm_core::store::Document>) -> Value {
    Value::Array(
        rows.into_iter()
            .map(|doc| json!({"id":doc.id,"title":doc.title}))
            .collect(),
    )
}

impl<'a> Picker<'a> {
    pub(super) fn new(
        root: &'a Path,
        activity: &'a Mutex<index_activity::Slot>,
        live: &'a mut Live,
    ) -> Result<Self> {
        Ok(Self {
            root,
            activity,
            vault: live.vault.as_ref().ok_or(Error::Revoked)?,
            active: live.workspace,
            store: live.store.as_mut(),
            embedder: live.embedder.as_deref(),
        })
    }

    pub(super) fn run(self, request: Request, ticket: &Ticket) -> Result<Value> {
        ticket.check()?;
        let workspace = match &request {
            Request::TranslationDocuments { workspace }
            | Request::TranslationDocumentText { workspace, .. }
            | Request::SaveTranslation { workspace, .. } => *workspace,
            _ => return Err(Error::Revoked),
        };
        let mut temporary;
        let store = if self.active == Some(workspace) {
            self.vault.workspace_key(workspace)?;
            self.store.ok_or(Error::Revoked)?
        } else {
            temporary =
                Runtime::workspace_database(self.root, self.vault, workspace, ticket, false)?;
            &mut temporary
        };
        ticket.check()?;
        match request {
            Request::TranslationDocuments { .. } => {
                let documents = choices(store.list(ticket)?);
                Ok(json!({"workspace":workspace,"documents":documents,"epoch":ticket.epoch()}))
            }
            Request::TranslationDocumentText { document_id, .. } => {
                let (title, text) = store.translation_document_text(document_id, ticket)?;
                Ok(
                    json!({"title":title,"text":text,"document_id":document_id,"workspace":workspace,"epoch":ticket.epoch()}),
                )
            }
            Request::SaveTranslation {
                title,
                text,
                target,
                ..
            } => {
                let text = Zeroizing::new(text);
                if title.encode_utf16().count() > 4096 {
                    return Err(Error::Invalid("Translation title exceeds limit".into()));
                }
                let title = loklm_core::translation::saved_title(&title, &target)
                    .map_err(|e| Error::Invalid(e.to_string()))?;
                // Source commit deliberately precedes indexing. Cancel/lock after
                // this point can suppress the reply but cannot lose the only copy.
                let id = store.create_generated_markdown(&title, &text, ticket)?;
                let indexing = (|| -> Result<()> {
                    let revision = store.document_revision(id, ticket)?;
                    let chunks = self.vault.chunk_options()?.markdown(&text, ticket)?;
                    store.revise_document(
                        &revision,
                        RevisionMode::Reindex,
                        RevisionInput {
                            source_bytes: text.as_bytes(),
                            chunks: Some(&chunks),
                            source_mtime: None,
                        },
                        ticket,
                    )?;
                    Ok(())
                })();
                ticket.check()?;
                // The original import pipeline embeds every saved document. The
                // native app embeds only the new document, and only while an
                // embedding model is already loaded; it never loads one here.
                let embedding = if indexing.is_ok() {
                    embedding_provider::Embedder::selected(self.vault, self.embedder).and_then(
                        |model| {
                            model
                                .as_ref()
                                .map(|model| {
                                    // Translation saves have no Stop channel; only this
                                    // new document is embedded.
                                    let job = index_activity::Job::register(self.activity, None)?;
                                    let mut count = 0;
                                    Runtime::embed_documents(
                                        store, model, workspace, &[id], &job, ticket, &mut count,
                                    )?;
                                    Ok(count)
                                })
                                .transpose()
                        },
                    )
                } else {
                    Ok(None)
                };
                if matches!(embedding, Err(Error::Revoked)) {
                    return Err(Error::Revoked);
                }
                ticket.check()?;
                let message = match (indexing, embedding) {
                    (Err(e), _) => format!("Saved source safely; indexing failed: {e}. Reindex the new document to retry."),
                    (Ok(()), Ok(Some(count))) => format!("Saved as a new document and embedded {count} passages for semantic search."),
                    (Ok(()), Ok(None)) => "Saved as a new document. Load an embedding model and index the workspace to add semantic search.".to_owned(),
                    (Ok(()), Err(e)) => format!("Saved as a new document; embedding failed: {e}. Index the workspace to retry."),
                };
                // A failed list refresh must not turn a committed save into
                // a retryable failure and create duplicate translations.
                let documents = match store.list(ticket) {
                    Ok(rows) if self.active == Some(workspace) => Some(json!(rows)),
                    Ok(rows) => Some(choices(rows)),
                    Err(Error::Revoked) => return Err(Error::Revoked),
                    Err(_) => None,
                };
                let message = if documents.is_none() {
                    format!("{message} Refresh the document list to see the saved translation.")
                } else {
                    message
                };
                Ok(
                    json!({"workspace":workspace,"saved_title":title,"saved_document":id,"documents":documents,
                    "active_workspace":self.active,"message":message,"epoch":ticket.epoch()}),
                )
            }
            _ => Err(Error::Revoked),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;

    #[test]
    fn translation_uses_the_picker_scope_without_replacing_the_active_store() {
        let temp = tempfile::tempdir().unwrap();
        let activity = Mutex::default();
        let root = temp.path();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let mut vault = Vault::create(
            "Synthetic",
            b"Synthetic-Password-42!",
            b"disposable recovery phrase for independent picker fixture",
        )
        .unwrap();
        let a = vault.add_workspace("Active").unwrap();
        let b = vault.add_workspace("Translation").unwrap();
        let missing = vault.add_workspace("Missing").unwrap();
        let mut active = Runtime::workspace_database(root, &vault, a, &ticket, true).unwrap();
        let id = active
            .import_text("one.txt", "Active.txt", "Active only", &ticket)
            .unwrap();
        let mut other = Runtime::workspace_database(root, &vault, b, &ticket, true).unwrap();
        let list = |workspace| Request::TranslationDocuments { workspace };
        let read = |workspace| Request::TranslationDocumentText {
            workspace,
            document_id: id,
        };
        let save = |workspace, title: &str| Request::SaveTranslation {
            workspace,
            title: title.into(),
            text: "Translated copy".into(),
            target: "de".into(),
        };
        let detached = |request| {
            Picker {
                root,
                activity: &activity,
                vault: &vault,
                active: None,
                store: None,
                embedder: None,
            }
            .run(request, &ticket)
        };
        assert_eq!(detached(list(b)).unwrap()["documents"], json!([]));
        assert!(
            detached(read(b))
                .unwrap_err()
                .to_string()
                .contains("Document not found")
        );
        assert_eq!(
            other
                .import_text("two.txt", "Other.txt", "Other only", &ticket)
                .unwrap(),
            id
        );
        drop(other);
        let run_with = |store: &mut Store, request| {
            Picker {
                root,
                activity: &activity,
                vault: &vault,
                active: Some(a),
                store: Some(store),
                embedder: None,
            }
            .run(request, &ticket)
        };
        {
            let mut run = |request| run_with(&mut active, request);
            assert_eq!(run(read(a)).unwrap()["text"], "Active only");
            assert_eq!(run(read(b)).unwrap()["text"], "Other only");
            assert_eq!(
                run(list(b)).unwrap()["documents"],
                json!([{"id":id,"title":"Other.txt"}])
            );
            for unavailable in [missing, u64::MAX] {
                assert!(run(list(unavailable)).is_err());
                assert!(run(read(unavailable)).is_err());
                assert!(run(save(unavailable, "Other.txt")).is_err());
            }
            assert!(
                !root
                    .join("workspaces")
                    .join(format!("ws-{missing}"))
                    .exists()
            );
            assert!(run(save(b, &"x".repeat(4097))).is_err());
            assert_eq!(
                run(list(b)).unwrap()["documents"].as_array().unwrap().len(),
                1
            );
            let saved = run(save(b, "Other.txt")).unwrap();
            assert_eq!(saved["workspace"], b);
            assert_eq!(saved["active_workspace"], a);
            assert_eq!(saved["saved_title"], "Other (de).md");
            assert!(saved["documents"][0].get("source_path").is_none());
            let saved_id = saved["saved_document"].as_i64().unwrap();
            let copy = run(Request::TranslationDocumentText {
                workspace: b,
                document_id: saved_id,
            })
            .unwrap();
            assert_eq!(copy["text"], "Translated copy");
            assert_eq!(
                run(list(b)).unwrap()["documents"].as_array().unwrap().len(),
                2
            );
            assert_eq!(run(read(b)).unwrap()["text"], "Other only");
        }
        assert_eq!(active.list(&ticket).unwrap().len(), 1);
        assert_eq!(
            active.translation_document_text(id, &ticket).unwrap().1,
            "Active only"
        );
        // A Library decision only retires the active workspace's copy. A
        // picker holding the same numeric ID in the other store stays valid.
        let revision = active.document_revision(id, &ticket).unwrap();
        active.mark_document_missing(&revision, &ticket).unwrap();
        let marked = active.document_revision(id, &ticket).unwrap();
        active.remove_missing_document(&marked, &ticket).unwrap();
        {
            let mut run = |request| run_with(&mut active, request);
            assert_eq!(run(list(a)).unwrap()["documents"], json!([]));
            assert!(matches!(run(read(a)), Err(Error::Invalid(_))));
            assert_eq!(run(read(b)).unwrap()["text"], "Other only");
            assert_eq!(
                run(list(b)).unwrap()["documents"].as_array().unwrap().len(),
                2
            );
        }
        vault
            .remove_workspace(b, "Translation", &root.join("loklm.vault"), &ticket)
            .unwrap();
        // The orphan database remains on disk but the manifest no longer grants access.
        let retired = |request| {
            Picker {
                root,
                activity: &activity,
                vault: &vault,
                active: None,
                store: None,
                embedder: None,
            }
            .run(request, &ticket)
        };
        assert!(retired(read(b)).is_err());
        assert!(retired(save(b, "Other.txt")).is_err());
        sessions.revoke();
        for request in [list(a), read(a), save(a, "After lock")] {
            assert!(matches!(retired(request), Err(Error::Revoked)));
        }
    }
}
