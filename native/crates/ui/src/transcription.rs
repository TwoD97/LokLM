use super::*;
use loklm_ui::batch::{self, named_segments, transcript_text};
use std::collections::BTreeSet;

/// Label a speaker only where it changes, as the original transcript does.
fn collapse_speakers(mut segments: Vec<Value>) -> Vec<Value> {
    let mut previous = Value::Null;
    for segment in &mut segments {
        let speaker = segment["speaker"].clone();
        if speaker == previous
            && let Some(fields) = segment.as_object_mut()
        {
            fields.remove("speaker");
        }
        previous = speaker;
    }
    segments
}

#[wasm_bindgen(inline_js = r#"
export async function beginCapture() {
  if (!navigator.mediaDevices?.getUserMedia || !globalThis.MediaRecorder) {
    throw new Error('Microphone capture is unavailable in this desktop WebView.') // media::UNAVAILABLE
  }
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true })
  try {
    const recorder = new MediaRecorder(stream)
    const parts = []
    let size = 0
    const capture = { recorder, stream, discarded: false, overflow: false }
    let timer
    capture.output = new Promise((resolve, reject) => {
      recorder.ondataavailable = ({ data }) => {
        size += data.size
        if (!capture.discarded && size <= 8 * 1024 * 1024) parts.push(data)
        if (size > 8 * 1024 * 1024) {
          capture.overflow = true
          if (recorder.state !== 'inactive') recorder.stop()
        }
      }
      recorder.onstop = () => {
        clearTimeout(timer)
        stream.getTracks().forEach(track => track.stop())
        if (capture.discarded) return resolve('')
        if (capture.overflow) return reject(new Error('Microphone recording exceeded 8 MiB.'))
        const reader = new FileReader()
        reader.onload = () => resolve(capture.discarded ? '' : String(reader.result).split(',', 2)[1] || '')
        reader.onerror = () => reject(new Error('Could not read the microphone recording.'))
        reader.readAsDataURL(new Blob(parts, { type: recorder.mimeType }))
      }
      recorder.onerror = () => {
        capture.discarded = true
        clearTimeout(timer)
        stream.getTracks().forEach(track => track.stop())
        reject(new Error('Microphone recording failed.'))
      }
    })
    capture.output.catch(() => {})
    recorder.start(250)
    timer = setTimeout(() => {
      if (recorder.state !== 'inactive') recorder.stop()
    }, 300000)
    return capture
  } catch (error) {
    stream.getTracks().forEach(track => track.stop())
    throw error
  }
}
export function captureOutput(capture) { return capture.output }
export function finishCapture(capture, discard) {
  capture.discarded = discard
  if (capture.recorder.state !== 'inactive') capture.recorder.stop()
  if (discard) capture.stream.getTracks().forEach(track => track.stop())
  return capture.output
}
"#)]
unsafe extern "C" {
    #[wasm_bindgen(js_name = beginCapture)]
    fn begin_capture() -> js_sys::Promise;
    #[wasm_bindgen(js_name = captureOutput)]
    fn capture_output(capture: &JsValue) -> js_sys::Promise;
    #[wasm_bindgen(js_name = finishCapture)]
    fn finish_capture(capture: &JsValue, discard: bool) -> js_sys::Promise;
}

fn microphone_error(error: &JsValue, german: bool) -> String {
    let field = |name: &str| js_sys::Reflect::get(error, &name.into()).ok().and_then(|v| v.as_string());
    loklm_ui::media::microphone_error(field("name").as_deref(), field("message").as_deref(), german)
}

#[component]
pub fn Transcription(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let language = RwSignal::new("auto".to_owned());
    let model = RwSignal::new("base".to_owned());
    let translate = RwSignal::new(false);
    let diarize = RwSignal::new(false);
    let speakers = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let progress = RwSignal::new(Value::Null);
    let result = RwSignal::new(Value::Null);
    let queue = RwSignal::new(Vec::<Value>::new());
    let selected = RwSignal::new(0usize);
    let incoming = StoredValue::new(Vec::<Value>::new());
    let edits = RwSignal::new(batch::Edits::new());
    let recording = RwSignal::new(false);
    let seconds = RwSignal::new(0u32);
    let capture = StoredValue::new_local(None::<JsValue>);
    let error = RwSignal::new(String::new());
    let partial = RwSignal::new(false);
    let workspace_id = Memo::new(move |_| ui.status.with(|status| status["workspace"].as_u64()));
    let saved = Memo::new(move |_| workspace_id.get().is_some_and(|id| {
        edits.with(|map| map.get(&selected.get()).is_some_and(|row| row.saved_in.contains(&id)))
    }));
    let names = Memo::new(move |_| edits.with(|map| {
        map.get(&selected.get()).map(|row| row.names.clone()).unwrap_or_default()
    }));
    let unsaved = Memo::new(move |_| queue.with(|rows| result.with(|single| {
        edits.with(|map| batch::unsaved(rows, single, map))
    })));
    let targets = Memo::new(move |_| workspace_id.get().map(|id| queue.with(|rows| {
        edits.with(|map| batch::save_targets(rows, map, id))
    })).unwrap_or_default());
    let display = move || named_segments(&result.get(), &names.get());
    let display_snapshot = move || named_segments(&result.get_untracked(), &names.get_untracked());
    let reset = move || {
        result.set(Value::Null);
        queue.set(vec![]);
        edits.set(batch::Edits::new());
        selected.set(0);
        error.set(String::new());
        partial.set(false);
        ui.speech_cancelled.set(false);
    };
    Effect::new(move |_| {
        let _ = ui.generation.get();
        if let Some(handle) = capture.get_value() {
            let _ = finish_capture(&handle, true);
            capture.set_value(None);
        }
        recording.set(false);
        ui.capture_state.set(Capture::Idle);
        ui.speech_active.set(false);
        ui.speech_cancelled.set(false);
        pending.set(false);
        progress.set(Value::Null);
        incoming.set_value(vec![]);
        // Cancelling another route retires work, but the transcript belongs
        // to the unlocked session and may be the only copy of a recording.
        if ui.status.with_untracked(|s| s["unlocked"] == true) {
            return;
        }
        reset();
    });
    let speaker_count = move || {
        let count = loklm_ui::media::speaker_count(diarize.get_untracked(), &speakers.get_untracked());
        if count.is_none() {
            error.set(if ui.status.with_untracked(|status| status["settings"]["language"] == "de") {
                "Sprecheranzahl als ganze Zahl von 0 bis 20 eingeben."
            } else {
                "Enter a whole number from 0 to 20 for speakers."
            }.into());
        }
        count
    };
    let start = move |multiple: bool, recording: Option<String>, retry: Option<usize>, drop_id: Option<u32>| {
        if ui.busy.get_untracked() || (retry.is_none() && unsaved.get_untracked()) {
            return;
        }
        let Some(count) = speaker_count() else { return };
        let epoch = ui.generation.get_untracked();
        ui.busy.set(true);
        ui.speech_active.set(true);
        ui.speech_cancelled.set(false);
        pending.set(true);
        progress.set(if drop_id.is_some() || recording.is_some() {
            json!({"phase":"decoding"})
        } else {
            Value::Null
        });
        // A dismissed picker must not clear the previous result or retry slot.
        incoming.set_value(vec![]);
        let previous_error = error.get_untracked();
        error.set(String::new());
        let present = move |data: Value, recovered: bool| {
            partial.set(recovered);
            edits.set(batch::Edits::new());
            result.set(data);
        };
        let options = json!({"model":model.get_untracked(),"language":language.get_untracked(),
            "translate":translate.get_untracked(),"diarize":diarize.get_untracked(),
            "speakers":count});
        let current = move || {
            ui.generation.try_get_untracked() == Some(epoch)
                && pending.try_get_untracked().is_some()
        };
        spawn_local(async move {
            let response = request_stream(
                json!({"action":"transcribe_audio","options":options,"multiple":multiple,"recording":recording,"drop_id":drop_id}),
                move |value| {
                    if current() && let Ok(mut value) = serde_wasm_bindgen::from_value::<Value>(value) {
                        // Drain in-flight rows until dispatch settles, including after Stop.
                        if multiple || retry.is_some() {
                            incoming.update_value(|rows| batch::receive(rows, &value));
                        }
                        if !value["queue_item"].is_object() {
                            if retry.is_none() && value["transcript"].is_object() {
                                queue.set(vec![]);
                                selected.set(0);
                                present(value["transcript"].take(), true);
                                value["recognized"] = json!(true);
                            }
                            if retry.is_some() {
                                value["transcript"] = Value::Null;
                            }
                            progress.set(value);
                        }
                    }
                },
            )
            .await;
            if !current() {
                return;
            }
            ui.speech_active.set(false);
            ui.busy.set(ui.stop_pending.get_untracked());
            pending.set(false);
            let recognized = progress.with_untracked(|stage| stage["recognized"] == true);
            progress.set(Value::Null);
            let mut rows = vec![];
            incoming.update_value(|items| std::mem::swap(items, &mut rows));
            if let Some(index) = retry {
                let replacement = match response {
                    Ok(value) if value["transcript"].is_object() => Some(value),
                    Err(reason) if !rows.is_empty() && !ui.speech_cancelled.get_untracked() => {
                        error.set(rejection(ui, &reason));
                        rows.pop().map(|mut row| {
                            row["error"] = json!(reason);
                            row
                        })
                    }
                    Err(reason) if !ui.speech_cancelled.get_untracked() => {
                        error.set(rejection(ui, &reason));
                        return;
                    }
                    _ => rows.pop(),
                };
                let Some(row) = replacement else {
                    error.set(previous_error);
                    return;
                };
                let mut replaced = false;
                queue.update(|items| replaced = batch::replace_failed(items, index, row));
                if replaced {
                    result.set(queue.with_untracked(|items| items[index]["transcript"].clone()));
                    partial.set(queue.with_untracked(|items| items[index]["partial"] == true));
                    edits.update(|map| { map.remove(&index); });
                } else {
                    error.set(if ui.status.get_untracked()["settings"]["language"] == "de" {
                        "Die Warteschlange überschreitet 8 MiB."
                    } else {
                        "Queue result exceeds 8 MiB."
                    }.into());
                }
                return;
            }
            match response {
                Ok(mut value) if value["queue"].is_array() => {
                    if let Value::Array(final_rows) = value["queue"].take() {
                        rows = batch::finish(final_rows, rows);
                    }
                }
                Ok(mut value) if value["transcript"].is_object() => {
                    queue.set(vec![]);
                    selected.set(0);
                    present(value["transcript"].take(), false);
                }
                Err(reason) if !ui.speech_cancelled.get_untracked() => error.set(rejection(ui, &reason)),
                _ if rows.is_empty() && !recognized => error.set(previous_error),
                _ => {}
            }
            if !rows.is_empty() {
                let index = batch::selection(&rows);
                let item = &rows[index];
                present(item["transcript"].clone(), item["partial"] == true);
                if let Some(reason) = item["error"].as_str() {
                    error.set(rejection(ui, reason));
                }
                queue.set(rows);
                selected.set(index);
            }
        });
    };
    let dragging = file_drop::listen(ui, active, true, move |id, multiple| {
        if unsaved.get_untracked() {
            ui.error.set(if german() {
                "Vor dem Ablegen zuerst die aktuelle Transkription speichern oder verwerfen."
            } else {
                "Save or discard the current transcription before dropping new files."
            }.into());
            return;
        }
        start(multiple, None, None, Some(id));
    });
    Effect::new(move |_| {
        if ui.capture_state.get() == Capture::Discarding && let Some(handle) = capture.get_value() {
            let _ = finish_capture(&handle, true);
        }
    });
    on_cleanup(move || {
        if let Some(Some(handle)) = capture.try_get_value() {
            let _ = finish_capture(&handle, true);
        }
    });
    let record = move |_| {
        if let Some(handle) = capture.get_value() {
            recording.set(false);
            let _ = finish_capture(&handle, false);
            return;
        }
        if ui.busy.get_untracked() || unsaved.get_untracked() {
            return;
        }
        if speaker_count().is_none() {
            return;
        }
        let epoch = ui.generation.get_untracked();
        ui.busy.set(true);
        ui.capture_state.set(Capture::Active);
        error.set(String::new());
        let opening = begin_capture();
        spawn_local(async move {
            let current = || ui.generation.try_get_untracked() == Some(epoch)
                && recording.try_get_untracked().is_some();
            let output = match JsFuture::from(opening).await {
                Ok(handle) if current() && ui.capture_state.get_untracked() == Capture::Active => {
                    capture.set_value(Some(handle.clone()));
                    seconds.set(0);
                    recording.set(true);
                    let began = js_sys::Date::now();
                    let timer = gloo_timers::callback::Interval::new(1000, move || {
                        if recording.try_get_untracked() == Some(true) {
                            seconds.set(((js_sys::Date::now() - began) / 1000.0).min(300.0) as u32);
                        }
                    });
                    // Manual stop, timeout, track loss and overflow all settle this promise.
                    let output = JsFuture::from(capture_output(&handle)).await;
                    drop(timer);
                    output
                }
                Ok(handle) => {
                    let _ = finish_capture(&handle, true);
                    if current() {
                        ui.capture_state.set(Capture::Idle);
                        ui.busy.set(false);
                    }
                    return;
                }
                Err(reason) => Err(reason),
            };
            if !current() {
                return;
            }
            capture.set_value(None);
            recording.set(false);
            let accept = ui.capture_state.get_untracked() == Capture::Active;
            ui.capture_state.set(Capture::Idle);
            ui.busy.set(false);
            if accept {
                match output {
                    Ok(data) => match data.as_string().filter(|value| !value.is_empty()) {
                        Some(audio) => start(false, Some(audio), None, None),
                        None => error.set(if german() {"Die Aufnahme ist leer."} else {"The recording is empty."}.into()),
                    },
                    Err(reason) => error.set(microphone_error(&reason, german())),
                }
            }
        });
    };
    let save = move |all: bool| {
        if ui.busy.get_untracked() {
            return;
        }
        let Some(workspace) = workspace_id.get_untracked() else { return };
        let indices = if all {
            targets.get_untracked()
        } else if saved.get_untracked() {
            return;
        } else {
            vec![selected.get_untracked()]
        };
        if indices.is_empty() { return; }
        let generation = ui.generation.get_untracked();
        ui.busy.set(true);
        spawn_local(async move {
            let current = || {
                if ui.generation.try_get_untracked() != Some(generation) || edits.is_disposed() {
                    return false;
                }
                if ui.workspace().as_u64() != Some(workspace) {
                    ui.busy.set(false);
                    return false;
                }
                true
            };
            for index in indices {
                if !current() { return; }
                let data = if all {
                    queue.with_untracked(|rows| rows[index]["transcript"].clone())
                } else {
                    result.get_untracked()
                };
                let labels = edits.with_untracked(|map| {
                    map.get(&index).map(|row| row.names.clone()).unwrap_or_default()
                });
                let text = transcript_text(&named_segments(&data, &labels));
                if text.is_empty() { continue; }
                let markdown = data["segments"].as_array().is_some_and(|segments| {
                    segments.iter().any(|segment| segment["speaker"].is_string())
                });
                let reply = request(json!({"action":"save_transcript","workspace":workspace,
                    "text":text,"markdown":markdown})).await;
                if !current() { return; }
                match reply {
                    Ok(value) => {
                        if let Some(documents) = value["documents"].as_array() {
                            ui.docs.set(documents.clone());
                        }
                        edits.update(|map| {
                            let row = map.entry(index).or_default();
                            row.saved_in.insert(workspace);
                            row.failures.remove(&workspace);
                        });
                        ui.message.set(value["message"].as_str().unwrap_or_default().to_owned());
                    }
                    Err(reason) => edits.update(|map| {
                        map.entry(index).or_default().failures.insert(workspace, reason);
                    }),
                }
            }
            ui.busy.set(false);
        });
    };
    view! {
        <section class="transcription">
            <header class="transcription__header"><h1>{move||if german(){"Transkription"}else{"Transcription"}}</h1></header>
            <div class="transcription__body">
                // Rows and wording follow the original view (tx.* keys). The model,
                // translation and queue controls are native additions.
                // As in the original, inputs give way to progress and results.
                <div hidden=move||pending.get()||!result.with(Value::is_null)||!error.with(String::is_empty)
                    ||ui.speech_cancelled.get()||!queue.with(Vec::is_empty)>
                    <div class="transcription__controls">
                        <label class="transcription__field" title=move||if german(){"Die im Audio gesprochene Sprache. Auto-Erkennung reicht meist; bei kurzen oder gemischtsprachigen Clips erzwingen."}else{"The language spoken in the audio. Auto-detect usually works; force it for short or mixed-language clips."}>{move||if german(){"Audiosprache"}else{"Audio language"}}
                            <select disabled=move||ui.busy.get() prop:value=move||language.get() on:change=move|event|language.set(event_target_value(&event))>
                                <option value="auto">{move||if german(){"Automatisch"}else{"Auto"}}</option>
                                {["en","de","fr","es","it","pt","nl","pl","ru","ja","zh","ko"].into_iter().zip(["English","Deutsch","Français","Español","Italiano","Português","Nederlands","Polski","Русский","日本語","中文","한국어"]).map(|(value,name)|view!{<option value=value>{name}</option>}).collect_view()}
                            </select>
                        </label>
                        <label class="transcription__field">{move||if german(){"Modell"}else{"Model"}}
                            <select disabled=move||ui.busy.get() prop:value=move||model.get() on:change=move|event|model.set(event_target_value(&event))>
                                <option value="tiny">"Tiny"</option><option value="base">"Base"</option><option value="small">"Small"</option><option value="medium">"Medium"</option>
                            </select>
                        </label>
                        <div class="transcription__options">
                            <label class="transcription__check"><input type="checkbox" disabled=move||ui.busy.get() prop:checked=move||translate.get() on:change=move|_|translate.update(|v|*v= !*v)/>{move||if german(){"Ins Englische übersetzen"}else{"Translate to English"}}</label>
                            <label class="transcription__check"><input type="checkbox" disabled=move||ui.busy.get() prop:checked=move||diarize.get() on:change=move|_|diarize.update(|v|*v= !*v)/>{move||if german(){"Sprecher erkennen"}else{"Identify speakers"}}</label>
                            <Show when=move||diarize.get()>
                                <input class="transcription__speakers-input" type="number" min="0" max="20" placeholder="auto"
                                    aria-label=move||if german(){"Sprecher (0 = auto)"}else{"Speakers (0 = auto)"} title=move||if german(){"Sprecher (0 = auto)"}else{"Speakers (0 = auto)"}
                                    disabled=move||ui.busy.get() prop:value=move||speakers.get() on:input=move|event|speakers.set(event_target_value(&event))/>
                            </Show>
                        </div>
                    </div>
                    <div class="transcription__controls transcription__input-actions" role="group"
                        aria-label=move||if german(){"Aufnahme und Dateiauswahl"}else{"Recording and file selection"}>
                        <button class=move||if recording.get(){"transcription__record is-recording"}else{"transcription__record"}
                            disabled=move||unsaved.get()||ui.busy.get()&&!recording.get() on:click=record>
                            <Show when=move||recording.get()><span class="transcription__rec-dot" aria-hidden="true"></span></Show>
                            {move||match (german(),recording.get()){
                                (true,true)=>"Aufnahme beenden",(false,true)=>"Stop recording",
                                (true,false)=>"Aufnehmen",(false,false)=>"Record",
                            }}
                        </button>
                        <Show when=move||recording.get()>
                            <span role="timer">{move||format!("{}:{:02} / 5:00 · 8 MiB",seconds.get()/60,seconds.get()%60)}</span>
                        </Show>
                        <button class="transcription__btn" disabled=move||unsaved.get()||ui.busy.get() on:click=move|_|start(false,None,None,None)>{move||if german(){"Audio auswählen"}else{"Choose audio"}}</button>
                        <button class="transcription__btn" disabled=move||unsaved.get()||ui.busy.get() on:click=move|_|start(true,None,None,None)>{move||if german(){"Audiodateien einreihen"}else{"Queue audio files"}}</button>
                    </div>
                    <button type="button" class=move||if dragging.get(){"transcription__drop transcription__drop--over"}else{"transcription__drop"}
                        disabled=move||unsaved.get()||ui.busy.get() on:click=move|_|start(true,None,None,None)>
                        <span>{move||if german(){"Audio hier ablegen oder aufnehmen. Dateien bleiben auf deinem Gerät."}else{"Drop audio here, or record. Files stay on your device."}}</span>
                        <span class="transcription__drop-limit">{move||if german(){"Bis zu acht Audio- oder Videodateien, je 512 MiB"}else{"Up to eight audio or video files, 512 MiB each"}}</span>
                    </button>
                </div>
                <Show when=move||pending.get()>
                    <p role="status" style="overflow-wrap:anywhere">{move||{
                        let stage=progress.get();
                        let label = batch::file_label(&stage, german());
                        let phase: String = match (german(),stage["phase"].as_str()){
                            (true,Some("decoding"))=>"Dekodiere…".into(),
                            (false,Some("decoding"))=>"Decoding…".into(),
                            (true,Some("transcribing"))=>format!("Transkribiere… {} %",stage["progress"]),
                            (false,Some("transcribing"))=>format!("Transcribing… {}%",stage["progress"]),
                            (true,Some("diarizing"))=>"Erkenne Sprecher…".into(),
                            (false,Some("diarizing"))=>"Identifying speakers…".into(),
                            (true,_)=>"Audio auswählen…".into(),
                            (false,_)=>"Choose audio…".into(),
                        };
                        if stage["total"].as_u64().unwrap_or_default()>1 {
                            format!("{label} · {phase}")
                        } else {phase}
                    }}</p>
                    <Show when=move||progress.with(|stage|stage["phase"].is_string())>
                        <div class="transcription__controls">
                            <Show when=move||progress.with(|stage|stage["phase"]=="transcribing")>
                                <progress max="100" value=move||progress.with(|stage|stage["progress"].as_u64().unwrap_or_default())
                                    aria-label=move||if german(){"Transkribiere"}else{"Transcribing"}></progress>
                            </Show>
                            <button class="transcription__btn" disabled=move||ui.stop_pending.get()||ui.speech_cancelled.get()
                                on:click=move|_|{if pending.get_untracked() && ui.speech_active.get_untracked(){ui.cancel();}}>{move||if german(){"Abbrechen"}else{"Cancel"}}</button>
                        </div>
                    </Show>
                </Show>
                <Show when=move||!pending.get()&&ui.speech_cancelled.get()>
                    <p role="status">{move||match (german(),result.get().is_null()){
                        (true,false)=>"Transkription abgebrochen. Bereits erkannte Abschnitte bleiben erhalten.",
                        (false,false)=>"Transcription cancelled. Previously recognized segments are retained.",
                        (true,true)=>"Transkription abgebrochen.",
                        (false,true)=>"Transcription cancelled.",
                    }}</p>
                </Show>
                <Show when=move||!pending.get()&&queue.with(|items|!items.is_empty())>
                    <div class="transcription__queue" role="group"
                        aria-label=move||if german(){"Warteschlange"}else{"Queue"}>
                        <label class="transcription__field">{move||if german(){"Datei in Warteschlange"}else{"Queued recording"}}
                            <select disabled=move||ui.busy.get()
                                prop:value=move||selected.get().to_string()
                                on:change=move|event|{
                                    let index=event_target_value(&event).parse::<usize>().unwrap_or_default();
                                    if !ui.busy.get_untracked() && let Some(item)=queue.with(|items|items.get(index).cloned()){
                                        selected.set(index);
                                        partial.set(item["partial"] == true);
                                        result.set(item["transcript"].clone());
                                        error.set(item["error"].as_str().filter(|reason|!reason.is_empty()).map(|reason|rejection(ui, reason)).unwrap_or_default());
                                    }
                                }>
                                {move||queue.get().into_iter().enumerate().map(|(index,item)|view!{
                                    <option value=index.to_string() prop:selected=move||selected.get()==index>{{
                                        let name = item["name"].as_str().unwrap_or_default();
                                        let suffix = if item["partial"] == true {
                                            if german(){" (teilweise)"}else{" (partial)"}
                                        } else if item["error"].is_string() {
                                            if german(){" (fehlgeschlagen)"}else{" (failed)"}
                                        } else {""};
                                        format!("{}. {name}{suffix}", index + 1)
                                    }}</option>
                                }).collect_view()}
                            </select>
                        </label>
                        <Show when=move||queue.with(|rows|rows.get(selected.get()).is_some_and(|row|row["error"].is_string()))>
                            <button class="transcription__btn" disabled=move||ui.busy.get()
                                on:click=move|_|start(false,None,Some(selected.get_untracked()),None)>
                                {move||if german(){"Datei für neuen Versuch auswählen"}else{"Choose file to retry"}}
                            </button>
                        </Show>
                        <button class="transcription__btn" disabled=move||ui.busy.get()||targets.with(Vec::is_empty)
                            on:click=move|_|save(true)>
                            {move||if german(){"Alle im Workspace speichern"}else{"Save all to workspace"}}
                        </button>
                    </div>
                </Show>
                <Show when=move||!error.get().is_empty()><p role="alert" class="transcription__error">{move||shown(ui,&error.get())}</p></Show>
                {move||workspace_id.get().map(|id| edits.with(|map| map.iter().filter_map(|(index,row)| {
                    let reason = row.failures.get(&id)?;
                    let label = queue.with(|rows| rows.get(*index).map(|item| {
                        format!("{}. {} · ", index + 1, item["name"].as_str().unwrap_or_default())
                    }).unwrap_or_default());
                    let message = if german() {"Speichern fehlgeschlagen"} else {"Could not save"};
                    let detail = format!("{label}{message} – {}", rejection(ui, reason));
                    Some(view!{<p role="alert" class="transcription__error">{detail}</p>})
                }).collect_view()))}
                <Show when=move||(!pending.get()||progress.with(|stage|stage["recognized"]==true))&&!result.with(Value::is_null)>
                    <div class="transcription__result">
                        <Show when=move||partial.get()&&!pending.get()>
                            <p role="status">{move||if german(){"Unvollständige Transkription. Export und Speicherung enthalten nur die erkannten Abschnitte."}else{"Partial transcript. Export and save include only the recovered segments."}}</p>
                        </Show>
                        <Show when=move||result.get()["warning"].is_string()>
                            <p role="status">{move||format!("{} {}",if german(){"Sprechererkennung fehlgeschlagen."}else{"Speaker identification failed."},rejection(ui,result.get()["warning"].as_str().unwrap_or_default()))}</p>
                        </Show>
                        <Show when=move||result.get()["text"].as_str().is_some_and(|text| !text.is_empty()) fallback=move||view!{<p role="status">{if german(){"Keine Sprache erkannt."}else{"No speech detected."}}</p>}>
                            <div class="transcription__actions" role="group"
                                aria-label=move||if german(){"Transkript"}else{"Transcript"}>
                                <button class="transcription__btn" disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"copy_text","text":transcript_text(&display_snapshot())}))>{move||if german(){"Kopieren"}else{"Copy"}}</button>
                                <button class="transcription__btn" disabled=move||ui.busy.get()||saved.get()||ui.status.get()["workspace"].is_null() on:click=move|_|save(false)>{move||match (german(),saved.get()){(true,true)=>"Im Workspace gespeichert",(false,true)=>"Saved to workspace",(true,false)=>"Im Workspace speichern",(false,false)=>"Save to workspace"}}</button>
                                <div class="transcription__export" role="group"
                                    aria-label=move||if german(){"Transkript exportieren"}else{"Export transcript"}>
                                    <span>{move||if german(){"Exportieren"}else{"Export"}}</span>
                                    {["txt","srt","vtt"].into_iter().map(|format|view!{<button class="transcription__btn" disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"export_transcript","format":format,"segments":display_snapshot()}))>{format.to_ascii_uppercase()}</button>}).collect_view()}
                                </div>
                            </div>
                            <Show when=move||ui.status.with(|status|status["workspace"].is_null())>
                                <p role="status">{move||if german(){"Wähle zuerst einen Workspace, um das Transkript zu speichern."}else{"Select a workspace first to save the transcript."}}</p>
                            </Show>
                            {move||{
                                let originals = result.get()["segments"].as_array().into_iter().flatten()
                                    .filter_map(|segment|segment["speaker"].as_str().map(str::to_owned))
                                    .collect::<BTreeSet<_>>();
                                (!originals.is_empty()).then(||view!{
                                    <fieldset class="transcription__speaker-fieldset" disabled=move||ui.busy.get()>
                                        <legend>{move||if german(){"Sprecher umbenennen"}else{"Rename speakers"}}</legend>
                                        <div class="transcription__speakers-edit">
                                            {originals.into_iter().map(|speaker|{
                                                let initial = speaker.clone();
                                                let key = speaker.clone();
                                                view!{
                                                    <input class="transcription__speaker-input" aria-label=speaker.clone()
                                                        placeholder=speaker.clone() maxlength="20"
                                                        prop:value=move||names.with(|map|map.get(&initial).cloned().unwrap_or_else(||initial.clone()))
                                                        on:input=move|event|{
                                                            edits.update(|map| map.entry(selected.get_untracked()).or_default()
                                                                .rename(key.clone(), event_target_value(&event)));
                                                        }/>
                                                }
                                            }).collect_view()}
                                        </div>
                                    </fieldset>
                                })
                            }}
                            <ol class="transcription__segments">
                                {move||collapse_speakers(display()).into_iter().map(|segment|view!{
                                    <li><time>{loklm_ui::workflows::elapsed_label(segment["start"].as_f64().unwrap_or_default(),german())}</time>
                                        <span><strong>{segment["speaker"].as_str().map(|speaker|format!("{speaker}: ")).unwrap_or_default()}</strong>
                                        {segment["text"].as_str().unwrap_or_default().to_owned()}</span></li>
                                }).collect_view()}
                            </ol>
                        </Show>
                    </div>
                </Show>
                <Show when=move||!pending.get()&&(!result.with(Value::is_null)||!error.get().is_empty()||ui.speech_cancelled.get())>
                    <div class="transcription__reset">
                        <Show when=move||unsaved.get()>
                            <p role="status">{move||match (german(),queue.with(Vec::is_empty)){
                                (true,true)=>"„Neue Transkription“ verwirft das ungespeicherte Ergebnis.",
                                (false,true)=>"New transcription discards the unsaved result.",
                                (true,false)=>"„Leeren“ verwirft alle ungespeicherten Ergebnisse der Warteschlange.",
                                (false,false)=>"Clear discards all unsaved results in the queue.",
                            }}</p>
                        </Show>
                        <button class="transcription__btn" disabled=move||ui.busy.get()
                            on:click=move|_|{if !ui.busy.get_untracked(){reset();}}>
                            {move||match (german(),queue.with(Vec::is_empty)){
                                (true,true)=>"Neue Transkription",(false,true)=>"New transcription",
                                (true,false)=>"Leeren",(false,false)=>"Clear",
                            }}
                        </button>
                    </div>
                </Show>
            </div>
        </section>
    }
}
