use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BTreeMap};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub workspace: u64,
    pub id: i64,
    pub title: String,
    pub path: String,
    since: i64,
    hash: Option<String>,
}

impl Missing {
    /// A background sync may have replaced or restored a checked document
    /// before the per-item revision was requested.
    pub fn revision<'a>(&self, response: &'a Value) -> Option<&'a str> {
        let revision = &response["document_revision"];
        if revision["document_id"] != self.id
            || revision["missing_at"] != self.since
            || revision["generated"] != false
            || response["source_path"] != self.path
            || response["title"] != self.title
            || response["content_hash"].as_str() != self.hash.as_deref()
        {
            return None;
        }
        revision["digest"].as_str()
    }
}

pub fn candidates(workspace: Option<u64>, docs: &[Value]) -> Vec<Missing> {
    let Some(workspace) = workspace else {
        return vec![];
    };
    let mut rows = docs
        .iter()
        .filter_map(|doc| {
            let since = doc["missing_at"].as_i64()?;
            let path = doc["source_path"].as_str()?;
            if path.starts_with("loklm-generated:")
                || doc["missing_dismissed_at"]
                    .as_i64()
                    .is_some_and(|at| at >= since)
            {
                return None;
            }
            Some(Missing {
                workspace,
                id: doc["id"].as_i64()?,
                title: doc["title"].as_str()?.into(),
                path: path.into(),
                since,
                hash: doc["content_hash"].as_str().map(str::to_owned),
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|row| Reverse((row.since, row.id)));
    rows
}

#[derive(Clone, Copy)]
pub enum Action {
    Keep,
    Remove,
    Reload,
}

/// One read followed by one guarded write at a time. The caller reloads once
/// after success or failure, provided the same workspace is still active.
pub async fn apply_sequentially<F: Future<Output = Result<Value, String>>>(
    action: Action,
    targets: Vec<Missing>,
    current: impl Fn() -> bool,
    mut send: impl FnMut(Value) -> F,
    changed: &str,
) -> Result<(), String> {
    let command = match action {
        Action::Keep => "keep_missing_document",
        Action::Remove => "remove_missing_document",
        Action::Reload => return Ok(()),
    };
    for row in targets {
        if !current() {
            break;
        }
        let info = send(
            json!({"action":"document_revision","workspace":row.workspace,
            "document_id":row.id}),
        )
        .await?;
        if !current() {
            break;
        }
        let digest = row.revision(&info).ok_or(changed)?;
        send(json!({"action":command,"workspace":row.workspace,
            "document_id":row.id,"revision":digest}))
        .await?;
    }
    Ok(())
}

#[derive(Default)]
pub struct Selection {
    // Electron's Set preserves checkbox insertion order for partial batches.
    pub checked: Vec<Missing>,
    pub confirming: Vec<Missing>,
}

impl Selection {
    pub fn toggle(&mut self, row: &Missing) {
        if let Some(index) = self.checked.iter().position(|item| item == row) {
            self.checked.remove(index);
        } else {
            self.checked.push(row.clone());
        }
    }

    pub fn toggle_all(&mut self, rows: &[Missing]) {
        self.reconcile(rows);
        if self.checked.len() == rows.len() {
            self.checked.clear();
        } else {
            self.checked = rows.to_vec();
        }
    }

    pub fn reconcile(&mut self, rows: &[Missing]) {
        let live: BTreeMap<_, _> = rows.iter().map(|row| (row.id, row)).collect();
        let current = |row: &Missing| live.get(&row.id).copied() == Some(row);
        self.checked.retain(current);
        // Never silently change what an already-open confirmation approves.
        if !self.confirming.iter().all(current) {
            self.confirming.clear();
        }
    }

    pub fn confirm(&mut self, rows: &[Missing]) -> Vec<Missing> {
        self.reconcile(rows);
        std::mem::take(&mut self.confirming)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        future::ready,
        pin::pin,
        task::{Context, Poll, Waker},
    };

    fn docs() -> Vec<Value> {
        vec![
            json!({"id":1,"title":"A","source_path":"a.md","missing_at":7}),
            json!({"id":2,"title":"B","source_path":"b.md","missing_at":7,"missing_dismissed_at":6}),
            json!({"id":3,"title":"C","source_path":"c.md","missing_at":8}),
            json!({"id":4,"title":"D","source_path":"d.md","missing_at":9,"missing_dismissed_at":9}),
            json!({"id":5,"title":"E","source_path":"loklm-generated:5.md","missing_at":10}),
            json!({"id":6,"title":"F","source_path":"f.md"}),
        ]
    }

    #[test]
    fn failure_or_navigation_stops_before_the_next_write() {
        for action in [Action::Keep, Action::Remove] {
            for stop in ["read", "write", "failure"] {
                let active = Cell::new(true);
                let rows = candidates(Some(1), &docs());
                let mut writes = vec![];
                let result = {
                    let mut batch = pin!(apply_sequentially(
                        action,
                        rows.clone(),
                        || active.get(),
                        |request| {
                            assert_eq!(request["workspace"], 1);
                            let row = rows
                                .iter()
                                .find(|r| r.id == request["document_id"])
                                .unwrap();
                            if request["action"] == "document_revision" {
                                if stop == "read" {
                                    active.set(false);
                                }
                                return ready(Ok(
                                    json!({"document_revision":{"document_id":row.id,
                                "missing_at":row.since,"generated":false,"digest":"token"},
                                "source_path":row.path,"title":row.title}),
                                ));
                            }
                            assert_eq!(request["revision"], "token");
                            assert_eq!(
                                request["action"],
                                if matches!(action, Action::Keep) {
                                    "keep_missing_document"
                                } else {
                                    "remove_missing_document"
                                }
                            );
                            writes.push(row.id);
                            if stop == "write" {
                                active.set(false);
                            }
                            if stop == "failure" && writes.len() == 2 {
                                return ready(Err("write failed".into()));
                            }
                            ready(Ok(Value::Null))
                        },
                        "changed"
                    ));
                    batch.as_mut().poll(&mut Context::from_waker(Waker::noop()))
                };
                assert_eq!(
                    writes,
                    match stop {
                        "read" => vec![],
                        "write" => vec![3],
                        _ => vec![3, 2],
                    }
                );
                assert_eq!(
                    result,
                    Poll::Ready(if stop == "failure" {
                        Err("write failed".to_owned())
                    } else {
                        Ok(())
                    })
                );
            }
        }
    }

    #[test]
    fn select_all_is_explicit_and_partial_failure_retains_the_unresolved_subset() {
        let rows = candidates(Some(1), &docs());
        assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), [3, 2, 1]);
        let mut state = Selection::default();
        assert!(state.checked.is_empty());
        state.toggle_all(&rows);
        assert_eq!(state.checked, rows);
        state.toggle_all(&rows);
        state.toggle(&rows[2]);
        state.toggle(&rows[0]);
        assert_eq!(state.checked, [rows[2].clone(), rows[0].clone()]);
        // The first Keep committed, then the second failed.
        state.reconcile(&rows[..2]);
        assert_eq!(state.checked, rows[..1]);
        state.toggle(&rows[0]);
        assert!(state.checked.is_empty());
    }

    #[test]
    fn confirmation_is_frozen_cancelable_and_invalidated_on_restore_or_workspace_switch() {
        let rows = candidates(Some(1), &docs());
        let mut state = Selection::default();
        state.toggle_all(&rows);
        state.confirming = vec![rows[1].clone()];
        state.confirming.clear();
        assert!(state.confirm(&rows).is_empty());
        assert_eq!(state.checked, rows);
        state.confirming = vec![rows[1].clone()];
        assert_eq!(state.confirm(&rows), rows[1..2]);
        assert!(state.confirm(&rows).is_empty());
        state.confirming = state.checked.clone();
        assert!(state.confirm(&rows[1..]).is_empty());
        state.confirming = state.checked.clone();
        assert!(state.confirm(&candidates(Some(2), &docs())).is_empty());
        assert!(state.checked.is_empty());
    }

    #[test]
    fn preflight_rejects_restored_or_replaced_content_before_a_write() {
        let row = &candidates(Some(1), &docs())[0];
        let mut response = json!({"document_revision":{"document_id":3,"missing_at":8,
            "generated":false,"digest":"token"},"source_path":"c.md","title":"C"});
        assert_eq!(row.revision(&response), Some("token"));
        response["content_hash"] = json!("replacement");
        assert_eq!(row.revision(&response), None);
        response["content_hash"] = Value::Null;
        response["document_revision"]["missing_at"] = Value::Null;
        assert_eq!(row.revision(&response), None);
    }
}
