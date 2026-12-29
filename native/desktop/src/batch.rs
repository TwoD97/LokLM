use loklm_core::Result;
use serde_json::{Value, json};
use std::path::PathBuf;

pub const QUEUE_LIMIT: usize = 8 * 1024 * 1024;

// A partial replaces its own final row, so count only earlier rows against it.
pub fn bounded_partial(partial: Option<Value>, multiple: bool, used: usize) -> Result<Option<Value>> {
    if multiple && let Some(value) = &partial
        && used.saturating_add(serde_json::to_vec(value)?.len()) > QUEUE_LIMIT
    {
        return Ok(None);
    }
    Ok(partial)
}

pub fn documents(
    paths: Vec<PathBuf>,
    check: impl Fn() -> Result<()>,
    mut notify: impl FnMut(Value) -> Result<()>,
    mut process: impl FnMut(PathBuf) -> Result<()>,
) -> Result<()> {
    let total = paths.len();
    for (index, path) in paths.into_iter().enumerate() {
        check()?;
        notify(json!({
            "index": index + 1, "total": total,
            "name": path.file_name().unwrap_or_default().to_string_lossy(),
        }))?;
        check()?;
        process(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::Error;
    use std::cell::Cell;

    #[test]
    fn batch_stop_keeps_commits_and_retry_processes_only_remaining_paths() {
        let stopped = Cell::new(false);
        let mut committed = Vec::new();
        let mut events = Vec::new();
        let paths = vec![PathBuf::from("a.md"), PathBuf::from("private/b.pdf"), PathBuf::from("c.md")];
        let result = documents(
            paths.clone(),
            || if stopped.get() { Err(Error::Revoked) } else { Ok(()) },
            |event| {
                stopped.set(event["index"] == 2);
                events.push(event);
                Ok(())
            },
            |path| { committed.push(path); Ok(()) },
        );
        assert!(result.is_err());
        assert_eq!(committed, paths[..1]);
        assert_eq!(events, vec![
            json!({"index":1,"total":3,"name":"a.md"}),
            json!({"index":2,"total":3,"name":"b.pdf"}),
        ]);
        documents(paths[1..].to_vec(), || Ok(()), |_| Ok(()), |path| {
            committed.push(path);
            Ok(())
        }).unwrap();
        assert_eq!(committed, paths);
    }

    #[test]
    fn batch_partial_respects_remaining_queue_budget() {
        let value = Some(json!({"text":"recognized"}));
        let used = QUEUE_LIMIT - serde_json::to_vec(&value).unwrap().len();
        assert_eq!(bounded_partial(value.clone(), true, used).unwrap(), value);
        assert!(bounded_partial(value.clone(), true, used + 1).unwrap().is_none());
        assert_eq!(bounded_partial(value.clone(), false, QUEUE_LIMIT).unwrap(), value);
    }
}
