//! Stop applies only to the displayed indexing operation. The workspace mutex
//! remains with the indexer, so Stop must never need that mutex.
use super::*;
use std::sync::atomic::AtomicBool;

#[derive(Default)]
pub(super) struct Slot {
    serial: u64,
    stops: std::collections::BTreeMap<u64, Arc<AtomicBool>>,
    // The automatic consumer has its own ticket. Its Stop must never cancel
    // a simultaneous foreground request (or wait for a provider timeout).
    background: Option<(u64, Ticket)>,
}

pub(super) struct Job<'a> {
    slot: &'a Mutex<Slot>,
    operation: u64,
    stop: Arc<AtomicBool>,
    channel: Option<tauri::ipc::Channel<Value>>,
    parent: Option<(u64, Arc<AtomicBool>)>,
}

impl<'a> Job<'a> {
    pub fn start(
        slot: &'a Mutex<Slot>,
        stream: Option<tauri::ipc::JavaScriptChannelId>,
        app: &tauri::AppHandle,
    ) -> Result<Self> {
        let channel = stream.and_then(|stream| {
            let window = app.get_webview_window("main")?;
            Some(stream.channel_on::<_, Value>(window.as_ref().clone()))
        });
        Self::register(slot, channel)
    }

    pub fn register(
        slot: &'a Mutex<Slot>,
        channel: Option<tauri::ipc::Channel<Value>>,
    ) -> Result<Self> {
        let mut state = slot.lock().map_err(|_| Error::Revoked)?;
        let stop = Arc::new(AtomicBool::new(false));
        state.serial += 1;
        // A caller without a channel cannot own an interactive Stop action.
        if channel.is_some() {
            let serial = state.serial;
            state.stops.insert(serial, stop.clone());
        }
        Ok(Self {
            slot,
            operation: state.serial,
            stop,
            channel,
            parent: None,
        })
    }

    pub fn for_workspace(&self) -> Result<Self> {
        let mut job = Self::register(self.slot, self.channel.clone())?;
        job.parent = Some((self.operation, self.stop.clone()));
        Ok(job)
    }

    pub fn bind_background(&self, ticket: &Ticket) -> Result<()> {
        let mut slot = self.slot.lock().map_err(|_| Error::Revoked)?;
        slot.background = Some((self.operation, ticket.clone()));
        Ok(())
    }

    pub fn is_child(&self) -> bool {
        self.parent.is_some()
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
            || self
                .parent
                .as_ref()
                .is_some_and(|(_, stop)| stop.load(Ordering::SeqCst))
    }

    pub fn importing(&self, workspace: u64, title: &str, done: usize, total: Option<usize>) {
        if let Some(channel) = &self.channel {
            let _ = channel.send(json!({"operation":self.operation, "workspace":workspace,
                "title":title,"done":done,"total":total,"background":true}));
        }
    }

    pub fn failure(&self, workspace: u64, done: usize, error: &Error) {
        if let Some(channel) = &self.channel {
            let _ = channel.send(json!({
                "operation":self.parent.as_ref().map_or(self.operation, |p| p.0),
                "job":self.operation,"workspace":workspace,"done":done,
                "workspace_only":self.parent.is_some(), "error":error.to_string()
            }));
        }
    }

    pub fn report(&self, workspace: u64, done: usize, total: Option<usize>) {
        if let Some(channel) = &self.channel {
            let _ = channel.send(json!({
                "operation":self.parent.as_ref().map_or(self.operation, |p| p.0),
                "job":self.operation,"workspace":workspace,"done":done,"total":total,
                "workspace_only":self.parent.is_some()
            }));
        }
    }
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.slot.lock() {
            state.stops.remove(&self.operation);
            if state
                .background
                .as_ref()
                .is_some_and(|(id, _)| *id == self.operation)
            {
                state.background = None;
            }
        }
    }
}

impl Slot {
    pub fn retire_background(&self) {
        if let Some((_, ticket)) = &self.background {
            ticket.cancel();
        }
    }

    pub fn stop(&self, operation: u64) -> Result<Value> {
        let stop = self.stops.get(&operation).ok_or(Error::Revoked)?;
        stop.store(true, Ordering::SeqCst);
        if let Some((id, ticket)) = &self.background
            && *id == operation
        {
            ticket.cancel();
        }
        Ok(json!({"stopping":true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopping_background_work_never_cancels_foreground_or_future_tickets() {
        let sessions = Sessions::default();
        sessions.publish(0).unwrap();
        let foreground = sessions.ticket().unwrap();
        let background = sessions.ticket().unwrap();
        let slot = Mutex::new(Slot::default());
        let job = Job::register(&slot, Some(tauri::ipc::Channel::new(|_| Ok(())))).unwrap();
        job.bind_background(&background).unwrap();
        slot.lock().unwrap().stop(job.operation).unwrap();
        assert!(background.check().is_err());
        foreground.check().unwrap();
        drop(job);
        let next = sessions.ticket().unwrap();
        let job = Job::register(&slot, Some(tauri::ipc::Channel::new(|_| Ok(())))).unwrap();
        job.bind_background(&next).unwrap();
        next.check().unwrap();
        slot.lock().unwrap().retire_background();
        assert!(next.check().is_err());
        foreground.check().unwrap();
    }

    #[test]
    fn workspace_stop_is_consumed_before_the_next_dispatch() {
        let slot = Mutex::new(Slot::default());
        let channel = tauri::ipc::Channel::new(|_| Ok(()));
        let parent = Job::register(&slot, Some(channel)).unwrap();
        let first = parent.for_workspace().unwrap();
        let operation = first.operation;
        slot.lock().unwrap().stop(operation).unwrap();
        assert!(first.stopped());
        drop(first);
        let next = parent.for_workspace().unwrap();
        assert!(slot.lock().unwrap().stop(operation).is_err());
        assert!(!next.stopped());
        slot.lock().unwrap().stop(next.operation).unwrap();
        assert!(next.stopped());
    }

    #[test]
    fn queued_jobs_have_distinct_stops_and_share_the_global_stop() {
        let slot = Mutex::new(Slot::default());
        let parent = Job::register(&slot, Some(tauri::ipc::Channel::new(|_| Ok(())))).unwrap();
        let first = parent.for_workspace().unwrap();
        let queued = parent.for_workspace().unwrap();
        slot.lock().unwrap().stop(queued.operation).unwrap();
        assert!(!first.stopped());
        assert!(queued.stopped());
        slot.lock().unwrap().stop(parent.operation).unwrap();
        assert!(first.stopped());
        assert!(parent.for_workspace().unwrap().stopped());
        drop(queued);
        drop(first);
        drop(parent);
        assert!(slot.lock().unwrap().stops.is_empty());
    }
}
