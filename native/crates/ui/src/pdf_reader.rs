use super::*;
use loklm_ui::pdf::{citation_context, highlights, page_input, page_limits, page_range};
use wasm_bindgen::JsCast;

pub fn open_saved(ui: Ui, workspace: &Value, hit: &Value, answer: &str) {
    if ui.busy.get_untracked() || ui.workspace() != *workspace {
        return;
    }
    if let Some(id) = hit["chunk_id"].as_i64() {
        let snippets = citation_context(answer, &[], &[], id);
        ui.run_with_citation(
            json!({"action":"source","workspace":workspace,"chunk_id":id}),
            Some((hit.clone(), snippets)),
        );
    }
}

fn label(de: bool, en: &'static str, german: &'static str) -> &'static str {
    if de { german } else { en }
}

fn failure(de: bool, reason: &str) -> &'static str {
    match reason {
        "invalid" => label(
            de,
            "The original is not a readable PDF. Showing indexed text.",
            "Das Original ist keine lesbare PDF-Datei. Der indexierte Text wird angezeigt.",
        ),
        "password" => label(
            de,
            "This PDF requires a password. Showing indexed text.",
            "Diese PDF-Datei benötigt ein Passwort. Der indexierte Text wird angezeigt.",
        ),
        "range" => label(
            de,
            "This page is outside the PDF. Choose an available page or read the indexed text.",
            "Diese Seite liegt außerhalb der PDF-Datei. Wähle eine verfügbare Seite oder lies den indexierten Text.",
        ),
        "changed" => label(
            de,
            "The original has changed. Showing indexed text.",
            "Das Original wurde geändert. Der indexierte Text wird angezeigt.",
        ),
        "missing" => label(
            de,
            "The original is missing. Showing indexed text.",
            "Das Original fehlt. Der indexierte Text wird angezeigt.",
        ),
        "unverified" => label(
            de,
            "Cannot verify this original. Showing indexed text.",
            "Das Original lässt sich nicht prüfen. Der indexierte Text wird angezeigt.",
        ),
        "runtime" => label(
            de,
            "Local PDF rendering is unavailable. Showing indexed text.",
            "Die lokale PDF-Anzeige ist nicht verfügbar. Der indexierte Text wird angezeigt.",
        ),
        "stale" => label(
            de,
            "Could not reload this citation. Reopen the source if it has changed.",
            "Das Zitat konnte nicht neu geladen werden. Öffne die Quelle bei Änderungen erneut.",
        ),
        _ => label(
            de,
            "Could not render this page. Showing indexed text.",
            "Diese Seite konnte nicht angezeigt werden. Der indexierte Text wird angezeigt.",
        ),
    }
}

fn marked(
    text: &str,
    ranges: &[std::ops::Range<usize>],
    active: RwSignal<usize>,
) -> impl IntoView + use<> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, range) in ranges.iter().enumerate() {
        parts.push(text[start..range.start].to_owned().into_any());
        let fragment = text[range.clone()].to_owned();
        parts.push(view!{<mark id=format!("pdf-match-{index}") class:active=move||active.get()==index>{fragment}</mark>}.into_any());
        start = range.end;
    }
    parts.push(text[start..].to_owned().into_any());
    parts
}

// Intersect item boundaries with matched text. Geometry comes from the same
// PDF.js viewport as the raster, so zoom and rotated pages stay aligned.
fn overlays(page: &Value, quotes: &[String]) -> Vec<String> {
    let Some(items) = page["items"].as_array() else {
        return vec![];
    };
    let mut text = String::new();
    let mut bounds = vec![];
    for item in items {
        let start = text.len();
        text.push_str(item[0].as_str().unwrap_or_default());
        bounds.push(start..text.len());
        text.push(' ');
    }
    let ranges = highlights(&text, quotes);
    items
        .iter()
        .zip(bounds)
        .filter_map(|(item, bounds)| {
            if !ranges
                .iter()
                .any(|r| r.start < bounds.end && r.end > bounds.start)
            {
                return None;
            }
            let pct = |i: usize| item[i].as_f64().map(|n| n * 100.);
            Some(format!(
                "left:{}%;top:{}%;width:{}%;height:{}%;transform:rotate({}rad)",
                pct(1)?,
                pct(2)?,
                pct(3)?,
                pct(4)?,
                item[5].as_f64()?
            ))
        })
        .collect()
}

fn raster(page: &Value, target: u32, de: bool, quotes: &[String]) -> impl IntoView + use<> {
    let n = page["number"].as_u64().unwrap_or_default() as u32;
    let title = format!("{} {n}", label(de, "Page", "Seite"));
    let selected = n == target;
    let body = if let Some(jpeg) = page["jpeg"].as_str() {
        let src = format!("data:image/jpeg;base64,{jpeg}");
        let width = page["width"].as_u64().unwrap_or_default();
        let height = page["height"].as_u64().unwrap_or_default();
        let marks = overlays(page, quotes);
        view! {<div class="pdf-sheet">
            <img src=src alt=title.clone() width=width height=height/>
            {marks.into_iter().map(|style|view!{<span aria-hidden="true" style=style></span>}).collect_view()}
        </div>}.into_any()
    } else {
        label(de, "Page unavailable", "Seite nicht verfügbar").into_any()
    };
    view! {<figure id=selected.then_some("pdf-target") class:current=selected>
        <figcaption>{title}</figcaption>{body}
    </figure>}
}

fn scroll_to(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    {
        el.scroll_into_view();
    }
}

#[component]
pub fn PdfReader(ui: Ui) -> impl IntoView {
    let de = translation::language(ui) == "de";
    let t = move |en, german| label(de, en, german);
    let source = ui.source.get_untracked();
    let doc = ui.document_page.with_untracked(|p| p["document"].clone());
    let range = page_range(&source);
    let (first, end) = range.unwrap_or((1, 1));
    let caption = match range {
        Some((a, b)) if a != b => format!("{} {a}–{b}", t("Pages", "Seiten")),
        Some((a, _)) => format!("{} {a}", t("Page", "Seite")),
        None => t("Page unknown", "Seite unbekannt").to_owned(),
    };
    let text = source["text"].as_str().unwrap_or_default();
    let snippets: Vec<String> =
        serde_json::from_value(source["snippets"].clone()).unwrap_or_default();
    let matches = highlights(text, &snippets);
    let count = matches.len();
    let active = RwSignal::new(0usize);
    let quotes = StoredValue::new(if matches.is_empty() {
        vec![text.chars().take(512).collect::<String>()]
    } else {
        let mut unique = Vec::new();
        for range in &matches {
            let quote = text[range.clone()].to_owned();
            if !unique.contains(&quote) {
                unique.push(quote);
                if unique.len() == 8 {
                    break;
                }
            }
        }
        unique
    });
    let cited = marked(text, &matches, active);
    let workspace = ui.workspace();
    let view_id = ui.document_view.get_untracked();
    let generation = ui.generation.get_untracked();
    let base = StoredValue::new(json!({"action":"pdf_preview","workspace":workspace,
        "revision":ui.document_revision.get_untracked()["digest"],
        "document_id":doc["id"],"chunk_id":source["chunk_id"],"hash":doc["content_hash"]}));
    let zoom = RwSignal::new(100u32);
    let page = RwSignal::new(first);
    let last = RwSignal::new(end);
    let physical = RwSignal::new(None::<u32>);
    let input = RwSignal::new(first.to_string());
    let offset = RwSignal::new(0u32);
    let loading = RwSignal::new(false);
    let result = RwSignal::new(Value::Null);
    let load = move |next: u32, skip: u32| {
        if loading.get_untracked()
            || ui.document_view.get_untracked() != view_id
            || ui.generation.get_untracked() != generation
        {
            return;
        }
        let mut args = base.get_value();
        if ui.workspace() != args["workspace"] {
            return;
        }
        args["page"] = json!(next);
        args["offset"] = json!(skip);
        loading.set(true);
        result.set(Value::Null);
        input.set(next.to_string());
        page.set(next);
        offset.set(skip);
        spawn_local(async move {
            if loading.is_disposed()
                || ui.document_view.get_untracked() != view_id
                || ui.generation.get_untracked() != generation
                || ui.workspace() != args["workspace"]
            {
                return;
            }
            let reply = request(args.clone()).await;
            if ui.generation.get_untracked() != generation
                || ui.document_view.get_untracked() != view_id
                || ui.workspace() != args["workspace"]
                || loading.is_disposed()
            {
                return;
            }
            let value = reply
                .ok()
                .filter(|v| loklm_ui::pdf::current_reply(&args, v, &ui.workspace()))
                .unwrap_or_else(|| json!({"preview":{"error":"stale"}}));
            if value["preview"]["error"] != "stale" {
                let (count, limit) = page_limits(&value, physical.get_untracked(), end);
                physical.set(count);
                last.set(limit);
            }
            result.set(value);
            loading.set(false);
        });
    };
    load(first, 0);
    let invalid = move || page_input(&input.get(), last.get()).is_none();
    let total = move || result.with(|v| v["total"].as_u64().unwrap_or_default());
    let error = move || result.with(|v| v["preview"]["error"].as_str().map(|e| failure(de, e)));
    let page_name = t("Page", "Seite");
    let previous = t("Previous page", "Vorherige Seite");
    let next = t("Next page", "Nächste Seite");
    let reset = t("Fit width", "An Breite anpassen");
    let enlarge = t("Zoom in", "Vergrößern");
    let reduce = t("Zoom out", "Verkleinern");
    let back = t("Return to citation", "Zurück zum Zitat");
    view! {
        <section class="pdf-reader" aria-label=t("PDF citation","PDF-Zitat")>
            <div class="pdf-controls" role="group" aria-label=t("PDF navigation","PDF-Navigation")>
                <button title=previous aria-label=previous disabled=move||{loading.get()||page.get()<=1}
                    on:click=move|_|load(page.get_untracked().saturating_sub(1).min(last.get_untracked()),0)>"‹"</button>
                <form on:submit=move|e|{e.prevent_default();if let Some(n)=page_input(&input.get_untracked(),last.get_untracked()){load(n,0);}}>
                    <label>{page_name}<input type="number" min="1" max=move||last.get() step="1" required
                        aria-invalid=move||invalid().to_string() prop:value=move||input.get()
                        disabled=move||loading.get() on:input=move|e|input.set(event_target_value(&e))/></label>
                    <span>{move||format!("/ {}",last.get())}</span>
                    <button type="submit" disabled=move||loading.get()||invalid()>{t("Go","Los")}</button>
                </form>
                <button title=next aria-label=next disabled=move||{loading.get()||page.get()>=last.get()}
                    on:click=move|_|load(page.get_untracked().saturating_add(1),0)>"›"</button>
                <button title=reduce aria-label=reduce disabled=move||{zoom.get()<=50} on:click=move|_|zoom.update(|z|*z-=25)>"−"</button>
                <button title=reset aria-label=reset on:click=move|_|zoom.set(100)>{move||format!("{}%",zoom.get())}</button>
                <button title=enlarge aria-label=enlarge disabled=move||{zoom.get()>=300} on:click=move|_|zoom.update(|z|*z+=25)>"+"</button>
                <button disabled=move||loading.get() on:click=move|_|{if page.get_untracked()!=first || offset.get_untracked()!=0 { load(first,0); } scroll_to("pdf-cited");}>{back}</button>
            </div>
            <div role="status">{move||if loading.get(){t("Loading PDF…","PDF wird geladen…").to_owned()}
                else if page.get()>last.get(){format!("{} 1–{}",t("Available pages","Verfügbare Seiten"),last.get())}
                else if physical.get().is_none(){format!("{} {} · {} {} · {}%",page_name,page.get(),t("Indexed through page","Indexiert bis Seite"),last.get(),zoom.get())}
                else{format!("{} {} / {} · {}%",page_name,page.get(),last.get(),zoom.get())}}</div>
            <Show when=move||error().is_some()>
                <div role="alert">{move||error()} " "
                    <button on:click=move|_|load(page.get_untracked(),offset.get_untracked())>{t("Retry","Erneut versuchen")}</button>
                </div>
            </Show>
            <section id="pdf-cited" class="source document-passage cited-passage">
                <strong>{t("Cited passage","Zitierte Passage")}" · "<span class="source-page">{caption}</span></strong>
                {(count>1).then(||view!{<button on:click=move|_|{
                    let n=(active.get_untracked()+count-1)%count;
                    active.set(n);
                    scroll_to(&format!("pdf-match-{n}"));
                }>{t("Previous match","Vorheriger Treffer")}</button>})}
                {(count>0).then(||view!{<button on:click=move|_|{
                    let n=(active.get_untracked()+1)%count;
                    active.set(n);
                    scroll_to(&format!("pdf-match-{n}"));
                }>{if count==1{t("Show match","Treffer anzeigen")}else{t("Next match","Nächster Treffer")}}{move||format!(" {}/{count}",active.get()+1)}</button>})}
                <pre style:font-size=move||format!("{}%",zoom.get())>{cited}</pre>
            </section>
            {move||result.with(|v|v["preview"]["pages"].as_array().map(|pages|{
                let images = quotes.with_value(|quotes|pages.iter().map(|p|{
                    let n=p["number"].as_u64().unwrap_or_default() as u32;
                    let highlight=range.is_some() && (first..=end).contains(&n);
                    raster(p,page.get_untracked(),de,if highlight{quotes.as_slice()}else{&[]})
                }).collect_view());
                // Only move the nested viewport. A late image load must never pull
                // the outer reader away from the citation or indexed passages.
                let viewport = NodeRef::<leptos::html::Div>::new();
                Effect::new(move |_| {
                    if let Some(panel) = viewport.get()
                        && let Ok(Some(target)) = panel.query_selector("#pdf-target")
                        && let Ok(figure) = target.dyn_into::<web_sys::HtmlElement>()
                    {
                        panel.set_scroll_top(figure.offset_top());
                    }
                });
                view!{<div node_ref=viewport class="pdf-scroll" style:position="relative" tabindex="0" role="region" aria-label=t("Original PDF pages","PDF-Originalseiten")>
                    <div style:width=move||format!("{}%",zoom.get())>{images}</div>
                </div>}
            }))}
            <Show when=move||!loading.get() && result.with(|v|v["total"].is_u64())>
                <h4>{t("Indexed text","Indexierter Text")}" · "{page_name}" "{move||page.get()}</h4>
                {move||result.with(|v|v["chunks"].as_array().map(|chunks|{
                    let anchor=base.with_value(|b|b["chunk_id"].clone());
                    chunks.iter().map(|c|{
                        let cited = c["chunk_id"]==anchor;
                        let body=c["text"].as_str().unwrap_or_default().to_owned();
                        let heading=c["heading_path"].as_array().map(|h|h.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" / ")).unwrap_or_default();
                        view!{<section class=if cited{"document-passage source-viewer__doc-section--cited"}else{"document-passage"}>
                            <strong>{heading}</strong>
                            <pre style:font-size=move||format!("{}%",zoom.get())>{body}</pre>
                        </section>}
                    }).collect_view()
                }))}
                <Show when=move||total()==0>
                    <p>{t("No indexed text on this page.","Kein indexierter Text auf dieser Seite.")}</p>
                </Show>
                <Show when=move||{total()>20}>
                    <div class="pdf-controls">
                        <button disabled=move||offset.get()==0 on:click=move|_|load(page.get_untracked(),offset.get_untracked().saturating_sub(20))>
                            {t("Previous passages","Vorherige Passagen")}</button>
                        {move||format!("{}–{} / {}",offset.get()+1,(u64::from(offset.get())+20).min(total()),total())}
                        <button disabled=move||{u64::from(offset.get())+20>=total()} on:click=move|_|load(page.get_untracked(),offset.get_untracked().saturating_add(20))>
                            {t("Next passages","Nächste Passagen")}</button>
                    </div>
                </Show>
            </Show>
        </section>
    }
}
