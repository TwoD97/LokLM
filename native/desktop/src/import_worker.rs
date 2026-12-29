//! One consumer per runtime. The encrypted queue and missing vector rows are
//! the restart checkpoints. Never keep a Store or a model across a yield.
use super::*;

impl Runtime {
    pub(super) fn process_imports(
        &self,
        workspace: u64,
        ticket: &Ticket,
        job: &index_activity::Job<'_>,
    ) -> Result<Value> {
        let acquire = || {
            ticket.check()?;
            let live = self.live.lock().map_err(|_| Error::Revoked)?;
            ticket.check()?;
            Self::require_workspace(&live, workspace)?;
            Ok::<_, Error>(live)
        };
        let mut errors = Vec::new();
        let mut done = 0;
        let mut plan = None;
        while !job.stopped() {
            let mut live = acquire()?;
            let store = live.store.as_ref().ok_or(Error::Revoked)?;
            if let Some(work) = store.next_import(ticket)? {
                let options = live.vault.as_ref().ok_or(Error::Revoked)?.chunk_options()?;
                drop(live);
                let revision = &work.revision;
                job.importing(workspace, revision.title(), 0, None);
                let parsed = document_revisions::parse(
                    &work.bytes,
                    revision
                        .mime_type()
                        .ok_or(Error::Invalid("Missing import type".into()))?,
                    options,
                    ticket,
                );
                let mut live = acquire()?;
                if job.stopped() {
                    break;
                }
                let store = live.store.as_mut().ok_or(Error::Revoked)?;
                let result = parsed.and_then(|chunks| {
                    store.revise_document(
                        revision,
                        RevisionMode::Reindex,
                        RevisionInput {
                            source_bytes: &work.bytes,
                            chunks: Some(&chunks),
                            source_mtime: revision.source_mtime(),
                        },
                        ticket,
                    )
                });
                match result {
                    Ok(_) => plan = None,
                    Err(Error::Revoked) => return Err(Error::Revoked),
                    Err(error @ (Error::Invalid(_) | Error::Io(_) | Error::Unsupported(_))) => {
                        // Deletion or manual replacement wins over a late parser.
                        if store
                            .next_import(ticket)?
                            .is_some_and(|next| next.revision.digest() == revision.digest())
                        {
                            store.fail_import(revision, ticket)?;
                            errors.push(json!({"workspace":workspace,"error":format!("{} · {error}",revision.title())}));
                        }
                    }
                    Err(error) => return Err(error),
                }
                continue;
            }
            if quiz::busy(self)
                || live
                    .generator
                    .as_ref()
                    .is_some_and(|model| Arc::strong_count(model) > 1)
            {
                drop(live);
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            // The inference layer serializes GPU calls. Retain the selected model
            // only for this passage, without blocking navigation, chat or import.
            let embedder = live.embedder.clone();
            let Live { vault, store, .. } = &mut *live;
            let Some(model) = embedding_provider::Embedder::selected(
                vault.as_ref().ok_or(Error::Revoked)?,
                embedder.as_deref(),
            )?
            else {
                break;
            };
            let store = store.as_mut().ok_or(Error::Revoked)?;
            let fingerprint = model.fingerprint()?;
            if plan.as_ref().is_none_or(|(key, _)| key != &fingerprint) {
                store.initialize_native_index(ticket)?;
                let Some(count) =
                    store.preflight_pending_count(&fingerprint, ticket, || job.stopped())?
                else {
                    break;
                };
                if count == 0 {
                    break;
                }
                plan = Some((fingerprint.clone(), done + count));
                job.importing(workspace, "", done, Some(done + count));
            }
            let Some(chunk) = store.pending_vectors(&fingerprint, 1, ticket)?.pop() else {
                break;
            };
            if job.stopped() {
                break;
            }
            let input = store.embedding_input(chunk.chunk_id, ticket)?;
            drop(live);
            let vector = model.embed(&input.model_text()?, false, false, ticket)?;
            if job.stopped() {
                break;
            }
            let mut live = acquire()?;
            // A provider switch, deletion, manual index or revision may have
            // completed during decode. Only publish to the same pending input.
            let current = embedding_provider::Embedder::selected(
                live.vault.as_ref().ok_or(Error::Revoked)?,
                live.embedder.as_deref(),
            )?;
            if current
                .as_ref()
                .map(|m| m.fingerprint())
                .transpose()?
                .as_ref()
                != Some(&fingerprint)
            {
                break;
            }
            let store = live.store.as_mut().ok_or(Error::Revoked)?;
            if store
                .pending_vectors(&fingerprint, 1, ticket)?
                .first()
                .is_none_or(|next| next.chunk_id != chunk.chunk_id)
            {
                plan = None;
                continue;
            }
            store.put_provider_vector_for_input(
                &input,
                &fingerprint,
                &vector,
                model.dimensions(),
                ticket,
            )?;
            done += 1;
            job.importing(
                workspace,
                &chunk.title,
                done,
                plan.as_ref().map(|(_, total)| (*total).max(done)),
            );
            drop(live);
            // Give waiting foreground requests a turn between model calls.
            std::thread::sleep(Duration::from_millis(2));
        }
        ticket.check()?;
        Ok(json!({"embedding_backfill":errors,"index_stopped":job.stopped(),"passages":done}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Weak;

    fn fixture() -> (tempfile::TempDir, Arc<Runtime>, u64, Ticket) {
        let dir = tempfile::tempdir().unwrap();
        let runtime = Arc::new(Runtime::new(dir.path().into()));
        runtime.sessions.publish(0).unwrap();
        let ticket = runtime.sessions.ticket().unwrap();
        let mut vault = Vault::create(
            "Synthetic",
            b"Synthetic-Password-42!",
            b"synthetic recovery for import queue tests",
        )
        .unwrap();
        let workspace = vault.add_workspace("Library").unwrap();
        let mut store =
            Runtime::workspace_database(dir.path(), &vault, workspace, &ticket, true).unwrap();
        for n in 0..40 {
            let path = format!("document-{n}.txt");
            store
                .enqueue_import(
                    &path,
                    &path,
                    "text/plain",
                    format!("orchard {n}").as_bytes(),
                    None,
                    &ticket,
                )
                .unwrap();
        }
        let mut live = runtime.live.lock().unwrap();
        live.workspace = Some(workspace);
        live.vault = Some(vault);
        live.store = Some(store);
        drop(live);
        (dir, runtime, workspace, ticket)
    }

    fn interrupt(
        runtime: Weak<Runtime>,
        action: impl Fn(&Runtime) + Send + Sync + 'static,
    ) -> tauri::ipc::Channel<Value> {
        tauri::ipc::Channel::new(move |_| {
            let runtime = runtime.upgrade().unwrap();
            // The stream callback can take Live while parsing is dispatched.
            assert!(runtime.live.try_lock().is_ok());
            action(&runtime);
            Ok(())
        })
    }

    #[test]
    fn forty_queued_sources_resume_after_switch_and_revoke() {
        let (_dir, runtime, workspace, ticket) = fixture();
        let slot = &runtime.index_activity;
        let switch = interrupt(Arc::downgrade(&runtime), |r| {
            r.live.lock().unwrap().workspace = None
        });
        let job = index_activity::Job::register(slot, Some(switch)).unwrap();
        assert!(matches!(
            runtime.process_imports(workspace, &ticket, &job),
            Err(Error::Revoked)
        ));
        runtime.live.lock().unwrap().workspace = Some(workspace);
        let revoke = interrupt(Arc::downgrade(&runtime), |r| r.sessions.revoke());
        let job = index_activity::Job::register(slot, Some(revoke)).unwrap();
        assert!(matches!(
            runtime.process_imports(workspace, &ticket, &job),
            Err(Error::Revoked)
        ));
        runtime.sessions.publish(runtime.sessions.epoch()).unwrap();
        let ticket = runtime.sessions.ticket().unwrap();
        let job = index_activity::Job::register(slot, None).unwrap();
        let check = |pending| {
            let live = runtime.live.lock().unwrap();
            let store = live.store.as_ref().unwrap();
            assert_eq!(store.pending_import_count(&ticket).unwrap(), pending);
            let docs = store.list(&ticket).unwrap();
            assert_eq!(docs.len(), 40);
            assert!(
                docs.iter()
                    .all(|doc| doc.chunk_count == if pending == 0 { 1 } else { 0 })
            );
        };
        check(40);
        for _ in 0..2 {
            let result = runtime.process_imports(workspace, &ticket, &job).unwrap();
            assert_eq!(result["embedding_backfill"], json!([]));
            check(0);
        }
    }

    #[test]
    fn slow_provider_releases_workspace_and_only_missing_vectors_resume() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let (dir, runtime, workspace, ticket) = fixture();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let path = dir.path().join("loklm.vault");
        {
            let mut live = runtime.live.lock().unwrap();
            let vault = live.vault.as_mut().unwrap();
            let mut settings = vault.provider_settings().unwrap();
            settings.base_url = format!("http://{}", listener.local_addr().unwrap());
            vault
                .save_provider_settings(settings, None, &path, &ticket)
                .unwrap();
            vault
                .save_ollama_embedding_selection(Some(("synthetic", 3)), &path, &ticket)
                .unwrap();
        }
        let weak = Arc::downgrade(&runtime);
        let server = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_secs(30);
            for n in 0..40 {
                let mut stream = loop {
                    if let Ok((stream, _)) = listener.accept() {
                        break stream;
                    }
                    assert!(Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(5));
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = [0; 4096];
                let read = stream.read(&mut bytes).unwrap();
                assert!(read > 0);
                let runtime = weak.upgrade().unwrap();
                let live = runtime
                    .live
                    .try_lock()
                    .expect("embedding held the workspace");
                let store = live.store.as_ref().unwrap();
                assert_eq!(
                    store
                        .stored_native_vectors(&runtime.sessions.ticket().unwrap())
                        .unwrap(),
                    n
                );
                drop(live);
                let body = r#"{"embeddings":[[1,0,0]]}"#;
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let slot = &runtime.index_activity;
        let worker = runtime.clone();
        let stream = tauri::ipc::Channel::new(move |frame| {
            if let tauri::ipc::InvokeResponseBody::Json(body) = frame {
                let event: Value = serde_json::from_str(&body).unwrap();
                if event["done"] == 5 {
                    worker
                        .index_activity
                        .lock()
                        .unwrap()
                        .stop(event["operation"].as_u64().unwrap())
                        .unwrap();
                }
            }
            Ok(())
        });
        let job = index_activity::Job::register(slot, Some(stream)).unwrap();
        let reply = runtime.process_imports(workspace, &ticket, &job).unwrap();
        assert_eq!(reply["index_stopped"], true);
        assert_eq!(reply["passages"], 5);
        let job = index_activity::Job::register(slot, None).unwrap();
        let reply = runtime.process_imports(workspace, &ticket, &job).unwrap();
        assert_eq!(reply["passages"], 35);
        server.join().unwrap();
        assert_eq!(
            runtime.process_imports(workspace, &ticket, &job).unwrap()["passages"],
            0
        );
        let live = runtime.live.lock().unwrap();
        let store = live.store.as_ref().unwrap();
        assert_eq!(store.stored_native_vectors(&ticket).unwrap(), 40);
        assert_eq!(store.list(&ticket).unwrap().len(), 40);
    }
}
