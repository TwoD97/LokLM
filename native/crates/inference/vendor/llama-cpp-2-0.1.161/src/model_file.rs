//! Private Windows CRT-stream ownership. Rust never owns or dereferences FILE.
#[cfg(any(windows, test))]
use llama_cpp_sys_2 as sys;

/// Typed same-object load failures without paths, handles or model contents.
#[derive(Debug, Clone, Copy, Eq, PartialEq, thiserror::Error)]
pub enum OpenModelFileError {
    /// Source must be a live, nondirectory disk file.
    #[error("Invalid open model file")]
    InvalidHandle,
    /// Native handle duplication failed.
    #[error("Model file duplication failed")]
    Duplicate,
    /// The native CRT could not adopt the duplicate.
    #[error("Model file descriptor creation failed")]
    Descriptor,
    /// Stream creation or unbuffered configuration failed.
    #[error("Model stream creation failed")]
    Stream,
    /// Seeking to the required beginning failed.
    #[error("Model stream rewind failed")]
    Seek,
    /// Metadata could not be parsed as GGUF.
    #[error("Invalid GGUF metadata")]
    InvalidGguf,
    /// Any split metadata is unsupported; no companion is reopened.
    #[error("Split GGUF is not supported by the open-file loader")]
    SplitUnsupported,
    /// Native model creation failed or was cancelled.
    #[error("Native open-file model load failed")]
    Model,
    /// Target/CRT configuration is unsupported.
    #[error("Open-file model loader is unsupported")]
    Unsupported,
    /// A native exception was caught at the bridge boundary.
    #[error("Native open-file loader exception")]
    NativeException,
    /// Invalid state or inconsistent output, including second load attempt.
    #[error("Invalid open-file loader state")]
    State,
}

#[cfg(any(windows, test))]
fn status(value: sys::llama_rs_model_file_status) -> Result<(), OpenModelFileError> {
    use OpenModelFileError as E;
    Err(match value {
        sys::LLAMA_RS_FILE_OK => return Ok(()),
        sys::LLAMA_RS_FILE_INVALID_HANDLE => E::InvalidHandle,
        sys::LLAMA_RS_FILE_DUPLICATE_FAILED => E::Duplicate,
        sys::LLAMA_RS_FILE_CRT_OPEN_FAILED => E::Descriptor,
        sys::LLAMA_RS_FILE_STREAM_FAILED => E::Stream,
        sys::LLAMA_RS_FILE_SEEK_FAILED => E::Seek,
        sys::LLAMA_RS_FILE_INVALID_GGUF => E::InvalidGguf,
        sys::LLAMA_RS_FILE_SPLIT_UNSUPPORTED => E::SplitUnsupported,
        sys::LLAMA_RS_FILE_MODEL_FAILED => E::Model,
        sys::LLAMA_RS_FILE_UNSUPPORTED => E::Unsupported,
        sys::LLAMA_RS_FILE_EXCEPTION => E::NativeException,
        _ => E::State,
    })
}

#[cfg(windows)]
pub(crate) struct NativeModelFile {
    owner: std::ptr::NonNull<sys::llama_rs_model_file>,
}

#[cfg(windows)]
impl std::fmt::Debug for NativeModelFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeModelFile").finish_non_exhaustive()
    }
}

// SAFETY: the native stream is owned, not tied to the creating thread; all
// operations require &mut and its opaque pointer never escapes. No public shared
// operation touches the FILE. Model destruction frees native weights first.
#[cfg(windows)]
unsafe impl Send for NativeModelFile {}
#[cfg(windows)]
unsafe impl Sync for NativeModelFile {}

#[cfg(windows)]
impl NativeModelFile {
    pub(crate) fn open(file: &mut std::fs::File) -> Result<Self, OpenModelFileError> {
        use std::os::windows::io::AsRawHandle;
        let mut owner = std::ptr::null_mut();
        // SAFETY: std File owns the borrowed live OS handle for this call. The
        // bridge adopts only its own duplicate, never the original Rust handle.
        status(unsafe {
            sys::llama_rs_model_file_open_win32(file.as_raw_handle(), &raw mut owner)
        })?;
        Ok(Self {
            owner: std::ptr::NonNull::new(owner).ok_or(OpenModelFileError::State)?,
        })
    }

    pub(crate) fn load(
        &mut self,
        params: sys::llama_model_params,
    ) -> Result<std::ptr::NonNull<sys::llama_model>, OpenModelFileError> {
        let mut model = std::ptr::null_mut();
        status(unsafe {
            sys::llama_rs_model_file_load(self.owner.as_ptr(), params, &raw mut model)
        })?;
        std::ptr::NonNull::new(model).ok_or(OpenModelFileError::State)
    }
}

#[cfg(windows)]
impl Drop for NativeModelFile {
    fn drop(&mut self) {
        unsafe { sys::llama_rs_model_file_free(self.owner.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status_preserves_split_and_unknown_errors() {
        assert_eq!(
            status(sys::LLAMA_RS_FILE_SPLIT_UNSUPPORTED),
            Err(OpenModelFileError::SplitUnsupported)
        );
        assert_eq!(status(999), Err(OpenModelFileError::State));
        assert_eq!(status(sys::LLAMA_RS_FILE_OK), Ok(()));
    }
    #[test]
    fn null_owner_is_rejected_without_crt_or_model_access() {
        unsafe {
            let mut owner = std::ptr::null_mut();
            let error = sys::llama_rs_model_file_open_win32(std::ptr::null_mut(), &raw mut owner);
            assert_ne!(error, sys::LLAMA_RS_FILE_OK);
            assert!(owner.is_null());
            let mut model = std::ptr::null_mut();
            let error = sys::llama_rs_model_file_load(
                std::ptr::null_mut(),
                sys::llama_model_default_params(),
                &raw mut model,
            );
            assert_ne!(error, sys::LLAMA_RS_FILE_OK);
            assert!(model.is_null());
            sys::llama_rs_model_file_free(std::ptr::null_mut());
        }
    }

    #[cfg(windows)]
    #[test]
    fn real_metadata_preflight_rejects_splits_and_preserves_original() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::{
            fs::OpenOptions,
            io::{Read, Seek, SeekFrom, Write},
        };
        // No backend/model initialization; only actual GGUF metadata parser.
        let params = unsafe { sys::llama_model_default_params() };
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("loklm-file-{}-{unique}-ä.gguf", std::process::id()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let cleanup = Cleanup(path.clone());
        for key in [
            None,
            Some("split.count"),
            Some("split.no"),
            Some("split.tensors.count"),
        ] {
            let mut bytes = b"GGUF".to_vec();
            bytes.extend_from_slice(&3u32.to_le_bytes());
            bytes.extend_from_slice(&0u64.to_le_bytes()); // no tensors
            bytes.extend_from_slice(&1u64.to_le_bytes()); // deliberately truncated if no key
            if let Some(key) = key {
                bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
                bytes.extend_from_slice(key.as_bytes());
                bytes.extend_from_slice(&7u32.to_le_bytes()); // BOOL: wrong type for split count
                bytes.push(0);
                bytes.resize(bytes.len().div_ceil(32) * 32, 0);
            }
            let mut writer = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .unwrap();
            writer.write_all(&bytes).unwrap();
            drop(writer);
            let mut original = OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&path)
                .unwrap();
            assert!(OpenOptions::new().write(true).open(&path).is_err());
            assert!(std::fs::remove_file(&path).is_err());
            original.seek(SeekFrom::End(0)).unwrap();
            let mut stream = NativeModelFile::open(&mut original).unwrap();
            let expected = if key.is_some() {
                OpenModelFileError::SplitUnsupported
            } else {
                OpenModelFileError::InvalidGguf
            };
            assert_eq!(stream.load(params), Err(expected));
            assert_eq!(stream.load(params), Err(OpenModelFileError::State));
            drop(stream);
            original.seek(SeekFrom::Start(0)).unwrap();
            let mut recovered = Vec::new();
            original.read_to_end(&mut recovered).unwrap();
            assert_eq!(recovered, bytes);
            drop(original);
            std::fs::remove_file(&path).unwrap();
        }
        drop(cleanup);
    }
}
