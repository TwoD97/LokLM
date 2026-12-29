use serde_json::Value;

#[derive(Default)]
pub struct Startup {
    latest: u64,
    pending: bool,
    error: Option<String>,
}

impl Startup {
    // Every activation while the error is visible starts a new status read.
    // Keep the old message visible until the newest attempt settles.
    pub fn begin(&mut self) -> Option<u64> {
        if self.latest != 0 && self.error.is_none() {
            return None;
        }
        self.latest += 1;
        self.pending = true;
        Some(self.latest)
    }

    pub fn ready(&self) -> bool {
        self.latest != 0 && !self.pending && self.error.is_none()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// None means ignore the entire reply, including any busy-state change.
    pub fn complete(&mut self, attempt: u64, result: &Result<Value, String>) -> Option<bool> {
        if !self.pending || attempt != self.latest {
            return None;
        }
        self.pending = false;
        self.error = match result {
            Err(message) => Some(message.clone()),
            Ok(value) => {
                let status = value.get("status").unwrap_or(value);
                if status["registered"].is_boolean() && status["unlocked"].is_boolean() {
                    None
                } else {
                    Some("Invalid bootstrap response".into())
                }
            }
        };
        Some(self.ready())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_latest_retry_can_route_or_release_busy() {
        for status in [
            json!({"registered":false,"unlocked":false}),
            json!({"registered":true,"unlocked":false}),
            json!({"status":{"registered":true,"unlocked":true},"documents":[{"id":42}]}),
        ] {
            let mut phase = Startup::default();
            let first = phase.begin().unwrap();
            assert!(!phase.ready());
            assert_eq!(phase.begin(), None);
            assert_eq!(phase.complete(first, &Err("offline".into())), Some(false));
            let stale = phase.begin().unwrap();
            let late = phase.begin().unwrap();
            let newest = phase.begin().unwrap();
            assert_eq!(phase.complete(stale, &Ok(status.clone())), None);
            assert_eq!(phase.error(), Some("offline"));
            assert_eq!(phase.complete(newest, &Err("busy".into())), Some(false));
            assert_eq!(phase.error(), Some("busy"));
            let final_read = phase.begin().unwrap();
            assert_eq!(phase.complete(final_read, &Ok(status)), Some(true));
            assert_eq!(phase.complete(late, &Err("late".into())), None);
            assert!(phase.ready());
            assert_eq!(phase.begin(), None);
        }
    }

    #[test]
    fn incomplete_status_never_exposes_the_default_login() {
        for value in [
            Value::Null,
            json!({"registered":true}),
            json!({"status":{"unlocked":false}}),
        ] {
            let mut phase = Startup::default();
            let attempt = phase.begin().unwrap();
            assert_eq!(phase.complete(attempt, &Ok(value)), Some(false));
            assert!(phase.begin().is_some());
        }
    }
}
