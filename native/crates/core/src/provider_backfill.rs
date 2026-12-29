//! Sequential provider backfill after settings have already been committed.
use crate::{Error, Result, session::Ticket};
use serde_json::{Value, json};

pub enum Outcome {
    Complete,
    Stopped,
    Failed(Error),
}

/// Electron opens the document repository inside the service's try block.
/// Missing files and storage failures are local to that workspace. Keep
/// session, key and path validation errors at the admission boundary.
pub fn open_failure(error: Error) -> Result<Outcome> {
    match error {
        Error::Db(_) | Error::Io(_) | Error::Invalid(_) => Ok(Outcome::Failed(error)),
        _ => Err(error),
    }
}

/// Electron awaits each invocation. A failed service status still resolves,
/// whereas a rejected invocation prevents dispatch to later workspaces.
pub fn run(
    ids: impl IntoIterator<Item = u64>,
    ticket: &Ticket,
    mut dispatch: impl FnMut(u64, &mut usize) -> Result<Outcome>,
) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    let mut ids = ids.into_iter();
    ticket.check()?;
    while let Some(id) = ids.next() {
        ticket.check()?;
        let mut done = 0;
        let result = dispatch(id, &mut done);
        ticket.check()?;
        let mut row = json!({"workspace":id,"passages":done});
        row["state"] = match result {
            Ok(Outcome::Complete) => json!("done"),
            Ok(Outcome::Stopped) => json!("stopped"),
            Ok(Outcome::Failed(error)) => {
                row["error"] = json!(error.to_string());
                json!("failed")
            }
            Err(error) => {
                row["state"] = json!("rejected");
                row["error"] = json!(error.to_string());
                row["skipped"] = json!(ids.collect::<Vec<_>>());
                rows.push(row);
                break;
            }
        };
        rows.push(row);
    }
    Ok(rows)
}
