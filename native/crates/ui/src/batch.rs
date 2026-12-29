use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone)]
pub struct RowEdits {
    pub names: BTreeMap<String, String>,
    pub saved_in: BTreeSet<u64>,
    pub failures: BTreeMap<u64, String>,
}

impl RowEdits {
    pub fn rename(&mut self, speaker: String, name: String) {
        self.names.insert(speaker, name);
        self.saved_in.clear();
        self.failures.clear();
    }
}

pub type Edits = BTreeMap<usize, RowEdits>;

fn has_speech(data: &Value) -> bool {
    data["segments"].as_array().is_some_and(|segments| !segments.is_empty())
}

// A new selection replaces the whole job. Check every row, even when the
// selected file failed or another row has already been saved.
pub fn unsaved(rows: &[Value], single: &Value, edits: &Edits) -> bool {
    let needs_save = |index: usize, data: &Value| {
        has_speech(data) && edits.get(&index).is_none_or(|row| row.saved_in.is_empty())
    };
    if rows.is_empty() {
        needs_save(0, single)
    } else {
        rows.iter().enumerate().any(|(i, row)| needs_save(i, &row["transcript"]))
    }
}

// Recovered speech remains available for explicit export or individual save.
// Only completed recordings belong in the original Save all operation.
pub fn save_targets(rows: &[Value], edits: &Edits, workspace: u64) -> Vec<usize> {
    rows.iter().enumerate().filter_map(|(i, row)| {
        (row["partial"] != true && !row["error"].is_string()
            && has_speech(&row["transcript"])
            && edits.get(&i).is_none_or(|row| !row.saved_in.contains(&workspace)))
            .then_some(i)
    }).collect()
}

pub fn named_segments(data: &Value, names: &BTreeMap<String, String>) -> Vec<Value> {
    let mut previous = None::<String>;
    data["segments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|original| {
            let mut segment = original.clone();
            let original_speaker = original["speaker"].as_str();
            let label = original_speaker.map(|speaker| {
                names
                    .get(speaker)
                    .map(String::as_str)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(speaker)
            });
            if label == previous.as_deref() {
                segment["speaker"] = Value::Null;
            } else {
                segment["speaker"] = json!(label);
            }
            previous = label.map(str::to_owned);
            segment
        })
        .collect()
}

pub fn transcript_text(segments: &[Value]) -> String {
    segments
        .iter()
        .filter_map(|segment| {
            let text = segment["text"].as_str()?;
            Some(match segment["speaker"].as_str() {
                Some(speaker) => format!("{speaker}: {text}"),
                None => text.to_owned(),
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn file_label(event: &Value, german: bool) -> String {
    let (Some(index), Some(total), Some(name)) = (
        event["index"].as_u64(), event["total"].as_u64(), event["name"].as_str(),
    ) else {
        return String::new();
    };
    if german {
        format!("Datei {index} von {total} · {name}")
    } else {
        format!("File {index} of {total} · {name}")
    }
}

// Channel messages are ordered. A partial and its final result occupy the same
// slot even when different input directories contain identical file names.
pub fn receive(rows: &mut Vec<Value>, event: &Value) {
    let Some(index) = event["index"].as_u64().and_then(|i| i.checked_sub(1)) else {
        return;
    };
    let row = if event["queue_item"].is_object() {
        event["queue_item"].clone()
    } else if event["transcript"].is_object() {
        json!({"name":event["name"], "transcript":event["transcript"], "partial":true})
    } else {
        return;
    };
    if index == rows.len() as u64 {
        rows.push(row);
    } else if let Some(slot) = rows.get_mut(index as usize)
        && slot["partial"] == true
    {
        if row["error"].is_string() && !row["transcript"].is_object() {
            slot["error"] = row["error"].clone();
        } else {
            *slot = row;
        }
    }
    // The desktop counts only successful rows. If later files need the space,
    // release recovered failures first, including when Stop skips the final reply.
    for i in (0..rows.len()).rev() {
        if rows[i]["partial"] == true && rows[i]["error"].is_string() {
            if fits(rows.iter().map(|row| &row["transcript"])) {
                break;
            }
            rows[i]["transcript"] = Value::Null;
            rows[i]["partial"] = Value::Bool(false);
        }
    }
}

pub fn selection(rows: &[Value]) -> usize {
    rows.iter().position(|row| row["partial"] == true)
        .or_else(|| rows.iter().position(|row| row["transcript"]["text"].as_str().is_some_and(|s| !s.is_empty())))
        .unwrap_or_default()
}

// A replacement is picked explicitly. Never infer identity from a basename or
// keep filesystem paths in the renderer. Match the desktop transcript budget.
pub fn replace_failed(rows: &mut [Value], index: usize, replacement: Value) -> bool {
    if !rows.get(index).is_some_and(|row| row["error"].is_string())
        || !replacement["transcript"].is_object()
    {
        return false;
    }
    let transcripts = rows.iter().enumerate().filter(|(i, _)| *i != index)
        .map(|(_, row)| &row["transcript"])
        .chain(std::iter::once(&replacement["transcript"]));
    if !fits(transcripts) {
        return false;
    }
    rows[index] = replacement;
    true
}

fn fits<'a>(transcripts: impl Iterator<Item = &'a Value>) -> bool {
    let mut used = 0usize;
    for transcript in transcripts.filter(|value| value.is_object()) {
        let Ok(bytes) = serde_json::to_vec(transcript) else { return false };
        used = used.saturating_add(bytes.len());
        if used > 8 * 1024 * 1024 {
            return false;
        }
    }
    true
}

// The final reply is authoritative, but a failed row may have already sent
// usable speech before diarization failed. Reserve space for all successes first.
pub fn finish(mut final_rows: Vec<Value>, streamed: Vec<Value>) -> Vec<Value> {
    for (index, mut row) in streamed.into_iter().enumerate() {
        if row["partial"] == true
            && let Some(failed) = final_rows.get(index)
            && failed["error"].is_string()
            && failed["name"] == row["name"]
        {
            row["error"] = failed["error"].clone();
            replace_failed(&mut final_rows, index, row);
        }
    }
    final_rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_ownership_follows_slot_and_workspace_across_failure_and_retry() {
        let done = json!({"name":"same.wav","transcript":{"segments":[{"text":"ok"}]}});
        let rows = vec![
            done.clone(), done.clone(), json!({"error":"bad"}),
            json!({"transcript":{"segments":[]}}),
            json!({"partial":true,"transcript":{"segments":[{"text":"recovered"}]}}),
        ];
        let mut edits = Edits::new();
        assert_eq!(save_targets(&rows, &edits, 1), vec![0, 1]);
        edits.entry(0).or_default().failures.insert(1, "Disk full".into());
        edits.entry(1).or_default().saved_in.insert(1);
        assert_eq!(save_targets(&rows, &edits, 1), vec![0]);
        assert_eq!(save_targets(&rows, &edits, 2), vec![0, 1]);
        edits.entry(0).or_default().saved_in.insert(1);
        assert!(save_targets(&rows, &edits, 1).is_empty());
        // Selecting the failed row must not let a drop displace recovered speech.
        assert!(unsaved(&rows, &Value::Null, &edits));
        edits.entry(4).or_default().saved_in.insert(2);
        assert!(!unsaved(&rows, &Value::Null, &edits));
        edits.entry(0).or_default().rename("Speaker 1".into(), "Eva".into());
        assert!(edits[&0].failures.is_empty());
        assert!(unsaved(&rows, &Value::Null, &edits));
        assert_eq!(save_targets(&rows, &edits, 1), vec![0]);
        assert!(unsaved(&[], &done["transcript"], &Edits::new()));
        assert!(!unsaved(&[], &Value::Null, &Edits::new()));
    }

    #[test]
    fn batch_export_preserves_timing_and_applies_only_the_selected_rows_labels() {
        let data = json!({"segments":[
            {"start":0,"end":1,"speaker":"Speaker 1","text":"eins"},
            {"start":1,"end":2,"speaker":"Speaker 2","text":"zwei"},
            {"start":2,"end":3,"text":"drei"},
            {"start":3,"end":4,"speaker":"Speaker 1","text":"vier"}
        ]});
        let labels = BTreeMap::from([
            ("Speaker 1".into(), "Zoë".into()), ("Speaker 2".into(), "Zoë".into()),
        ]);
        let exported = named_segments(&data, &labels);
        assert_eq!(transcript_text(&exported), "Zoë: eins\nzwei\ndrei\nZoë: vier");
        assert_eq!(exported[1], json!({"start":1,"end":2,"speaker":null,"text":"zwei"}));
        let original = named_segments(&data, &BTreeMap::new());
        assert_eq!(original[1]["speaker"], "Speaker 2");
        assert_eq!(data["segments"][0]["speaker"], "Speaker 1");
    }

    fn completed(index: usize) -> Value {
        json!({"index":index,"queue_item":{"name":"same.wav","transcript":{"text":"done"}}})
    }

    #[test]
    fn batch_retry_replaces_only_failed_slot() {
        let mut rows = vec![completed(1)["queue_item"].clone(), json!({"error":"bad"})];
        let replacement = json!({"name":"fixed.wav","transcript":{"text":"recovered"}});
        assert!(!replace_failed(&mut rows, 0, replacement.clone()));
        assert!(!replace_failed(&mut rows, 1, Value::Null));
        assert!(replace_failed(&mut rows, 1, replacement.clone()));
        assert_eq!(rows[0], completed(1)["queue_item"]);
        assert_eq!(rows[1], replacement);
    }

    #[test]
    fn batch_stop_keeps_finished_and_recognized_speech() {
        let mut rows = vec![];
        receive(&mut rows, &completed(1));
        receive(&mut rows, &json!({"index":2,"name":"same.wav","transcript":{"text":"spoken"}}));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["transcript"]["text"], "done");
        assert_eq!(rows[selection(&rows)]["transcript"]["text"], "spoken");
        receive(&mut rows, &completed(2));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1], completed(2)["queue_item"]);
    }

    #[test]
    fn batch_failure_retains_captured_segments_on_stop_and_final_reply() {
        let mut rows = vec![];
        receive(&mut rows, &completed(1));
        let speech = json!({"segments":[{"start":0,"end":1,"text":"Übung"}],"text":"Übung"});
        receive(&mut rows, &json!({"index":2,"name":"same.wav","transcript":speech}));
        let failed = json!({"name":"same.wav","error":"late failure"});
        receive(&mut rows, &json!({"index":2,"queue_item":failed}));
        assert_eq!(rows[1]["transcript"], speech);
        assert_eq!(rows[1]["error"], "late failure");
        let reply = vec![completed(1)["queue_item"].clone(), failed, completed(3)["queue_item"].clone()];
        let mut settled = finish(reply.clone(), rows);
        assert_eq!(selection(&settled), 1);
        assert_eq!(settled[1]["transcript"], speech);
        assert_eq!(settled[2], reply[2]);
        assert!(replace_failed(&mut settled, 1, completed(2)["queue_item"].clone()));
        assert!(settled[1]["partial"].is_null());
    }

    #[test]
    fn batch_stop_preserves_success_over_partial_when_queue_is_full() {
        let mut rows = vec![json!({
            "name":"same.wav", "partial":true, "error":"late failure",
            "transcript":{"text":"x".repeat(8 * 1024 * 1024 - 20)}
        })];
        receive(&mut rows, &completed(2));
        assert!(rows[0]["transcript"].is_null());
        assert_eq!(rows[0]["error"], "late failure");
        assert_eq!(selection(&rows), 1);
        assert_eq!(rows[1], completed(2)["queue_item"]);
    }

    #[test]
    fn batch_failure_and_empty_progress_do_not_hide_success() {
        let mut rows = vec![];
        receive(&mut rows, &json!({"index":1,"queue_item":{"error":"bad"}}));
        receive(&mut rows, &completed(2));
        receive(&mut rows, &json!({"index":3,"phase":"decoding","transcript":null}));
        assert_eq!(rows.len(), 2);
        assert_eq!(selection(&rows), 1);
        assert_eq!(rows[0]["error"], "bad");
    }

    #[test]
    fn batch_progress_is_localized_and_clears_between_requests() {
        let event = json!({"index":2,"total":3,"name":"a.pdf"});
        assert_eq!(file_label(&event, false), "File 2 of 3 · a.pdf");
        assert_eq!(file_label(&event, true), "Datei 2 von 3 · a.pdf");
        assert_eq!(file_label(&Value::Null, true), "");
    }
}
