//! Coalesce multiple imports into one stream without taking foreground busy.
//! Clearing the workspace invalidates even a late reply after switching back.
use super::*;

pub fn schedule(ui: Ui, reply: &Value) {
    if !ui.activity.importing.get_untracked()
        && reply["pending_imports"].as_u64().is_some_and(|n| n > 0)
        && (!ui.activity.paused.get_untracked() || reply["import_failures"].is_array())
    {
        ui.activity.paused.set(false);
        ui.activity.pending_imports.set(true);
    }
}

pub fn listen(ui: Ui) {
    let a = ui.activity;
    Effect::new(move |_| {
        if ui.busy.get() || a.importing.get() || !a.pending_imports.get() {
            return;
        }
        let workspace = ui.workspace();
        let epoch = ui.status.with_untracked(|s| s["epoch"].clone());
        if !workspace.is_u64() || !epoch.is_u64() {
            return;
        }
        a.importing.set(true);
        a.pending_imports.set(false);
        let serial = a.import_serial.get_untracked();
        let current = move || a.import_serial.try_get_untracked() == Some(serial);
        spawn_local(async move {
            let result = request_stream(
                json!({"action":"process_imports","workspace":workspace,"epoch":epoch}),
                move |part| {
                    if current()
                        && !matches!(a.task.get_untracked(), "index" | "save_ollama_embedder")
                        && let Ok(event) = serde_wasm_bindgen::from_value::<Value>(part)
                    {
                        a.progress(&event);
                    }
                },
            )
            .await;
            if !current() {
                return;
            }
            if !matches!(a.task.get_untracked(), "index" | "save_ollama_embedder") {
                a.finish(&result, false);
            }
            if result.as_ref().is_ok_and(|v| v["index_stopped"] == true) {
                a.paused.set(true);
                a.pending_imports.set(false);
                ui.message.set(
                    if translation::language(ui) == "de" {
                        "Indexierung gestoppt. Fertige Abschnitte bleiben erhalten."
                    } else {
                        "Indexing stopped. Completed passages are kept."
                    }
                    .into(),
                );
            }
            // Read only the document list. Never replace chat, drafts, or an active search.
            if let Ok(value) =
                request(json!({"action":"refresh_workspace","workspace":workspace})).await
                && current()
                && let Some(docs) = value["documents"].as_array()
            {
                ui.docs.set(docs.clone());
                if !a.paused.get_untracked()
                    && result.is_ok()
                    && value["pending_imports"].as_u64().is_some_and(|n| n > 0)
                {
                    a.pending_imports.set(true);
                }
            }
            if current() {
                a.importing.set(false);
            }
        });
    });
}
