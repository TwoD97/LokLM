use super::*;

pub(super) fn model_names(details: &Value) -> Vec<String> {
    details["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn visible_models<'a>(names: &'a [String], role: &str, show_all: bool) -> Vec<&'a str> {
    names
        .iter()
        .map(String::as_str)
        .filter(|name| {
            if role != "embedder" || show_all {
                return true;
            }
            let lower = name.to_ascii_lowercase();
            lower.contains("embed") || lower.contains("bge")
        })
        .collect()
}

#[component]
pub(super) fn ModelPickers(
    ui: Ui,
    catalog: RwSignal<Vec<String>>,
    show_all: RwSignal<bool>,
) -> impl IntoView {
    move || {
        let de = translation::language(ui) == "de";
        let names = catalog.get();
        let endpoint = ui.status.with(|s| s["ollamaEndpoint"]["url"].clone());
        let roles = [
            (
                "llm",
                "ollamaLlm",
                if de { "LLM-Modell" } else { "LLM model" },
                if de {
                    "Wird für Chat-Antworten, Titel und Kontextualisierung genutzt."
                } else {
                    "Used for chat answers, titles, and contextualization."
                },
            ),
            (
                "embedder",
                "ollamaEmbedder",
                if de {
                    "Embedder-Modell"
                } else {
                    "Embedder model"
                },
                if de {
                    "Gefiltert auf Namen mit Embed-typischen Mustern."
                } else {
                    "Filtered to names matching embed-style patterns."
                },
            ),
            (
                "reranker",
                "ollamaReranker",
                if de {
                    "Reranker-Modell"
                } else {
                    "Reranker model"
                },
                if de {
                    "Ollama hat keinen dedizierten Reranker — jedes Chat-Modell funktioniert (langsamer)."
                } else {
                    "Ollama has no dedicated reranker — any chat model works (slower)."
                },
            ),
        ];
        roles.into_iter().map(|(role,key,label,hint)| {
            let previous = ui.status.with(|s| s[key]["model"].clone());
            let visible = visible_models(&names, role, show_all.get());
            let hidden = names.len() - visible.len();
            let empty = visible.is_empty();
            let chips = visible.into_iter().map(|name| {
                let selected = previous.as_str() == Some(name);
                let title = match (selected,de) {
                    (true,true) => "Zum Leeren klicken".into(),
                    (true,false) => "Click to clear".into(),
                    (false,true) => format!("{name} wählen"),
                    (false,false) => format!("Pick {name}"),
                };
                let pick = json!({"role":role,"model":name,"previous":previous,"endpoint":endpoint});
                view! {
                    <button type="button" class=if selected {"settings-chip settings-chip--active"} else {"settings-chip"}
                        role="radio" aria-checked=selected.to_string() title=title
                        disabled=move||ui.busy.get()
                        on:click=move|_|ui.run(json!({"action":"pick_ollama_model","pick":pick}))>
                        {name.to_owned()}
                    </button>
                }
            }).collect_view();
            view! {
                <div class="settings-block">
                    <div class="settings-block__head">
                        <div class="settings-block__head-text">
                            <span class="settings-block__label">{label}
                                {(role=="reranker").then(||view!{<span aria-hidden="true">" ⚠"</span>})}
                            </span>
                            <span class="settings-block__hint">{hint}</span>
                        </div>
                        {(hidden>0).then(||view!{
                            <button type="button" class="settings-block__inline-btn" on:click=move|_|show_all.set(true)>
                                {if de {format!("alle anzeigen ({hidden} weitere)")} else {format!("show all ({hidden} more)")}}
                            </button>
                        })}
                    </div>
                    {if empty {
                        view!{<div class="settings-chip-group settings-chip-group--empty">
                            {if de {"Keine passenden Modelle auf diesem Ollama-Server."} else {"No matching models on this Ollama server."}}
                        </div>}.into_any()
                    } else {
                        view!{<div class="settings-chip-group" role="radiogroup" aria-label=label>{chips}</div>}.into_any()
                    }}
                </div>
            }
        }).collect_view()
    }
}

#[test]
fn ollama_chips_filter_only_embedding_names_and_reveal_in_server_order() {
    let names = model_names(&json!({"models":["z","BGE-small","a","Mixed-EmBeD","chat"]}));
    for role in ["llm", "reranker"] {
        assert_eq!(visible_models(&names, role, false), names);
    }
    assert_eq!(
        visible_models(&names, "embedder", false),
        ["BGE-small", "Mixed-EmBeD"]
    );
    assert_eq!(visible_models(&names, "embedder", true), names);
    assert!(visible_models(&names[..1], "embedder", false).is_empty());
    assert!(visible_models(&[], "llm", false).is_empty());
}
