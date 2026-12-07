//! Explicit OS clipboard fallback for the Writing result. The original renderer
//! used `navigator.clipboard.writeText`; the native view tries the same WebView
//! API first and only then asks the desktop to place the exact text as
//! `CF_UNICODETEXT`. Nothing is read back by the application.
use loklm_core::{Error, Result};

#[cfg(windows)]
mod win32 {
    use super::{Error, Result};
    use std::{thread::sleep, time::Duration};
    use windows_sys::Win32::{
        Foundation::{GlobalFree, HGLOBAL},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };

    /// Standard clipboard format 13; the constant lives in `Win32_System_Ole`,
    /// which is not otherwise needed.
    const CF_UNICODETEXT: u32 = 13;

    struct Open;
    impl Open {
        fn acquire() -> Result<Self> {
            // Another process may hold the clipboard for a moment; the original
            // WebView API retried internally as well. Never wait on it for long.
            for attempt in 0..10 {
                if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                    return Ok(Self);
                }
                if attempt < 9 {
                    sleep(Duration::from_millis(20));
                }
            }
            Err(Error::Invalid("The clipboard is in use by another application".into()))
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    pub(super) fn write_text(text: &str) -> Result<()> {
        if text.contains('\0') {
            return Err(Error::Invalid(
                "Clipboard text must not contain NUL characters".into(),
            ));
        }
        let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let _open = Open::acquire()?;
        unsafe {
            let handle: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
            if handle.is_null() {
                return Err(Error::Invalid("Clipboard memory allocation failed".into()));
            }
            let target = GlobalLock(handle).cast::<u16>();
            if target.is_null() {
                GlobalFree(handle);
                return Err(Error::Invalid("Clipboard memory could not be locked".into()));
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
            GlobalUnlock(handle);
            if EmptyClipboard() == 0 || SetClipboardData(CF_UNICODETEXT, handle).is_null() {
                GlobalFree(handle);
                return Err(Error::Invalid("The clipboard refused the text".into()));
            }
            // Ownership of `handle` passed to the clipboard on success.
        }
        Ok(())
    }

    /// Test readback only; the application never reads the clipboard.
    #[cfg(test)]
    pub(super) fn read_text() -> Result<Option<String>> {
        use windows_sys::Win32::System::DataExchange::GetClipboardData;
        let _open = Open::acquire()?;
        unsafe {
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                return Ok(None);
            }
            let source = GlobalLock(handle).cast::<u16>();
            if source.is_null() {
                return Err(Error::Invalid("Clipboard memory could not be locked".into()));
            }
            let mut units = Vec::new();
            let mut index = 0;
            loop {
                let unit = *source.add(index);
                if unit == 0 {
                    break;
                }
                units.push(unit);
                index += 1;
            }
            GlobalUnlock(handle);
            Ok(Some(String::from_utf16_lossy(&units)))
        }
    }
}

/// Place `text` on the OS clipboard as Unicode text. Windows only; the desktop
/// preview has no other validated platform.
pub(crate) fn write_text(text: &str) -> Result<()> {
    #[cfg(windows)]
    {
        win32::write_text(text)
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        Err(Error::Unsupported(
            "OS clipboard fallback is only validated on Windows".into(),
        ))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn rejects_interior_nul_without_touching_the_clipboard() {
        assert!(write_text("a\0b").is_err());
    }

    /// Touches the user's real clipboard, so it runs only when explicitly
    /// requested and restores any previous text afterwards.
    #[test]
    fn roundtrips_exact_unicode_text_when_explicitly_enabled() {
        if std::env::var("LOKLM_CLIPBOARD_TEST").as_deref() != Ok("1") {
            return;
        }
        let previous = win32::read_text().unwrap();
        let sample = "LokLM synthetic clipboard check ✓ 😀 Grüße\n„zweite Zeile“";
        write_text(sample).unwrap();
        assert_eq!(win32::read_text().unwrap().as_deref(), Some(sample));
        if let Some(previous) = previous {
            write_text(&previous).unwrap();
            assert_eq!(win32::read_text().unwrap(), Some(previous));
        }
    }
}
