#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Capture {
    Idle,
    Active,
    Discarding,
}

impl Capture {
    /// Keep ownership of Cancel until the browser has settled the pending capture.
    pub fn cancel(self) -> Option<Self> {
        (self != Self::Idle).then_some(Self::Discarding)
    }
}

pub fn speaker_count(diarize: bool, input: &str) -> Option<u8> {
    if !diarize || input.is_empty() {
        Some(0)
    } else {
        input.parse::<u8>().ok().filter(|count| *count <= 20)
    }
}

/// Only the Library needs a workspace. Speech can run before one is selected.
pub fn route_drop(media_view: bool, media_files: bool, workspace: bool, count: u64) -> Result<bool, &'static str> {
    match (media_view, media_files) {
        (false, true) => Err("media"),
        (true, false) => Err("documents"),
        (false, false) if !workspace => Err("workspace"),
        (true, true) if count > 8 => Err("media_count"),
        _ if count == 0 || count > 128 => Err("count"),
        _ => Ok(count > 1),
    }
}

/// Microphone failure text, matching the original Transcription view: a denied
/// permission and a missing device get their own guidance, other failures keep
/// the capture's own message in English and a generic hint in German.
pub fn microphone_error(name: Option<&str>, message: Option<&str>, german: bool) -> String {
    match (name, message, german) {
        (Some("NotAllowedError" | "SecurityError"), _, false) => {
            "Microphone blocked. Allow mic access in your OS privacy settings, then retry.".into()
        }
        (Some("NotAllowedError" | "SecurityError"), _, true) => {
            "Mikrofon blockiert. Mikrofonzugriff in den System-Datenschutzeinstellungen erlauben und erneut versuchen.".into()
        }
        (Some("NotFoundError"), _, false) => "No microphone found.".into(),
        (Some("NotFoundError"), _, true) => "Kein Mikrofon gefunden.".into(),
        (_, Some(UNAVAILABLE), false) => "Microphone capture is unavailable in this build.".into(),
        (_, Some(UNAVAILABLE), true) => "Mikrofonaufnahme ist in diesem Build nicht verfügbar.".into(),
        (_, Some("Microphone recording exceeded 8 MiB."), true) => "Die Aufnahme überschreitet 8 MiB.".into(),
        (_, Some("Could not read the microphone recording."), true) => "Die Aufnahme konnte nicht gelesen werden.".into(),
        (_, _, true) => "Aufnahme fehlgeschlagen. Mikrofon und Zugriffsrechte prüfen.".into(),
        (_, Some(message), false) if !message.is_empty() => message.into(),
        _ => "Could not capture microphone audio.".into(),
    }
}

/// Thrown by the capture script when the WebView has no getUserMedia/MediaRecorder.
pub const UNAVAILABLE: &str = "Microphone capture is unavailable in this desktop WebView.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microphone_errors_match_the_original_guidance() {
        let denied = microphone_error(Some("NotAllowedError"), Some("Permission denied"), false);
        assert_eq!(denied, "Microphone blocked. Allow mic access in your OS privacy settings, then retry.");
        assert!(microphone_error(Some("NotAllowedError"), None, true).starts_with("Mikrofon blockiert."));
        assert_eq!(microphone_error(Some("NotFoundError"), Some("Requested device not found"), false), "No microphone found.");
        assert_eq!(microphone_error(Some("NotFoundError"), None, true), "Kein Mikrofon gefunden.");
        assert_eq!(microphone_error(Some("Error"), Some(UNAVAILABLE), false), "Microphone capture is unavailable in this build.");
        assert_eq!(microphone_error(Some("Error"), Some("Microphone recording failed."), false), "Microphone recording failed.");
        assert_eq!(microphone_error(None, None, false), "Could not capture microphone audio.");
        assert_eq!(microphone_error(Some("AbortError"), Some("x"), true), "Aufnahme fehlgeschlagen. Mikrofon und Zugriffsrechte prüfen.");
    }

    #[test]
    fn drop_routes_only_to_the_matching_view_and_preserves_single_file_mode() {
        assert_eq!(route_drop(true, true, false, 1), Ok(false));
        assert_eq!(route_drop(true, true, false, 2), Ok(true));
        assert_eq!(route_drop(false, false, true, 2), Ok(true));
        assert_eq!(route_drop(false, false, false, 2), Err("workspace"));
        assert_eq!(route_drop(false, true, true, 1), Err("media"));
        assert_eq!(route_drop(true, false, true, 1), Err("documents"));
        assert_eq!(route_drop(true, true, false, 0), Err("count"));
        assert_eq!(route_drop(true, true, false, 9), Err("media_count"));
    }

    #[test]
    fn capture_cancel_is_idempotent_until_settled() {
        assert_eq!(Capture::Idle.cancel(), None);
        let stopped = Capture::Active.cancel().unwrap();
        assert_eq!(stopped, Capture::Discarding);
        assert_eq!(stopped.cancel(), Some(stopped));
    }

    #[test]
    fn speaker_count_rejects_overflow_and_ignores_hidden_input() {
        assert_eq!(speaker_count(true, ""), Some(0));
        assert_eq!(speaker_count(true, "20"), Some(20));
        for invalid in ["-1", "2.5", "21", "256"] {
            assert_eq!(speaker_count(true, invalid), None);
            assert_eq!(speaker_count(false, invalid), Some(0));
        }
    }
}
