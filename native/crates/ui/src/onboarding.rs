use super::*;

pub fn existing_date(ui: Ui, de: bool) -> String {
    match ui.status.with(|s| s["accountCreated"].as_f64()) {
        Some(ms) => {
            let format = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&format, &"dateStyle".into(), &"long".into());
            let day: String = js_sys::Date::new(&ms.into())
                .to_locale_date_string(if de { "de-DE" } else { "en" }, &format)
                .into();
            if de {
                format!("Auf diesem PC besteht ein Konto vom {day}.")
            } else {
                format!("An account created on {day} exists on this PC.")
            }
        }
        None if de => {
            "Auf diesem PC besteht ein Konto. Das Datum konnte nicht gelesen werden.".into()
        }
        None => "An account exists on this PC. Its creation date could not be read.".into(),
    }
}

#[component]
pub fn Existing(ui: Ui, german: RwSignal<bool>, password: RwSignal<String>) -> impl IntoView {
    let confirmed = RwSignal::new(false);
    let date = move || ui.status.with(|s| s["accountCreated"].as_f64());
    let de = move || german.get();
    view! {
        <section class="onboarding">
            <Show when=move||date().is_some()>
                <details on:toggle=move|_|confirmed.set(false)>
                    <summary>{move||if de(){"Mit einem neuen Konto beginnen"}else{"Start with a new account"}}</summary>
                    <p>{move||if de(){"Der verschlüsselte Tresor und alle Workspaces werden zusammen in den Archivordner verschoben. Zum Wiederherstellen brauchst du das bisherige Passwort oder die Phrase. Bewahre das Archiv vor einer Deinstallation separat auf."}else{"The encrypted vault and all workspaces will move together into Archived accounts. Keep the old password or recovery phrase for access. Back up the archive separately before uninstalling."}}</p>
                    <label><input type="checkbox" prop:checked=move||confirmed.get()
                        on:change=move|e|confirmed.set(event_target_checked(&e))/>
                        {move||if de(){"Alte Daten behalten und ein neues Konto einrichten."}else{"Keep the old data and set up a new account."}}
                    </label>
                    <button disabled=move||!confirmed.get() || ui.busy.get() on:click=move|_|{
                        if confirmed.get_untracked() && !ui.busy.get_untracked() {
                            password.set(String::new());
                            confirmed.set(false);
                            ui.run(json!({"action":"archive_account","created":ui.status.get_untracked()["accountCreated"]}));
                        }
                    }>{move||if de(){"Konto ins Archiv verschieben"}else{"Move account to archive"}}</button>
                </details>
            </Show>
        </section>
    }
}

#[component]
pub fn FirstWorkspace(ui: Ui, done: RwSignal<bool>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let german = move || translation::language(ui) == "de";
    let created = move || ui.status.with(|s| s["workspace"].is_number());
    view! {
        <main class="auth-card native-auth onboarding">
            <p class="onboarding-step">{move||match (created(),german()){(true,true)=>"5 / 5 · Dokumente",(true,false)=>"5 / 5 · Documents",(false,true)=>"4 / 5 · Workspace",(false,false)=>"4 / 5 · Workspace"}}</p>
            <Show when=move||!created()>
                <h1>{move||if german(){"Dein erster Workspace"}else{"Your first workspace"}}</h1>
                <p>{move||if german(){"Gib deinem Projekt einen Namen. Dokumente und Suchindex werden verschlüsselt gespeichert."}else{"Name your project. Documents and the search index will be encrypted."}}</p>
                <label for="first-workspace">{move||if german(){"Name des Workspaces"}else{"Workspace name"}}</label>
                <input id="first-workspace" maxlength="128" prop:value=move||name.get() on:input=move|e|name.set(event_target_value(&e))/>
                <button class="primary" disabled=move||ui.busy.get()||name.with(|n|n.trim().is_empty())
                    on:click=move|_|ui.run(json!({"action":"create_workspace","name":name.get_untracked(),"plaintext_vectors":false}))>
                    {move||if german(){"Workspace anlegen"}else{"Create workspace"}}
                </button>
            </Show>
            <Show when=created>
                <h1>{move||if german(){"Dein erstes Dokument"}else{"Your first document"}}</h1>
                <p>{move||if german(){"Wähle eine lokale Datei aus. Weitere Dokumente kannst du später in der Bibliothek hinzufügen."}else{"Choose a local file. You can add more documents from the library later."}}</p>
                <button class="primary" disabled=move||ui.busy.get() on:click=move|_|{
                    done.set(true);
                    ui.run(json!({"action":"import"}));
                }>{move||if german(){"Dokument importieren"}else{"Import document"}}</button>
            </Show>
            <p role="alert">{move||shown(ui,&ui.error.get())}</p>
            <button class="onboarding-later" disabled=move||ui.busy.get() on:click=move|_|done.set(true)>
                {move||if german(){"Später in der Bibliothek"}else{"Later in the library"}}
            </button>
        </main>
    }
}
