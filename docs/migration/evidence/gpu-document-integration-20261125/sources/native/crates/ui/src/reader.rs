use super::*;
#[component]
pub fn Reader(ui: Ui) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let open = !ui.document_page.get().is_null();
        if let Some(element) = dialog.get() {
            if open && !element.open() {
                let _ = element.show_modal();
            } else if !open && element.open() {
                element.close();
            }
        }
    });
    view! {<dialog node_ref=dialog class="source-viewer native-reader" aria-label="Indexed source reader" on:cancel=move|_:web_sys::Event|ui.close_document() >
    <header class="source-viewer__header"><span class="source-viewer__title">"Source"</span><button aria-label="Close source" on:click=move|_|ui.close_document()>"×"</button></header><div class="source-viewer__body">                            <h3>{move||ui.document_page.get()["document"]["title"].as_str().unwrap_or("").to_string()}</h3>
                                <div class="filename">{move||ui.document_page.get()["document"]["source_path"].as_str().unwrap_or("").to_string()}</div>
                                <details class="native-source-metadata"><summary>"Indexed source details"</summary><p>{move||{let p=ui.document_page.get();format!("{} · {}",p["document"]["mime_type"].as_str().unwrap_or("Unknown type"),p["document"]["byte_size"].as_u64().map(|n|format!("{n} bytes")).unwrap_or("Size not recorded".into()))}}</p><p class="filename">{move||format!("Recorded source hash: {}",ui.document_page.get()["document"]["content_hash"].as_str().unwrap_or("Not recorded"))}</p></details>
                            <p class="muted">"Stored indexed revision. The original file may have changed or moved. Formatting and PDF images are not shown."</p>
                            <Show when=move||!ui.document_revision.get()["missing_at"].is_null()><p role="status">"Source file missing. The stored indexed copy is still available."</p></Show>
                            <Show when=move||ui.document_revision.get()["unavailable"]==true><p role="status">"Revision actions are unavailable for this document. Its stored passages remain readable."</p></Show>
                                <div class="source-page">{move||ui.source.get()["page_from"].as_u64().map(|p|format!("Page {p}")).unwrap_or_default()}</div>
                                <div class="source-viewer__doc" aria-label="Indexed document passages">{move||ui.document_page.get()["chunks"].as_array().cloned().unwrap_or_default().into_iter().map(|c|{let cited=ui.source.get()["chunk_id"]==c["chunk_id"];let text=c["text"].as_str().unwrap_or("").to_string();let heading=c["heading_path"].as_array().map(|h|h.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" / ")).unwrap_or_default();let page=c["page_from"].as_u64().map(|p|format!(" · Page {p}")).unwrap_or_default();view!{<section class=if cited{"document-passage cited-passage"}else{"document-passage"}><div class="muted">{format!("Passage {}{}{}",c["ordinal"].as_u64().unwrap_or(0)+1,page,if cited{" · Cited passage"}else{""})}</div><strong>{heading}</strong><pre>{text}</pre></section>}}).collect_view()}</div>
                                <p class="document-range muted">{move||{let p=ui.document_page.get();let offset=p["offset"].as_u64().unwrap_or(0);let total=p["total"].as_u64().unwrap_or(0);if total==0{"No indexed passages.".into()}else{format!("Passages {}–{} of {total}",offset+1,(offset+20).min(total))}}}</p>
                                <div class="toolbar">
                                    <Show when=move||ui.document_revision.get()["generated"]!=true><button disabled=move||ui.busy.get()||ui.document_revision.get()["digest"].is_null() on:click=move|_|{if let Some(id)=ui.document_page.get_untracked()["document"]["id"].as_i64(){ui.revise_document(id,"refresh_document");}}>"Refresh"</button></Show>
                                    <button disabled=move||ui.busy.get()||ui.document_revision.get()["digest"].is_null() on:click=move|_|{if let Some(id)=ui.document_page.get_untracked()["document"]["id"].as_i64(){ui.revise_document(id,"replace_document_source");}}>"Replace file…"</button>
                                    <button disabled=move||ui.busy.get()||ui.document_revision.get()["digest"].is_null() title="Rebuild passages; use Index afterwards to update semantic search" on:click=move|_|{if let Some(id)=ui.document_page.get_untracked()["document"]["id"].as_i64(){ui.revise_document(id,"reindex_document");}}>"Reindex"</button>
                                    <button disabled=move||ui.busy.get()||ui.document_page.get()["offset"].as_u64().unwrap_or(0)==0 on:click=move|_|{let p=ui.document_page.get_untracked();ui.run(json!({"action":"document","document_id":p["document"]["id"],"workspace":ui.status.get_untracked()["workspace"],"offset":p["offset"].as_u64().unwrap_or(0).saturating_sub(20)}));}>"Previous passages"</button>
                                    <button disabled=move||{let p=ui.document_page.get();ui.busy.get()||p["offset"].as_u64().unwrap_or(0)+20>=p["total"].as_u64().unwrap_or(0)} on:click=move|_|{let p=ui.document_page.get_untracked();ui.run(json!({"action":"document","document_id":p["document"]["id"],"workspace":ui.status.get_untracked()["workspace"],"offset":p["offset"].as_u64().unwrap_or(0)+20}));}>"Next passages"</button>
                                    <button disabled=move||ui.busy.get() on:click=move|_|ui.removing.set(ui.document_page.get_untracked()["document"].clone())>"Remove from library"</button>
                                </div>
                                <Show when=move||!ui.removing.get().is_null()><div class="remove-confirmation" role="group" aria-label="Confirm library removal"><p>{move||format!("Remove {} and its indexed passages from this workspace? Stored citations to these passages will be removed. The original file will remain on disk.",ui.removing.get()["title"].as_str().unwrap_or("this document"))}</p><div class="toolbar"><button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"remove_document","document_id":ui.removing.get_untracked()["id"],"workspace":ui.status.get_untracked()["workspace"]}))>"Confirm removal"</button><button disabled=move||ui.busy.get() on:click=move|_|ui.removing.set(Value::Null)>"Keep document"</button></div></div></Show>
    </div></dialog>}
}
