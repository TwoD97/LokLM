//! Only the native window supplies paths. The renderer gets a short-lived receipt.
use super::{Error, PathBuf, Result, document_revisions};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const MEDIA: &[&str] = &[
    "wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "webm", "mp4", "mkv", "aiff",
    "wma", "aif", "oga", "m4b", "caf", "amr", "weba", "mov", "m4v", "avi",
];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Target {
    Library,
    Speech,
}

fn classify(paths: &[PathBuf]) -> std::result::Result<Target, &'static str> {
    if paths.is_empty() || paths.len() > 128 {
        return Err("count");
    }
    let mut target = None;
    for path in paths {
        let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
        let kind = if MEDIA.iter().any(|ext| extension.eq_ignore_ascii_case(ext)) {
            Target::Speech
        } else if document_revisions::source_mime(path).is_ok() {
            Target::Library
        } else {
            return Err("unsupported");
        };
        if target.replace(kind).is_some_and(|previous| previous != kind) {
            return Err("mixed");
        }
    }
    match target {
        Some(Target::Speech) if paths.len() > 8 => Err("media_count"),
        Some(kind) => Ok(kind),
        None => Err("count"),
    }
}

struct Pending {
    target: Target,
    epoch: u64,
    workspace: Option<u64>,
    created: Instant,
    paths: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Slot {
    serial: u32,
    pending: Option<Pending>,
}

impl Slot {
    pub fn stage(&mut self, paths: &[PathBuf], epoch: u64, workspace: Option<u64>) -> Value {
        self.pending = None;
        let target = match classify(paths) {
            Ok(kind) => kind,
            Err(reason) => return json!({"error":reason}),
        };
        self.serial = self.serial.wrapping_add(1);
        self.pending = Some(Pending {
            target, epoch, workspace, created: Instant::now(), paths: paths.to_vec(),
        });
        json!({"id":self.serial,"media":target == Target::Speech,"count":paths.len()})
    }

    pub fn take(&mut self, id: u32, target: Target, epoch: u64, workspace: Option<u64>) -> Result<Vec<PathBuf>> {
        // A delayed request must never consume the next drop.
        if self.serial != id {
            return Err(Error::Revoked);
        }
        let batch = self.pending.take().ok_or(Error::Revoked)?;
        if batch.target != target || batch.epoch != epoch || batch.workspace != workspace
            || batch.created.elapsed() > Duration::from_secs(30)
        {
            return Err(Error::Revoked);
        }
        Ok(batch.paths)
    }
}

// Filesystem work belongs on the request worker, never in the window callback.
pub fn validate_files(paths: &[PathBuf]) -> Result<()> {
    for path in paths {
        if !path.is_absolute() || !std::fs::symlink_metadata(path)?.is_file() {
            return Err(Error::Invalid("Drop regular files only".into()));
        }
    }
    Ok(())
}

// A dialog filter is only a hint. Check the entire selection before starting
// the queue, just as we do for native drops. An empty selection means Cancel.
pub fn validate_media_pick(paths: &[PathBuf]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    if paths.len() > 8 {
        return Err(Error::Invalid("Select up to eight audio files".into()));
    }
    if classify(paths) != Ok(Target::Speech) {
        return Err(Error::Invalid("Select supported audio or video files only".into()));
    }
    validate_files(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Target::*;

    #[test]
    fn media_picker_and_drop_accept_the_same_ordered_files_without_a_workspace() {
        let root = tempfile::tempdir().unwrap();
        let paths = [root.path().join("Über uns.WAV"), root.path().join("zweite Datei.webm")];
        for path in &paths {
            std::fs::write(path, b"synthetic fixture").unwrap();
        }
        validate_media_pick(&[]).unwrap();
        validate_media_pick(&paths).unwrap();
        validate_media_pick(&vec![paths[0].clone(); 8]).unwrap();
        assert!(validate_media_pick(&vec![paths[0].clone(); 9]).is_err());
        let mut slot = Slot::default();
        assert_eq!(slot.stage(&paths, 3, None), json!({"id":1,"media":true,"count":2}));
        let files = slot.take(1, Speech, 3, None).unwrap();
        validate_files(&files).unwrap();
        assert_eq!(files, paths);
        assert!(slot.take(1, Speech, 3, None).is_err());
    }

    #[test]
    fn media_picker_and_drop_reject_invalid_batches_before_processing() {
        let root = tempfile::tempdir().unwrap();
        let audio = root.path().join("clip.wav");
        std::fs::write(&audio, b"fixture").unwrap();
        for name in ["notes.md", "clip.wav.exe"] {
            let other = root.path().join(name);
            std::fs::write(&other, b"fixture").unwrap();
            let paths = [audio.clone(), other];
            assert!(validate_media_pick(&paths).is_err());
            assert!(classify(&paths).is_err());
        }
        let folder = root.path().join("folder.mp3");
        std::fs::create_dir(&folder).unwrap();
        for invalid in [folder, root.path().join("missing.wav"), "relative.wav".into()] {
            let paths = [audio.clone(), invalid];
            assert!(validate_media_pick(&paths).is_err());
            assert!(validate_files(&paths).is_err());
        }
    }

    #[test]
    fn drop_types_and_limits_are_checked_before_staging() {
        assert_eq!(classify(&["a.Mp3".into()]), Ok(Speech));
        assert_eq!(classify(&vec!["clip.MOV".into(); 8]), Ok(Speech));
        assert_eq!(classify(&vec!["clip.wav".into(); 9]), Err("media_count"));
        assert_eq!(classify(&vec!["doc.PDF".into(); 128]), Ok(Library));
        assert_eq!(classify(&vec!["doc.pdf".into(); 129]), Err("count"));
        assert_eq!(classify(&[]), Err("count"));
        assert_eq!(classify(&["a.md".into(), "b.wav".into()]), Err("mixed"));
        assert_eq!(classify(&["a.wav.exe".into()]), Err("unsupported"));
    }

    #[test]
    fn document_drop_preserves_order_and_invalid_replacement_retires_receipt() {
        let mut slot = Slot::default();
        let docs = [PathBuf::from("first.md"), PathBuf::from("other.PDF")];
        let receipt = slot.stage(&docs, 4, Some(2));
        assert_eq!(receipt, json!({"id":1,"media":false,"count":2}));
        assert_eq!(slot.take(1, Library, 4, Some(2)).unwrap(), docs);
        slot.stage(&docs, 4, Some(2));
        assert_eq!(slot.stage(&[], 4, Some(2)), json!({"error":"count"}));
        assert!(slot.take(2, Library, 4, Some(2)).is_err());
    }

    #[test]
    fn drop_receipts_are_scoped_single_use_and_never_expose_paths() {
        let mut slot = Slot::default();
        let paths = [PathBuf::from("private.wav")];
        let receipt = slot.stage(&paths, 1, None);
        assert_eq!(receipt, json!({"id":1,"media":true,"count":1}));
        slot.stage(&paths, 1, None);
        assert!(slot.take(1, Speech, 1, None).is_err());
        assert_eq!(slot.take(2, Speech, 1, None).unwrap(), paths);
        assert!(slot.take(2, Speech, 1, None).is_err());
        for (target, epoch, workspace) in [(Library, 1, None), (Speech, 2, None), (Speech, 1, Some(1))] {
            slot.stage(&paths, 1, None);
            assert!(slot.take(slot.serial, target, epoch, workspace).is_err());
        }
        slot.stage(&paths, 1, None);
        slot.pending.as_mut().unwrap().created -= Duration::from_secs(31);
        assert!(slot.take(slot.serial, Speech, 1, None).is_err());
    }
}
