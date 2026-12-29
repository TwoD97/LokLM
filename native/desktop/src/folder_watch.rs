use std::time::{Duration, Instant};

// Windows directory notifications are hints only. A periodic full fingerprint
// covers unsupported filesystems, removed roots and lost events.
#[derive(Default)]
pub struct FolderWatch {
    last_scan: Option<Instant>,
    #[cfg(windows)]
    handles: Vec<win::Change>,
    #[cfg(windows)]
    pending: bool,
}

impl FolderWatch {
    pub fn due(&mut self) -> bool {
        #[cfg(windows)]
        {
            // Rearm every signalled handle. Coalesce bursts for one UI tick,
            // so that writers can finish before the indexer opens their files.
            let mut changed = false;
            self.handles.retain(|handle| match handle.changed() {
                Some(event) => {
                    changed |= event;
                    true
                }
                None => {
                    changed = true;
                    false
                }
            });
            let ready = self.pending && !changed;
            self.pending = changed;
            if ready {
                return true;
            }
        }
        self.last_scan
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(10))
    }

    pub fn arm(&mut self, roots: &[String]) {
        self.last_scan = Some(Instant::now());
        #[cfg(windows)]
        if self.handles.len() != roots.len() {
            self.handles = roots
                .iter()
                .take(64)
                .filter_map(|root| win::Change::new(root))
                .collect();
        }
        #[cfg(not(windows))]
        let _ = roots;
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::{
        Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Storage::FileSystem::{
            FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
            FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification,
            FindFirstChangeNotificationW, FindNextChangeNotification,
        },
        System::Threading::WaitForSingleObject,
    };

    // Owned, non-inheritable kernel handle with a notification-specific close.
    pub(super) struct Change(usize);

    impl Change {
        pub(super) fn new(root: &str) -> Option<Self> {
            let path: Vec<u16> = root.encode_utf16().chain([0]).collect();
            let filter = FILE_NOTIFY_CHANGE_FILE_NAME
                | FILE_NOTIFY_CHANGE_DIR_NAME
                | FILE_NOTIFY_CHANGE_SIZE
                | FILE_NOTIFY_CHANGE_LAST_WRITE;
            let handle = unsafe { FindFirstChangeNotificationW(path.as_ptr(), 1, filter) };
            if handle == INVALID_HANDLE_VALUE {
                None
            } else {
                Some(Self(handle as usize))
            }
        }

        pub(super) fn changed(&self) -> Option<bool> {
            unsafe {
                match WaitForSingleObject(self.0 as _, 0) {
                    WAIT_TIMEOUT => Some(false),
                    WAIT_OBJECT_0 if FindNextChangeNotification(self.0 as _) != 0 => Some(true),
                    _ => None,
                }
            }
        }
    }

    impl Drop for Change {
        fn drop(&mut self) {
            unsafe {
                FindCloseChangeNotification(self.0 as _);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn folder_watch_detects_nested_edits_and_skips_idle_scans() {
        let root = tempfile::tempdir().unwrap();
        let nested = root.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        let file = nested.join("note.md");
        std::fs::write(&file, "initial").unwrap();
        let mut watch = FolderWatch::default();
        assert!(watch.due());
        watch.arm(&[root.path().to_str().unwrap().to_owned()]);
        assert!(!watch.due());
        std::fs::write(file, "changed contents").unwrap();
        let start = Instant::now();
        while !watch.due() {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!watch.due());
        watch.last_scan = Some(Instant::now() - Duration::from_secs(11));
        assert!(watch.due());
    }
}
