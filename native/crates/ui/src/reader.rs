use super::*;
use loklm_ui::source_code;

fn passage_body(text: String, rich: bool, code: Option<&'static str>, snippets: &[String], german: bool) -> impl IntoView + use<> {
    if let Some(language) = code {
        let tokens = source_code::tokens(&text, language).into_iter().map(|(class, value)| {
            view!{<span class=class>{value.to_owned()}</span>}
        }).collect_view();
        return view!{<pre class="indexed-code"><code data-language=language>{tokens}</code></pre>}.into_any();
    }
    let mut parts = Vec::new();
    let mut cursor = 0;
    if !snippets.is_empty() {
        for range in loklm_ui::pdf::highlights(&text, snippets) {
            parts.push(text[cursor..range.start].to_owned().into_any());
            parts.push(view!{<mark>{text[range.clone()].to_owned()}</mark>}.into_any());
            cursor = range.end;
        }
    }
    parts.push(text[cursor..].to_owned().into_any());
    let raw = view!{<pre>{parts}</pre>};
    if rich {
        let html = markdown::indexed(&text);
        view!{
            <div class="native-markdown" inner_html=html></div>
            <details>
                <summary>{if german {"Indexierter Text"}else{"Indexed text"}}</summary>
                {raw}
            </details>
        }.into_any()
    } else {
        raw.into_any()
    }
}
#[component]
pub fn Reader(ui: Ui) -> impl IntoView {
    let pdf = move || ui.source.with(|s| {
        ui.document_revision.with(|r| r["digest"].is_string())
            && loklm_ui::pdf::page_range(s).is_some()
            && ui.document_page.with(|p| loklm_ui::pdf::is_pdf(s, &p["document"]))
    });
    let german = move || translation::language(ui) == "de";
    let t = move |en: &'static str, de: &'static str| if german() { de } else { en };
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let open = !ui.document_page.get().is_null();
        if let Some(element) = dialog.get() {
            if open && !element.open() {
                // The dialog stays mounted between documents. Never expose a
                // new source path because the previous reader showed details.
                if let Ok(Some(details)) = element.query_selector(".native-source-metadata") {
                    let _ = details.remove_attribute("open");
                }
                let _ = element.show_modal();
            }
            if open && !pdf() && ui.source.with(|s| s["chunk_id"].is_i64()) {
                // Children may still be mounting. A closed or replaced reader
                // must never scroll a subsequent workspace's document.
                let revision = ui.document_view.get_untracked();
                leptos::leptos_dom::helpers::request_animation_frame(move || {
                    if ui.document_view.try_get_untracked() == Some(revision)
                        && let Some(target) = web_sys::window()
                            .and_then(|w| w.document())
                            .and_then(|d| d.get_element_by_id("indexed-citation"))
                    {
                        let options = web_sys::ScrollIntoViewOptions::new();
                        options.set_block(web_sys::ScrollLogicalPosition::Center);
                        target.scroll_into_view_with_scroll_into_view_options(&options);
                    }
                });
            } else if !open && element.open() {
                element.close();
            }
        }
    });
    view! {<dialog node_ref=dialog class="source-viewer native-reader" aria-label=move||if german(){"Quellenansicht"}else{"Indexed source reader"} on:cancel=move|_:web_sys::Event|ui.close_document() >
    <header class="source-viewer__header"><span class="source-viewer__title">{move||if german(){"Quelle"}else{"Source"}}</span><button aria-label=move||if german(){"Quelle schließen"}else{"Close source"} on:click=move|_|ui.close_document()>"×"</button></header><div class="source-viewer__body">                            <h3>{move||ui.document_page.get()["document"]["title"].as_str().unwrap_or("").to_string()}</h3>
        <details class="native-source-metadata">
            <summary>{move||t("Indexed source details", "Details zur indexierten Quelle")}</summary>
            <p class="filename">{move||ui.document_page.get()["document"]["source_path"].as_str().unwrap_or("").to_string()}</p>
            <p>{move||{
                let p=ui.document_page.get();
                let doc=&p["document"];
                let mime=doc["mime_type"].as_str().unwrap_or_else(||t("Unknown type","Unbekannter Dateityp"));
                let size=doc["byte_size"].as_u64().map(|n|format!("{n} {}",t("bytes","Byte")))
                    .unwrap_or_else(||t("Size not recorded","Größe unbekannt").into());
                format!("{mime} · {size}")
            }}</p>
            <p class="filename">{move||format!("{}: {}",t("Recorded source hash","Gespeicherte Prüfsumme"),ui.document_page.get()["document"]["content_hash"].as_str().unwrap_or_else(||t("Not recorded","Nicht erfasst")))}</p>
        </details>
                            <Show when=pdf><pdf_reader::PdfReader ui=ui/></Show>
                            <Show when=move||!pdf()><p class="muted">{move||t("Stored indexed revision. The original file may have changed or moved.","Gespeicherte Version aus dem Index. Die Originaldatei wurde möglicherweise geändert oder verschoben.")}</p>
                            <Show when=move||!ui.document_revision.get()["missing_at"].is_null()><p role="status">{move||t("Source file missing. The stored indexed copy is still available.","Die Quelldatei fehlt. Die gespeicherte Version ist weiterhin verfügbar.")}</p></Show>
                            <Show when=move||ui.document_revision.get()["unavailable"]==true><p role="status">{move||t("Revision actions are unavailable for this document. Its stored passages remain readable.","Dieses Dokument kann nicht aktualisiert werden. Gespeicherte Textstellen bleiben lesbar.")}</p></Show>
                                <div class="source-page">{move||ui.source.get()["page_from"].as_u64().map(|p|format!("{} {p}",t("Page","Seite"))).unwrap_or_default()}</div>
                                <div class="source-viewer__doc" aria-label=move||t("Indexed document passages","Indexierte Textstellen")>{move||{
                                    let source = ui.source.get();
                                    let snippets: Vec<String> = serde_json::from_value(source["snippets"].clone()).unwrap_or_default();
                                    let page = ui.document_page.get();
                                    let doc = &page["document"];
                                    let path = doc["source_path"].as_str().unwrap_or_default().to_ascii_lowercase();
                                    let rich = matches!(doc["mime_type"].as_str(), Some("text/markdown" | "application/vnd.openxmlformats-officedocument.wordprocessingml.document"))
                                        || [".md", ".markdown", ".docx"].iter().any(|suffix| path.ends_with(*suffix));
                                    let code = if rich || doc["mime_type"] == "application/pdf" {
                                        None
                                    } else {
                                        source_code::language(&path)
                                    };
                                    page["chunks"].as_array().into_iter().flatten().map(|c|{
                                        let cited = source_code::cited(&source, c);
                                        let text = c["text"].as_str().unwrap_or_default().to_owned();
                                        let heading = markdown::indexed_breadcrumb(&c["heading_path"], if rich { &text } else { "" });
                                        let page = c["page_from"].as_u64().map(|p|format!(" · {} {p}",t("Page","Seite"))).unwrap_or_default();
                                        let body = passage_body(text, rich, code, if cited { &snippets } else { &[] }, german());
                                        view!{<section id=cited.then_some("indexed-citation") class=if cited{"document-passage cited-passage"}else{"document-passage"}>
                                            <div class="muted">{format!("{} {}{}{}",t("Passage","Textstelle"),c["ordinal"].as_u64().unwrap_or(0)+1,page,if cited{t(" · Cited passage"," · Zitat")}else{""})}</div>
                                            {(!heading.is_empty()).then(||view!{<strong>{heading}</strong>})}{body}
                                        </section>}
                                    }).collect_view()
                                }}</div>
                                <p class="document-range muted">{move||{let p=ui.document_page.get();let offset=p["offset"].as_u64().unwrap_or(0);let total=p["total"].as_u64().unwrap_or(0);if total==0{t("No indexed passages.","Keine indexierten Textstellen.").into()}else if german(){format!("Textstellen {}–{} von {total}",offset+1,(offset+20).min(total))}else{format!("Passages {}–{} of {total}",offset+1,(offset+20).min(total))}}}</p>
                                </Show><div class="toolbar">
                                    <Show when=move||ui.document_revision.get()["generated"]!=true><button disabled=move||ui.busy.get()||ui.document_revision.get()["digest"].is_null() on:click=move|_|{if let Some(id)=ui.document_page.get_untracked()["document"]["id"].as_i64(){ui.revise_document(id,"refresh_document");}}>{move||t("Refresh","Aktualisieren")}</button></Show>
                                    <button disabled=move||ui.busy.get()||ui.document_revision.get()["digest"].is_null() on:click=move|_|{if let Some(id)=ui.document_page.get_untracked()["document"]["id"].as_i64(){ui.revise_document(id,"replace_document_source");}}>{move||t("Replace file…","Datei ersetzen…")}</button>
                                    <button disabled=move||ui.busy.get()||ui.document_revision.get()["digest"].is_null() title=move||if german(){"Textstellen neu erstellen. Anschließend den Workspace für die semantische Suche indexieren."}else{"Rebuild passages; use Index afterwards to update semantic search"} on:click=move|_|{if let Some(id)=ui.document_page.get_untracked()["document"]["id"].as_i64(){ui.revise_document(id,"reindex_document");}}>{move||t("Reindex","Neu indexieren")}</button>
                                    <Show when=move||!pdf()><button disabled=move||ui.busy.get()||ui.document_page.get()["offset"].as_u64().unwrap_or(0)==0 on:click=move|_|{let p=ui.document_page.get_untracked();ui.run(json!({"action":"document","document_id":p["document"]["id"],"workspace":ui.status.get_untracked()["workspace"],"offset":p["offset"].as_u64().unwrap_or(0).saturating_sub(20)}));}>{move||t("Previous passages","Vorherige Textstellen")}</button>
                                    <button disabled=move||{let p=ui.document_page.get();ui.busy.get()||p["offset"].as_u64().unwrap_or(0)+20>=p["total"].as_u64().unwrap_or(0)} on:click=move|_|{let p=ui.document_page.get_untracked();ui.run(json!({"action":"document","document_id":p["document"]["id"],"workspace":ui.status.get_untracked()["workspace"],"offset":p["offset"].as_u64().unwrap_or(0)+20}));}>{move||t("Next passages","Nächste Textstellen")}</button></Show>
                                    <button disabled=move||ui.busy.get() on:click=move|_|ui.removing.set(ui.document_page.get_untracked()["document"].clone())>{move||t("Remove from library","Aus Bibliothek entfernen")}</button>
                                </div>
                                <Show when=move||!ui.removing.get().is_null()><div class="remove-confirmation" role="group" aria-label=move||t("Confirm library removal","Entfernen aus der Bibliothek bestätigen")><p>{move||{
        let doc=ui.removing.get();
        let name=doc["title"].as_str().unwrap_or_else(||t("this document","dieses Dokument"));
        if german(){
            format!("„{name}“ und die indexierten Textstellen aus diesem Workspace entfernen? Gespeicherte Verweise auf diese Textstellen werden gelöscht. Die Originaldatei bleibt erhalten.")
        }else{
            format!("Remove {name} and its indexed passages from this workspace? Stored citations to these passages will be removed. The original file will remain on disk.")
        }
    }}</p><div class="toolbar"><button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"remove_document","document_id":ui.removing.get_untracked()["id"],"workspace":ui.status.get_untracked()["workspace"]}))>{move||t("Confirm removal","Entfernen bestätigen")}</button><button disabled=move||ui.busy.get() on:click=move|_|ui.removing.set(Value::Null)>{move||t("Keep document","Dokument behalten")}</button></div></div></Show>
    </div></dialog>}
}
