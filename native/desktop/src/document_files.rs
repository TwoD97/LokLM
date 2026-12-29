//! Only the active store resolves document IDs. The renderer cannot supply paths.
use super::{Live, document_revisions};
use loklm_core::{Error, Result, crypto, session::Ticket};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    time::Instant,
};
use tauri_plugin_dialog::DialogExt;
use zeroize::Zeroizing;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Operation {
    Reveal,
    Open,
    Export { password: String },
}

fn authenticate(live: &mut Live, password: &[u8], german: bool) -> Result<()> {
    if super::login_cooldown::retry_after_ms(&mut live.failures, Instant::now()) > 0 {
        return Err(Error::Invalid(
            if german {
                "Bitte fünf Minuten warten."
            } else {
                "Too many attempts. Wait five minutes."
            }
            .into(),
        ));
    }
    let header = &live.vault.as_ref().ok_or(Error::Revoked)?.header;
    let key = crypto::derive(password, &crypto::decode(&header.password_salt)?)?;
    if crypto::unwrap(&key, &header.password_wrapped_dek).is_err() {
        live.failures.push(Instant::now());
        return Err(Error::Invalid(
            if german {
                "Falsches Passwort."
            } else {
                "Incorrect password."
            }
            .into(),
        ));
    }
    Ok(())
}

fn openable(path: &Path) -> bool {
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_none_or(|name| name.contains(':'))
    {
        return false;
    }
    // Several supported code formats have executable shell associations.
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "txt"
            | "md"
            | "markdown"
            | "rst"
            | "pdf"
            | "docx"
            | "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "tif"
            | "tiff"
            | "bmp"
            | "gif"
            | "json"
            | "yaml"
            | "yml"
            | "toml"
    )
}

fn safe_name(title: &str, extension: &str) -> String {
    let stem = Path::new(title)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let clean: String = stem
        .chars()
        .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
        .take(96)
        .collect();
    let clean = clean.trim_matches([' ', '.']);
    format!(
        "{}.{}",
        if clean.is_empty() { "document" } else { clean },
        extension
    )
}

// Match Electron's source import ceiling without changing native ingestion
// or the separate encrypted generated-text snapshot budget.
const MAX_EXPORT_BYTES: u64 = 50 * 1024 * 1024;
const BUFFER_BYTES: usize = 64 * 1024;

// Up to 800 block digests (25 KiB) bind the second pass to the first
// even on platforms without Windows file sharing guards.
enum Pass<'a> {
    Verify(&'a mut Vec<[u8; 32]>),
    Stage(&'a [[u8; 32]], &'a mut dyn Write),
}

fn verified_pass(
    input: &mut impl std::io::Read,
    mut pass: Pass<'_>,
    length: u64,
    expected: Option<&str>,
    check: impl Fn() -> Result<()>,
    german: bool,
) -> Result<()> {
    use sha2::{Digest, Sha256};
    let changed = || {
        Error::Invalid(
            if german {
                "Quelldatei nicht verifiziert. Aktualisiere das Dokument vor dem Export."
            } else {
                "Source could not be verified. Refresh the document before exporting."
            }
            .into(),
        )
    };
    let expected = expected.ok_or_else(changed)?;
    if length > MAX_EXPORT_BYTES {
        return Err(Error::Invalid(
            if german {
                "Die Quelldatei überschreitet das Exportlimit von 50 MiB."
            } else {
                "Source exceeds the 50 MiB export limit."
            }
            .into(),
        ));
    }
    let mut buffer = Zeroizing::new(vec![0u8; BUFFER_BYTES]);
    let mut hash = Sha256::new();
    let mut remaining = length as usize;
    let mut index = 0;
    while remaining > 0 {
        check()?;
        let size = remaining.min(BUFFER_BYTES);
        let block = &mut buffer[..size];
        if let Err(error) = input.read_exact(block) {
            return Err(if error.kind() == std::io::ErrorKind::UnexpectedEof {
                changed()
            } else {
                error.into()
            });
        }
        let digest: [u8; 32] = Sha256::digest(&*block).into();
        match &mut pass {
            Pass::Verify(blocks) => blocks.push(digest),
            Pass::Stage(blocks, destination) => {
                if blocks.get(index) != Some(&digest) {
                    return Err(changed());
                }
                destination.write_all(block)?;
            }
        }
        hash.update(block);
        remaining -= size;
        index += 1;
    }
    check()?;
    if input.read(&mut buffer[..1])? != 0 || hex::encode(hash.finalize()) != expected {
        return Err(changed());
    }
    Ok(())
}

fn open_original(path: &Path) -> Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Hold FILE_SHARE_READ only through publication. Do not follow a
        // replacement reparse point between the metadata check and open.
        options.share_mode(1).custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::Invalid("Select a regular source file".into()));
    }
    Ok(file)
}

pub(super) fn execute(
    app: &tauri::AppHandle,
    live: &mut Live,
    id: i64,
    operation: Operation,
    german: bool,
    ticket: &Ticket,
) -> Result<Value> {
    let mut operation = operation;
    if let Operation::Export { password } = &mut operation {
        let secret = Zeroizing::new(std::mem::take(password));
        authenticate(live, secret.as_bytes(), german)?;
    }
    ticket.check()?;
    let doc = live
        .store
        .as_ref()
        .ok_or(Error::Revoked)?
        .document_revision(id, ticket)?;
    let generated = document_revisions::generated(doc.source_path());
    let path = Path::new(doc.source_path());
    let missing = || {
        Error::Invalid(
            if german {
                "Quelldatei nicht verfügbar."
            } else {
                "Source file unavailable."
            }
            .into(),
        )
    };
    let unsupported = || {
        Error::Invalid(
            if german {
                "Nicht unterstützter Dateityp."
            } else {
                "Unsupported file type."
            }
            .into(),
        )
    };
    if !generated {
        if !path.is_absolute() || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(missing());
        }
        document_revisions::source_mime(path).map_err(|_| unsupported())?;
    }
    match operation {
        Operation::Reveal | Operation::Open => {
            if generated {
                return Err(missing());
            }
            let reveal = matches!(operation, Operation::Reveal);
            if !reveal && (!openable(path) || !openable(&path.canonicalize()?)) {
                return Err(unsupported());
            }
            ticket.check()?;
            show_file(path, reveal)?;
            Ok(json!({"message":""}))
        }
        Operation::Export { .. } => {
            let extension = if generated {
                if doc.mime_type() == Some("text/markdown") {
                    "md"
                } else {
                    "txt"
                }
            } else {
                path.extension()
                    .and_then(|v| v.to_str())
                    .ok_or_else(unsupported)?
            };
            let name = safe_name(
                if generated {
                    doc.title()
                } else {
                    doc.source_path()
                },
                extension,
            );
            let Some(target) = app
                .dialog()
                .file()
                .set_title(if german {
                    "Dokument exportieren"
                } else {
                    "Export document"
                })
                .set_file_name(name)
                .add_filter("Original", &[extension])
                .blocking_save_file()
            else {
                return Ok(json!({"cancelled":true,"message":""}));
            };
            ticket.check()?;
            let target = target.into_path().map_err(|_| unsupported())?;
            if !target
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
            {
                return Err(unsupported());
            }
            let parent = target.parent().ok_or_else(unsupported)?;
            let mut original = if generated {
                None
            } else {
                // A picker can outlive a rename or replacement. Never stage
                // unverified bytes from a changed source in the destination.
                if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                    return Err(missing());
                }
                let mut file = open_original(path)?;
                let before = file.metadata()?;
                let mut blocks = Vec::new();
                verified_pass(
                    &mut file,
                    Pass::Verify(&mut blocks),
                    before.len(),
                    doc.content_hash(),
                    || ticket.check(),
                    german,
                )?;
                std::io::Seek::rewind(&mut file)?;
                Some((file, before, blocks))
            };
            let mut staging = tempfile::NamedTempFile::new_in(parent)?;
            if let Some((file, before, blocks)) = original.as_mut() {
                verified_pass(
                    file,
                    Pass::Stage(blocks, &mut staging),
                    before.len(),
                    doc.content_hash(),
                    || ticket.check(),
                    german,
                )?;
                let after = file.metadata()?;
                if before.len() != after.len() || before.modified()? != after.modified()? {
                    return Err(Error::Invalid(
                        if german {
                            "Die Quelldatei wurde beim Export geändert."
                        } else {
                            "Source changed during export."
                        }
                        .into(),
                    ));
                }
            } else {
                let source = document_revisions::Source::stored(
                    doc.generated_text().ok_or_else(missing)?,
                    None,
                    ticket,
                )?;
                for block in source.bytes.chunks(BUFFER_BYTES) {
                    ticket.check()?;
                    staging.write_all(block)?;
                }
            }
            ticket.check()?;
            staging.as_file().sync_all()?;
            ticket.check()?;
            staging.persist_noclobber(target).map_err(|e| e.error)?;
            Ok(json!({"message":if german {"Dokument exportiert."} else {"Document exported."}}))
        }
    }
}

#[cfg(windows)]
pub(super) fn show_file(path: &Path, reveal: bool) -> Result<()> {
    use std::{
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW},
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // Shell APIs receive one NUL-terminated file path and no command line.
    // Balance successful COM initialization even on an already initialized thread.
    let ok = unsafe {
        let initialized = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let result = if reveal {
            let item = ILCreateFromPathW(wide.as_ptr());
            if item.is_null() {
                false
            } else {
                let shown = SHOpenFolderAndSelectItems(item, 0, null(), 0) >= 0;
                ILFree(item);
                shown
            }
        } else {
            ShellExecuteW(
                null_mut(),
                windows_sys::w!("open"),
                wide.as_ptr(),
                null(),
                null(),
                1,
            ) as isize
                > 32
        };
        if initialized {
            CoUninitialize();
        }
        result
    };
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid("Windows could not show this file".into()))
    }
}

#[cfg(not(windows))]
pub(super) fn show_file(path: &Path, reveal: bool) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(target_os = "macos"))]
    let mut command = std::process::Command::new("xdg-open");
    let target = if reveal {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    if !command.arg(target).status()?.success() {
        return Err(Error::Invalid("Could not show this file".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_export_rejects_missing_hash_and_changed_bytes() {
        use sha2::{Digest, Sha256};
        let hash = hex::encode(Sha256::digest(b"book"));
        for (bytes, length, expected) in [
            ("look", 4, Some(hash.as_str())),
            ("book", 4, None),
            ("book", 5, Some(hash.as_str())),
            ("books", 4, Some(hash.as_str())),
            ("book", MAX_EXPORT_BYTES + 1, Some(hash.as_str())),
        ] {
            assert!(
                verified_pass(
                    &mut bytes.as_bytes(),
                    Pass::Verify(&mut Vec::new()),
                    length,
                    expected,
                    || Ok(()),
                    false
                )
                .is_err()
            );
        }
    }

    #[test]
    fn streamed_export_checks_each_block_and_honors_cancel() {
        use sha2::{Digest, Sha256};
        let bytes = vec![37; BUFFER_BYTES + 1];
        let hash = hex::encode(Sha256::digest(&bytes));
        let mut output = Vec::new();
        let mut blocks = Vec::new();
        verified_pass(
            &mut bytes.as_slice(),
            Pass::Verify(&mut blocks),
            bytes.len() as u64,
            Some(&hash),
            || Ok(()),
            false,
        )
        .unwrap();
        assert_eq!(blocks.len(), 2);
        verified_pass(
            &mut bytes.as_slice(),
            Pass::Stage(&blocks, &mut output),
            bytes.len() as u64,
            Some(&hash),
            || Ok(()),
            false,
        )
        .unwrap();
        assert_eq!(output, bytes);
        output.clear();
        let mut changed = bytes.clone();
        changed[0] = 9;
        assert!(
            verified_pass(
                &mut changed.as_slice(),
                Pass::Stage(&blocks, &mut output),
                bytes.len() as u64,
                Some(&hash),
                || Ok(()),
                false
            )
            .is_err()
        );
        assert!(output.is_empty());
        let calls = std::cell::Cell::new(0);
        let result = verified_pass(
            &mut bytes.as_slice(),
            Pass::Stage(&blocks, &mut output),
            bytes.len() as u64,
            Some(&hash),
            || {
                if calls.replace(1) == 0 {
                    Ok(())
                } else {
                    Err(Error::Revoked)
                }
            },
            false,
        );
        assert!(matches!(result, Err(Error::Revoked)));
        assert_eq!(output.len(), BUFFER_BYTES);
    }

    #[test]
    fn streamed_export_round_trips_the_full_fifty_mib() {
        use sha2::{Digest, Sha256};
        use std::io::{Read, Seek};

        const LIMIT: u64 = 50 * 1024 * 1024;
        let input = || std::io::repeat(0x5a).take(LIMIT);
        let mut reference = Sha256::new();
        assert_eq!(std::io::copy(&mut input(), &mut reference).unwrap(), LIMIT);
        let expected = hex::encode(reference.finalize());
        let mut blocks = Vec::new();
        verified_pass(
            &mut input(),
            Pass::Verify(&mut blocks),
            LIMIT,
            Some(&expected),
            || Ok(()),
            false,
        )
        .unwrap();
        assert_eq!(blocks.len(), (LIMIT as usize).div_ceil(BUFFER_BYTES));
        let mut output = tempfile::tempfile().unwrap();
        verified_pass(
            &mut input(),
            Pass::Stage(&blocks, &mut output),
            LIMIT,
            Some(&expected),
            || Ok(()),
            false,
        )
        .unwrap();
        assert_eq!(output.stream_position().unwrap(), LIMIT);
        output.rewind().unwrap();
        let mut digest = Sha256::new();
        assert_eq!(std::io::copy(&mut output, &mut digest).unwrap(), LIMIT);
        assert_eq!(hex::encode(digest.finalize()), expected);
    }

    #[test]
    fn streamed_export_size_gate_accepts_electron_limit_before_reading() {
        // Cancellation distinguishes admission from size rejection without
        // allocating or reading a large fixture.
        let admit = |length| {
            verified_pass(
                &mut std::io::empty(),
                Pass::Verify(&mut Vec::new()),
                length,
                Some("unused"),
                || Err(Error::Revoked),
                false,
            )
        };
        assert!(matches!(admit(16 * 1024 * 1024 + 1), Err(Error::Revoked)));
        assert!(matches!(admit(50 * 1024 * 1024), Err(Error::Revoked)));
        assert!(matches!(
            admit(50 * 1024 * 1024 + 1),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn external_open_excludes_executable_associations() {
        assert!(openable(Path::new("book.PDF")));
        for name in [
            "file.pdf.lnk",
            "file.exe:fake.pdf",
            "file.url",
            "file.js",
            "file.py",
            "file.cmd",
            "file.exe",
            "file",
        ] {
            assert!(!openable(Path::new(name)));
        }
    }

    #[test]
    fn export_suggestion_cannot_supply_a_path_or_change_format() {
        assert_eq!(safe_name("../notes?.exe", "md"), "notes.md");
        assert_eq!(safe_name("...", "txt"), "document.txt");
    }
}
