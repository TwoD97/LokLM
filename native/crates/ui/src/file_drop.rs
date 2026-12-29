use super::*;
use wasm_bindgen::JsCast;

fn rejection(reason: &str, german: bool) -> &'static str {
    match (reason, german) {
        ("mixed", true) => "Dokumente und Medien bitte getrennt ablegen.",
        ("mixed", false) => "Drop documents and media separately.",
        ("media_count", true) => "Höchstens acht Mediendateien auf einmal ablegen.",
        ("media_count", false) => "Drop up to eight media files at a time.",
        ("count", true) => "Bis zu 128 Dokumente oder acht Mediendateien ablegen.",
        ("count", false) => "Drop up to 128 documents or eight media files.",
        ("media", true) => "Audio und Video unter Transkription ablegen.",
        ("media", false) => "Drop audio and video in Transcription.",
        ("documents", true) => "Dokumente in der Bibliothek ablegen.",
        ("documents", false) => "Drop documents in the Library.",
        ("workspace", true) => "Zuerst einen Workspace auswählen.",
        ("workspace", false) => "Select a workspace first.",
        ("busy", true) => "Bitte nach Abschluss des Vorgangs erneut ablegen.",
        ("busy", false) => "Drop the files again when the current operation finishes.",
        (_, true) => "Nicht unterstützter Dateityp. Es wurden keine Dateien geöffnet.",
        (_, false) => "Unsupported file type. No files were opened.",
    }
}

pub fn listen(
    ui: Ui,
    active: Signal<bool>,
    media: bool,
    receive: impl Fn(u32, bool) + 'static,
) -> RwSignal<bool> {
    let dragging = RwSignal::new(false);
    let workspace = Memo::new(move |_| ui.status.get()["workspace"].as_u64());
    Effect::new(move |_| {
        let _ = (active.get(), workspace.get(), ui.generation.get(), ui.busy.get());
        dragging.set(false);
    });
    let Some(window) = web_sys::window() else { return dragging };
    let events = ["loklm-library-drag-enter", "loklm-library-drag-leave", "loklm-library-drag-drop"];
    let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let ready = active.get_untracked() && !ui.busy.get_untracked();
        let entered = dragging.get_untracked();
        dragging.set(ready && event.type_() == events[0]);
        if !ready || !entered || event.type_() != events[2] {
            return;
        }
        let Some(detail) = js_sys::Reflect::get(&event, &"detail".into()).ok()
            .and_then(|v| serde_wasm_bindgen::from_value::<Value>(v).ok()) else { return };
        let reason = if let Some(reason) = detail["error"].as_str() {
            reason
        } else {
            let Some(id) = detail["id"].as_u64().and_then(|v| u32::try_from(v).ok()) else { return };
            let Some(files_are_media) = detail["media"].as_bool() else { return };
            match loklm_ui::media::route_drop(
                media, files_are_media, workspace.get_untracked().is_some(),
                detail["count"].as_u64().unwrap_or_default(),
            ) {
                Ok(multiple) => {
                    ui.error.set(String::new());
                    receive(id, multiple);
                    return;
                }
                Err(reason) => reason,
            }
        };
        let german = ui.status.with_untracked(|status| status["settings"]["language"] == "de");
        ui.error.set(rejection(reason, german).into());
    });
    for event in events {
        let _ = window.add_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
    }
    let listener = StoredValue::new_local((window, listener));
    on_cleanup(move || listener.with_value(|(window, listener)| {
        for event in events {
            let _ = window.remove_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
        }
    }));
    dragging
}
