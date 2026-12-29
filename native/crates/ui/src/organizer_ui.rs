use super::*;

// Never clear an editor on an incomplete response. The desktop returns the
// committed snapshot alongside the saved item, including for calendar toggles.
fn valid_reply(reply: &Value, kind: &Value, save: bool) -> bool {
    let snapshot = &reply["organizer"];
    let complete = ["notes", "tasks", "events"]
        .iter()
        .all(|key| snapshot[*key].is_array());
    complete
        && (!save
            || kind.as_str().is_some_and(|key| {
                let saved = &reply["saved"];
                saved["id"].is_string()
                    && saved["revision"].as_f64().is_some_and(|revision| {
                        revision.fract() == 0.0
                            && (1.0..9_007_199_254_740_991.0).contains(&revision)
                    })
                    && snapshot[key]
                        .as_array()
                        .is_some_and(|items| items.contains(saved))
            }))
}

pub fn needs_reload(action: &str, error: &str) -> bool {
    action == "organizer_list"
        || error.contains("ORGANIZER_CORRUPT")
        || error.contains("ORGANIZER_CONFLICT")
        || matches!(
            error,
            "incomplete_reply" | "Invalid response" | "Operation failed"
        )
}

// Match useOrganizer.ts: refresh after a conflict, never retry a mutation.
// The caller checks generation and component lifetime before publishing either result.
pub async fn submit(
    ui: Ui,
    generation: u64,
    body: Value,
) -> Result<Value, (String, Option<Value>)> {
    let kind = body["kind"].clone();
    let mutation = body["action"] != "organizer_list";
    let save = body["action"] == "organizer_save";
    match request(body).await {
        Ok(value) if valid_reply(&value, &kind, save) => Ok(value),
        Ok(_) => Err(("incomplete_reply".into(), None)),
        Err(error) => {
            let latest = if mutation
                && error.contains("ORGANIZER_CONFLICT")
                && ui.generation.get_untracked() == generation
            {
                request(json!({"action":"organizer_list","kind":kind,"input":null}))
                    .await
                    .ok()
                    .filter(|reply| valid_reply(reply, &kind, false))
                    .and_then(|mut reply| reply.get_mut("organizer").map(Value::take))
            } else {
                None
            };
            Err((error, latest))
        }
    }
}

pub fn text(ui: Ui, en: &'static str, de: &'static str) -> &'static str {
    if translation::language(ui) == "de" {
        de
    } else {
        en
    }
}

/// Reload acts on the whole collection, even while a draft is open.
pub fn reload_button(
    ui: Ui,
    en: &'static str,
    de: &'static str,
    reload: impl Fn() + 'static,
) -> impl IntoView {
    let label = move || text(ui, en, de);
    view! {
        <button type="button" class="organizer__icon organizer__reload"
            aria-label=label title=label disabled=move || ui.busy.get()
            on:click=move |_| reload()>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none"
                stroke="currentColor" stroke-width="2" stroke-linecap="round"
                stroke-linejoin="round" aria-hidden="true">
                <path d="M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5"/>
            </svg>
        </button>
    }
}

// Display only actionable feedback. A transport error may contain a private path.
pub fn recovery(error: &str, language: &str) -> &'static str {
    let (en, de) = if error == "conflict_refreshed" {
        (
            "This item changed. Saved items were refreshed and your draft is kept. Select the item again to edit the latest version.",
            "Der Eintrag wurde geändert. Die Liste wurde aktualisiert und dein Entwurf bleibt erhalten. Wähle den Eintrag erneut aus, um die aktuelle Version zu bearbeiten.",
        )
    } else if error.contains("ORGANIZER_CONFLICT") {
        (
            "This item changed. Your draft is kept. Reload and select the item again to edit the latest version.",
            "Der Eintrag wurde geändert. Dein Entwurf bleibt erhalten. Lade die Daten neu und wähle den Eintrag erneut aus, um die aktuelle Version zu bearbeiten.",
        )
    } else if error.contains("ORGANIZER_CORRUPT") {
        (
            "The organizer could not be read. No saved data was changed.",
            "Der Organizer konnte nicht gelesen werden. Gespeicherte Daten blieben unverändert.",
        )
    } else if error.contains("ORGANIZER_LIMIT")
        || error.contains("storage is full")
        || error.contains("Too many items")
    {
        (
            "The organizer is full. Remove unneeded items and try again.",
            "Der Organizer ist voll. Entferne nicht mehr benötigte Einträge und versuche es erneut.",
        )
    } else if error.contains("Revision exhausted") {
        (
            "This item has reached its revision limit. Save your changes in a new item.",
            "Dieser Eintrag hat sein Versionslimit erreicht. Speichere die Änderungen in einem neuen Eintrag.",
        )
    } else if error.contains("ORGANIZER_INVALID") {
        (
            "Check the title, text length and any dates or times. Your draft is kept.",
            "Prüfe Titel, Textlänge und mögliche Datums- oder Zeitangaben. Dein Entwurf bleibt erhalten.",
        )
    } else if error.contains("Vault is locked") {
        (
            "The account was locked or the operation was cancelled. Unlock if needed and reload your saved items.",
            "Das Konto wurde gesperrt oder der Vorgang abgebrochen. Entsperre bei Bedarf das Konto und lade die Einträge neu.",
        )
    } else if error == "session_changed" {
        (
            "The session or operation changed. Reload your saved items before trying again.",
            "Die Sitzung oder der Vorgang hat sich geändert. Lade die gespeicherten Einträge vor dem nächsten Versuch neu.",
        )
    } else {
        (
            "Could not confirm the result. Your draft is kept. Reload your saved items before trying again.",
            "Das Ergebnis ist unklar. Dein Entwurf bleibt erhalten. Lade die gespeicherten Einträge vor dem nächsten Versuch neu.",
        )
    };
    if language == "de" { de } else { en }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organizer_save_requires_the_committed_item_and_all_lists() {
        for key in ["notes", "events", "tasks"] {
            let kind = json!(key);
            let mut reply = json!({"organizer":{"notes":[],"tasks":[],"events":[]}});
            assert!(valid_reply(&reply, &kind, false));
            assert!(!valid_reply(&reply, &kind, true));
            reply["saved"] = json!({"id":"item","revision":2});
            reply["organizer"][key] = json!([{"id":"item","revision":1}]);
            assert!(!valid_reply(&reply, &kind, true));
            reply["organizer"][key][0] = reply["saved"].clone();
            assert!(valid_reply(&reply, &kind, true));
            reply["saved"]["revision"] = json!(2.0);
            reply["organizer"][key][0] = reply["saved"].clone();
            assert!(valid_reply(&reply, &kind, true));
            reply["organizer"][key] = Value::Null;
            assert!(!valid_reply(&reply, &kind, false));
        }
    }

    #[test]
    fn organizer_failed_reads_require_recovery_before_writing() {
        assert!(needs_reload("organizer_list", "transport"));
        for action in ["organizer_save", "organizer_delete"] {
            assert!(needs_reload(action, "ORGANIZER_CORRUPT"));
            assert!(needs_reload(action, "ORGANIZER_CONFLICT"));
            assert!(needs_reload(action, "incomplete_reply"));
            assert!(needs_reload(action, "Invalid response"));
            assert!(!needs_reload(action, "ORGANIZER_INVALID"));
            assert!(!needs_reload(action, "ORGANIZER_LIMIT"));
        }
    }

    #[test]
    fn organizer_recovery_localizes_without_leaking_transport_details() {
        for (error, en, de) in [
            ("ORGANIZER_CONFLICT", "select", "erneut"),
            ("conflict_refreshed", "refreshed", "aktualisiert"),
            ("ORGANIZER_CORRUPT", "No saved data", "unverändert"),
            ("ORGANIZER_LIMIT", "full", "voll"),
            ("ORGANIZER_INVALID: Too many items", "full", "voll"),
            ("ORGANIZER_INVALID: Invalid date", "Check", "Prüfe"),
            ("session_changed", "session", "Sitzung"),
            ("Vault is locked", "Unlock", "Entsperre"),
            ("private/path", "Reload", "Lade"),
        ] {
            assert!(recovery(error, "en").contains(en));
            assert!(recovery(error, "de").contains(de));
            assert!(!recovery(error, "de").contains("private/path"));
        }
    }
}
