use super::*;

pub(super) fn folder_label(org: &Value, id: i64) -> String {
    let Some(folders) = org["folders"].as_array() else {
        return String::new();
    };
    let mut path = Vec::new();
    let mut next = Some(id);
    while let Some(id) = next {
        let Some(folder) = folders.iter().find(|folder| folder["id"] == json!(id)) else {
            break;
        };
        path.push(folder["name"].as_str().unwrap_or_default());
        if path.len() == 32 {
            break;
        }
        next = folder["parent"].as_i64();
    }
    path.reverse();
    path.join(" / ")
}

pub(super) fn metadata(org: &Value, id: &Value) -> Value {
    org["documents"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"] == *id))
        .cloned()
        .unwrap_or(Value::Null)
}

#[component]
fn FolderOptions(organization: RwSignal<Value>) -> impl IntoView {
    move || {
        let state = organization.get();
        state["folders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|folder| folder["id"].as_i64())
            .map(|id| view! {<option value=id.to_string()>{folder_label(&state,id)}</option>})
            .collect_view()
    }
}

#[component]
pub(super) fn LibraryOrganization(
    ui: Ui,
    organization: RwSignal<Value>,
    filter: RwSignal<String>,
    order: RwSignal<String>,
) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let open = RwSignal::new(false);
    let status = RwSignal::new(None::<Result<String, String>>);
    let selected_folder = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());
    let parent = RwSignal::new(String::new());
    let moving = RwSignal::new(Vec::<i64>::new());
    let target = RwSignal::new(String::new());
    let deleting = RwSignal::new(false);
    let editing = RwSignal::new(0i64);
    let tags = RwSignal::new(String::new());
    let workspace = Memo::new(move |_| ui.status.get()["workspace"].as_u64());
    let apply = move |params: Value, message: &'static str| {
        if ui.busy.get_untracked() {
            return;
        }
        let Some(id) = workspace.get_untracked() else {
            return;
        };
        let generation = ui.generation.get_untracked();
        ui.busy.set(true);
        status.set(None);
        spawn_local(async move {
            let response =
                request(json!({"action":"library_organization","workspace":id,"request":params}))
                    .await;
            if ui.generation.try_get_untracked() != Some(generation)
                || workspace.try_get_untracked() != Some(Some(id))
            {
                return;
            }
            ui.busy.set(false);
            match response {
                Ok(value) => {
                    let chosen = filter.get_untracked();
                    if let Ok(folder_id) = chosen.parse::<i64>()
                        && folder_label(&value["organization"], folder_id).is_empty()
                    {
                        filter.set("all".into());
                    }
                    organization.set(value["organization"].clone());
                    if !message.is_empty() {
                        status.set(Some(Ok(message.into())));
                    }
                }
                Err(error) => status.set(Some(Err(error))),
            }
        });
    };
    Effect::new(move |_| {
        let active = workspace.get();
        organization.set(Value::Null);
        filter.set("all".into());
        open.set(false);
        moving.set(Vec::new());
        selected_folder.set(String::new());
        editing.set(0);
        deleting.set(false);
        status.set(None);
        if let Some(id) = active {
            // Workspace selection owns the global busy state. This read only
            // publishes back to the workspace that initiated it.
            spawn_local(async move {
                let response=request(json!({"action":"library_organization","workspace":id,"request":{"command":"list"}})).await;
                if workspace.try_get_untracked() == Some(Some(id))
                    && organization
                        .try_get_untracked()
                        .is_some_and(|v| v.is_null())
                {
                    match response {
                        Ok(value) => organization.set(value["organization"].clone()),
                        Err(error) => status.set(Some(Err(error))),
                    }
                }
            });
        }
    });
    let selected_id = move || selected_folder.get_untracked().parse::<i64>().ok();
    view! {
        <Show when=move||workspace.get().is_some()>
            <div class="toolbar native-library-organization">
                <label>"Show folder "<select aria-label="Show folder" prop:value=move||filter.get() on:change=move|event|filter.set(event_target_value(&event))>
                    <option value="all">"All documents"</option><option value="unfiled">"Unfiled"</option><option value="pinned">"Pinned"</option>
                    <FolderOptions organization=organization/>
                    {move||organization.get()["documents"].as_array().into_iter().flatten()
                        .flat_map(|doc|doc["tags"].as_array().into_iter().flatten())
                        .filter_map(Value::as_str).map(str::to_owned).collect::<std::collections::BTreeSet<_>>()
                        .into_iter().map(|tag|view!{<option value=format!("tag:{tag}")>{format!("Tag: {tag}")}</option>}).collect_view()}
                </select></label>
                <label>
                    {move||if german(){"Dokumente sortieren"}else{"Sort documents"}}
                    <select prop:value=move||order.get() on:change=move|event|order.set(event_target_value(&event))>
                        <option value="added">{move||if german(){"Importdatum"}else{"Date added"}}</option>
                        <option value="filename">{move||if german(){"Dateiname"}else{"Filename"}}</option>
                    </select>
                </label>
                <button type="button" aria-expanded=move||open.get().to_string() on:click=move|_|{
                    open.update(|value|*value= !*value);
                    if open.get_untracked() {apply(json!({"command":"list"}),"");}
                }>"Organize library"</button>
            </div>
            <Show when=move||open.get()>
                <section class="native-organize-panel" aria-label="Organize library">
                    <fieldset><legend>"Folders"</legend>
                        <div class="toolbar">
                            <input aria-label="Folder name" placeholder="Folder name" maxlength="200" prop:value=move||name.get() on:input=move|event|name.set(event_target_value(&event))/>
                            <label>"Parent "<select aria-label="Parent folder" prop:value=move||parent.get() on:change=move|event|parent.set(event_target_value(&event))><option value="">"Top level"</option><FolderOptions organization=organization/></select></label>
                            <button type="button" disabled=move||ui.busy.get()||organizer_blank(&name.get()) on:click=move|_|apply(json!({"command":"create_folder","name":name.get_untracked(),"parent":parent.get_untracked().parse::<i64>().ok()}),"Folder created")>"Create folder"</button>
                        </div>
                        <div class="toolbar">
                            <select aria-label="Manage folder" prop:value=move||selected_folder.get() on:change=move|event|{selected_folder.set(event_target_value(&event));deleting.set(false);}><option value="">"Select a folder"</option><FolderOptions organization=organization/></select>
                            <button type="button" disabled=move||ui.busy.get()||selected_folder.get().is_empty()||organizer_blank(&name.get()) on:click=move|_|{
                                if let Some(id)=selected_id(){apply(json!({"command":"rename_folder","id":id,"name":name.get_untracked()}),"Folder renamed");}
                            }>"Rename folder"</button>
                            <button type="button" disabled=move||ui.busy.get()||selected_folder.get().is_empty() on:click=move|_|deleting.set(true)>"Delete folder"</button>
                            <Show when=move||deleting.get()><p>"Subfolders will be removed and their documents will become unfiled."</p>
                                <button type="button" disabled=move||ui.busy.get() on:click=move|_|{
                                    if let Some(id)=selected_id(){apply(json!({"command":"delete_folder","id":id}),"Folder deleted");selected_folder.set(String::new());}
                                    deleting.set(false);
                                }>"Confirm folder deletion"</button><button type="button" on:click=move|_|deleting.set(false)>"Cancel"</button>
                            </Show>
                        </div>
                    </fieldset>
                    <fieldset><legend>"File documents"</legend>
                        <div class="native-organize-documents">
                            {move||ui.docs.get().into_iter().filter_map(|row|row["id"].as_i64().map(|id|(id,row))).map(|(id,row)|view!{
                                <label><input type="checkbox" disabled=move||ui.busy.get()
                                    prop:checked=move||moving.get().contains(&id)
                                    on:change=move|_|moving.update(|ids|{if ids.contains(&id){ids.retain(|value|*value!=id);}else{ids.push(id);}})/>{row["title"].as_str().unwrap_or_default().to_owned()}</label>
                            }).collect_view()}
                        </div>
                        <div class="toolbar">
                            <select aria-label="Destination folder" prop:value=move||target.get() on:change=move|event|target.set(event_target_value(&event))><option value="">"Unfiled"</option><FolderOptions organization=organization/></select>
                            <button type="button" disabled=move||ui.busy.get()||moving.get().is_empty() on:click=move|_|apply(json!({"command":"file_documents","documents":moving.get_untracked(),"folder":target.get_untracked().parse::<i64>().ok()}),"Documents filed")>"Move selected documents"</button>
                        </div>
                    </fieldset>
                    <fieldset><legend>"Pins and tags"</legend>
                        <div class="toolbar">
                            <select aria-label="Document to organize" prop:value=move||editing.get().to_string() on:change=move|event|{
                                let id=event_target_value(&event).parse::<i64>().unwrap_or_default();
                                editing.set(id);
                                let row=metadata(&organization.get_untracked(),&json!(id));
                                tags.set(row["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"));
                            }><option value="0">"Select a document"</option>{move||ui.docs.get().into_iter().map(|doc|view!{<option value=doc["id"].to_string()>{doc["title"].as_str().unwrap_or_default().to_owned()}</option>}).collect_view()}</select>
                            <button type="button" disabled=move||ui.busy.get()||editing.get()==0 on:click=move|_|{let id=editing.get_untracked();let pinned=metadata(&organization.get_untracked(),&json!(id))["pinned"]==true;apply(json!({"command":"pin","document":id,"pinned":!pinned}),"Pin updated");}>{move||if metadata(&organization.get(),&json!(editing.get()))["pinned"]==true{"Unpin document"}else{"Pin document"}}</button>
                        </div>
                        <label>"Tags, one per line"<textarea aria-label="Tags, one per line" rows="3" prop:value=move||tags.get() disabled=move||ui.busy.get()||editing.get()==0 on:input=move|event|tags.set(event_target_value(&event))/></label>
                        <button type="button" disabled=move||ui.busy.get()||editing.get()==0 on:click=move|_|apply(json!({"command":"tags","document":editing.get_untracked(),"tags":tags.get_untracked().lines().collect::<Vec<_>>()}),"Tags saved")>"Save tags"</button>
                    </fieldset>
                    {move||match status.get(){
                        Some(Ok(text))=>view!{<p role="status">{text}</p>}.into_any(),
                        Some(Err(error))=>view!{<p role="alert" class="error">{error}</p>}.into_any(),
                        None=>().into_any()
                    }}
                </section>
            </Show>
        </Show>
    }
}
