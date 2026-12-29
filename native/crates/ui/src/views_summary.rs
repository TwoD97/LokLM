use super::*;

#[component]
pub(super) fn DocumentSummary(ui: Ui, document: RwSignal<Option<(i64, String)>>) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let result = RwSignal::new(None::<Result<String, String>>);
    let revision = RwSignal::new(0u64);
    let german = move || translation::language(ui) == "de";
    let heading = move || {
        let title = document.get().map(|(_, title)| title).unwrap_or_default();
        if german() {
            format!("Zusammenfassung — {title}")
        } else {
            format!("Summary — {title}")
        }
    };
    Effect::new(move |_| {
        let selection = document.get();
        let Some(element) = dialog.get() else { return };
        revision.update(|version| *version = version.wrapping_add(1));
        let Some((id, _)) = selection else {
            if element.open() {
                element.close();
            }
            result.set(None);
            return;
        };
        result.set(None);
        let _ = element.show_modal();
        ui.activity.task.set("summarize_document");
        ui.busy.set(true);
        let view = revision.get_untracked();
        let generation = ui.generation.get_untracked();
        let workspace = ui.workspace();
        spawn_local(async move {
            let response = request(
                json!({"action":"summarize_document","workspace":workspace,"document_id":id}),
            )
            .await;
            if ui.generation.try_get_untracked() != Some(generation) {
                return;
            }
            ui.activity.task.set("");
            ui.busy.set(false);
            if revision.try_get_untracked() == Some(view) {
                result.set(Some(response.and_then(|value| {
                    value["summary"]
                        .as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| "Missing summary response".into())
                })));
            }
        });
    });
    view! {
        <dialog node_ref=dialog class="source-viewer native-reader" aria-labelledby="document-summary-title"
            on:cancel=move|_:web_sys::Event|document.set(None)>
            <header class="source-viewer__header">
                <strong id="document-summary-title">{heading}</strong>
                <button aria-label=move||if german(){"Schließen"}else{"Close"} on:click=move|_|document.set(None)>"×"</button>
            </header>
            <div class="source-viewer__body">
                {move|| match result.get() {
                    None => view!{<p role="status">{if german(){"Zusammenfassung wird erstellt…"}else{"Generating summary…"}}</p>}.into_any(),
                    Some(Ok(text)) => view!{<p style="white-space:pre-wrap;overflow-wrap:anywhere">{text}</p>}.into_any(),
                    Some(Err(error)) => {
                        let message = if error.contains("model_not_ready:") {
                            if german() {"Lade zuerst ein Sprachmodell und versuche es erneut."} else {"Load a language model first, then try again."}.to_owned()
                        } else if error.contains("no_content:") {
                            if german() {"Dieses Dokument hat keinen indexierten Text zum Zusammenfassen."} else {"This document has no indexed text to summarize."}.to_owned()
                        } else if german() {
                            format!("Zusammenfassung fehlgeschlagen: {}", rejection(ui, &error))
                        } else {
                            format!("Could not summarize: {}", rejection(ui, &error))
                        };
                        view!{<p class="error" role="alert">{message}</p>}.into_any()
                    }
                }}
            </div>
        </dialog>
    }
}
