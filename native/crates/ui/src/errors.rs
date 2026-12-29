//! Keep protocol strings available for retry and recovery decisions. Only
//! known diagnostics and validated numeric parameters belong in the UI.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Code {
    InvalidInput,
    UnsupportedFormat,
    ModelNotReady,
    NoContent,
    QuizFailure,
    AudioDecode,
    ProviderHttp(u16),
    Timeout,
    StartFailed,
    ExportFailed,
    Unknown,
}

impl Code {
    fn classify(raw: &str) -> Self {
        let detail = raw.strip_prefix("Invalid input: ").unwrap_or(raw);
        if let Some(status) = detail.strip_prefix("Ollama returned HTTP ")
            && let Ok(status @ 100..=599) = status.parse::<u16>()
        {
            return Self::ProviderHttp(status);
        }
        if detail.starts_with("model_not_ready:") {
            Self::ModelNotReady
        } else if detail.starts_with("no_content:") {
            Self::NoContent
        } else if detail.starts_with("QUIZ: ") {
            Self::QuizFailure
        } else if detail.contains("Audio decoder failed") {
            Self::AudioDecode
        } else if detail.ends_with(" exceeded its time limit") {
            Self::Timeout
        } else if detail.contains(" could not start: ") {
            Self::StartFailed
        } else if detail.starts_with("Could not export transcript: ") {
            Self::ExportFailed
        } else if raw.starts_with("Unsupported format: ") {
            Self::UnsupportedFormat
        } else if raw != detail {
            Self::InvalidInput
        } else {
            Self::Unknown
        }
    }

    fn text(self, german: bool) -> String {
        let (en, de) = match self {
            Self::ProviderHttp(status) => {
                return if german {
                    format!("Ollama antwortete mit HTTP {status}.")
                } else {
                    format!("Ollama returned HTTP {status}")
                };
            }
            Self::InvalidInput => (
                "Check your input and try again.",
                "Prüfe deine Eingabe und versuche es erneut.",
            ),
            Self::UnsupportedFormat => (
                "Unsupported format. Original data was not modified.",
                "Nicht unterstütztes Format. Die Originaldaten wurden nicht geändert.",
            ),
            Self::ModelNotReady => (
                "Load a language model in Settings first.",
                "Lade zuerst ein Sprachmodell in den Einstellungen.",
            ),
            Self::NoContent => (
                "This document has no indexed text.",
                "Dieses Dokument enthält keinen indexierten Text.",
            ),
            Self::QuizFailure => (
                "Could not complete the quiz operation.",
                "Der Quizvorgang konnte nicht abgeschlossen werden.",
            ),
            Self::AudioDecode => (
                "Couldn't read this audio file.",
                "Diese Audiodatei konnte nicht gelesen werden.",
            ),
            Self::Timeout => (
                "The operation timed out.",
                "Das Zeitlimit wurde überschritten.",
            ),
            Self::StartFailed => (
                "Could not start the operation.",
                "Der Vorgang konnte nicht gestartet werden.",
            ),
            Self::ExportFailed => (
                "Could not export the transcript.",
                "Das Transkript konnte nicht exportiert werden.",
            ),
            Self::Unknown => (
                "Operation failed. Please try again.",
                "Vorgang fehlgeschlagen. Bitte versuche es erneut.",
            ),
        };
        if german { de } else { en }.to_owned()
    }
}

/// Render a rejection or a persisted error. Never echo paths, arbitrary
/// provider text, diagnostic prefixes or an unrecognised service code.
pub fn backend(raw: &str, german: bool) -> String {
    let detail = raw.strip_prefix("Invalid input: ").unwrap_or(raw);
    let detail = detail.strip_prefix("QUIZ: ").unwrap_or(detail);
    if let Some((en, de)) = FIXED.iter().find(|(en, de)| detail == *en || detail == *de) {
        return if german {
            *de
        } else {
            en.strip_prefix("model_not_ready: ").unwrap_or(en)
        }
        .to_owned();
    }
    if let Some(inner) = between(
        raw,
        "Unsupported format: ",
        "; original data was not modified",
    ) && let Some(reason) = fixed(inner)
    {
        return if german {
            format!(
                "Nicht unterstütztes Format: {} Die Originaldaten wurden nicht geändert.",
                sentence(&reason)
            )
        } else {
            raw.to_owned()
        };
    }
    Code::classify(raw).text(german)
}

/// Also used with trusted, locally formatted messages (including user names).
/// Backend errors are handled separately by `backend`.
pub fn localize(message: &str, german: bool) -> String {
    // Older provider replies already contain translated text. Match only
    // the envelope so a workspace named "Arbeitsbereich" is never renamed.
    if german {
        if let Some(count) = between(message, "Alle Quellen umgestellt. ", " Arbeitsbereiche neu indiziert.")
            .and_then(|n| n.parse::<u64>().ok())
        {
            return if count == 1 {
                "Alle Quellen umgestellt. Ein Workspace neu indexiert.".into()
            } else {
                format!("Alle Quellen umgestellt. {count} Workspaces neu indexiert.")
            };
        }
        if let Some(prefix) = message.strip_suffix(
            "Öffne jeden betroffenen Arbeitsbereich und wähle „Arbeitsbereich indexieren“.",
        ) {
            return format!("{prefix}Öffne jeden betroffenen Workspace und wähle „Workspace indexieren“.");
        }
    }
    if let Some(summary) =
        message.strip_suffix(" Refresh the document list to see the saved translation.")
    {
        let hint = if german {
            "Aktualisiere die Dokumentliste, um die gespeicherte Übersetzung zu sehen."
        } else {
            "Refresh the document list to see the saved translation."
        };
        return format!("{} {hint}", localize(summary, german));
    }
    if let Some(count) = between(
        message,
        "Saved as a new document and embedded ",
        " passages for semantic search.",
    )
    .and_then(|n| n.parse::<u64>().ok())
        && german
    {
        return format!(
            "Als neues Dokument gespeichert. {count} Abschnitte für die semantische Suche eingebettet."
        );
    }
    if let Some(reason) = between(
        message,
        "Saved source safely; indexing failed: ",
        ". Reindex the new document to retry.",
    ) {
        let detail = backend(reason, german);
        return if german {
            format!(
                "Quelle gespeichert. Indexierung fehlgeschlagen. {detail} Indiziere das neue Dokument erneut."
            )
        } else {
            format!("Source saved. Indexing failed. {detail} Reindex the new document to retry.")
        };
    }
    if let Some(reason) = between(
        message,
        "Saved as a new document; embedding failed: ",
        ". Index the workspace to retry.",
    ) {
        let detail = backend(reason, german);
        return if german {
            format!(
                "Als neues Dokument gespeichert. Einbettung fehlgeschlagen. {detail} Indiziere den Workspace erneut."
            )
        } else {
            format!("New document saved. Embedding failed. {detail} Index the workspace to retry.")
        };
    }
    if let Some(reason) = between(
        message,
        "Transcript saved, but passage indexing failed: ",
        ". Reindex the document to retry.",
    ) {
        let detail = backend(reason, german);
        return if german {
            format!(
                "Transkript gespeichert. Indexierung fehlgeschlagen. {detail} Indiziere das Dokument erneut."
            )
        } else {
            format!(
                "Transcript saved, but indexing failed. {detail} Reindex the document to retry."
            )
        };
    }
    if message.starts_with("Invalid input: ")
        || message.starts_with("QUIZ: ")
        || message.starts_with("Ollama returned HTTP ")
        || message.starts_with("Unsupported format: ")
    {
        return backend(message, german);
    }
    if !german {
        return message.to_owned();
    }
    message.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// Fixed messages from the desktop and core crates that reach the screen.
const FIXED: &[(&str, &str)] = &[
    (
        "Transcript saved to the workspace.",
        "Transkript im Workspace gespeichert.",
    ),
    // Session, storage and account.
    (
        "Existing account copied. Unlock the native copy with your password.",
        "Konto kopiert. Entsperre die native Kopie mit deinem Passwort.",
    ),
    (
        "Vault is locked or the operation was cancelled",
        "Der Tresor ist gesperrt oder der Vorgang wurde abgebrochen.",
    ),
    (
        "Authentication failed or encrypted data is damaged",
        "Anmeldung fehlgeschlagen oder verschlüsselte Daten sind beschädigt.",
    ),
    (
        "Storage operation failed",
        "Speichervorgang fehlgeschlagen.",
    ),
    ("Invalid data format", "Ungültiges Datenformat."),
    (
        "Database operation failed",
        "Datenbankvorgang fehlgeschlagen.",
    ),
    ("Operation failed", "Vorgang fehlgeschlagen."),
    ("Invalid response", "Ungültige Antwort."),
    ("Invalid credentials", "Ungültige Anmeldedaten."),
    (
        "Current password is incorrect",
        "Das aktuelle Passwort ist falsch.",
    ),
    (
        "Too many attempts; wait five minutes",
        "Zu viele Versuche. Warte fünf Minuten.",
    ),
    (
        "Display name must contain 3–32 characters",
        "Der Anzeigename muss 3–32 Zeichen enthalten.",
    ),
    (
        "Invalid recovery phrase",
        "Ungültige Wiederherstellungsphrase.",
    ),
    ("A vault already exists", "Es gibt bereits einen Tresor."),
    (
        "Choose the original loklm.vault",
        "Wähle die ursprüngliche loklm.vault.",
    ),
    (
        "Lock could not be confirmed.",
        "Das Sperren konnte nicht bestätigt werden.",
    ),
    (
        "Legacy PGlite archive exported.",
        "PGlite-Archiv exportiert.",
    ),
    ("Password changed.", "Passwort geändert."),
    (
        "Recovery phrase replaced.",
        "Wiederherstellungsphrase ersetzt.",
    ),
    ("Display name saved.", "Anzeigename gespeichert."),
    ("Settings saved", "Einstellungen gespeichert."),
    // Workspaces, documents and folders.
    ("Workspace name saved.", "Workspace-Name gespeichert."),
    ("Default workspace updated.", "Standard-Workspace geändert."),
    ("Select a workspace", "Wähle einen Workspace."),
    (
        "This workspace no longer exists",
        "Dieser Workspace existiert nicht mehr.",
    ),
    (
        "Workspace changed. Review it before deleting.",
        "Der Workspace hat sich geändert. Prüfe ihn vor dem Löschen.",
    ),
    (
        "Select up to 128 document files",
        "Wähle bis zu 128 Dokumentdateien.",
    ),
    (
        "Unsupported document file type",
        "Nicht unterstützter Dokumenttyp.",
    ),
    ("The source file is missing", "Die Quelldatei fehlt."),
    (
        "The source file is missing. Replace its source to continue.",
        "Die Quelldatei fehlt. Ersetze die Quelle, um fortzufahren.",
    ),
    ("Document not found", "Dokument nicht gefunden."),
    (
        "Document no longer exists",
        "Das Dokument existiert nicht mehr.",
    ),
    (
        "Document not found in this workspace",
        "Dokument in diesem Workspace nicht gefunden.",
    ),
    (
        "Document larger than 16 MiB",
        "Das Dokument ist größer als 16 MiB.",
    ),
    (
        "Maximum import size is 16 MiB",
        "Die maximale Importgröße ist 16 MiB.",
    ),
    (
        "No text recognized in the document",
        "Im Dokument wurde kein Text erkannt.",
    ),
    (
        "This source is already in the library",
        "Diese Quelle ist bereits in der Bibliothek.",
    ),
    (
        "This document changed. Reopen it and try again.",
        "Dieses Dokument hat sich geändert. Öffne es erneut und versuche es noch einmal.",
    ),
    (
        "A selected document is no longer in this workspace",
        "Ein ausgewähltes Dokument ist nicht mehr in diesem Workspace.",
    ),
    (
        "Select a regular source file",
        "Wähle eine reguläre Quelldatei.",
    ),
    ("Select a regular folder", "Wähle einen regulären Ordner."),
    (
        "Folder no longer exists",
        "Der Ordner existiert nicht mehr.",
    ),
    (
        "This source is no longer awaiting a decision",
        "Für diese Quelle steht keine Entscheidung mehr aus.",
    ),
    (
        "Generated source unchanged.",
        "Erzeugte Quelle unverändert.",
    ),
    (
        "Replacement cancelled. Source unchanged.",
        "Ersetzen abgebrochen. Die Quelle bleibt unverändert.",
    ),
    (
        "Could not show this file",
        "Diese Datei konnte nicht angezeigt werden.",
    ),
    (
        "Could not copy. Select the message to copy it manually.",
        "Kopieren fehlgeschlagen. Markiere die Nachricht, um sie manuell zu kopieren.",
    ),
    // Translation
    (
        "Translation title exceeds limit",
        "Der Titel der Übersetzung ist zu lang.",
    ),
    (
        "Translation accepts up to 200,000 characters at a time.",
        "Du kannst bis zu 200.000 Zeichen auf einmal übersetzen.",
    ),
    (
        "Unsupported translation language.",
        "Diese Übersetzungssprache wird nicht unterstützt.",
    ),
    (
        "Invalid translation chunk budget.",
        "Ungültige Abschnittsgröße für die Übersetzung.",
    ),
    (
        "Invalid sentence locale.",
        "Ungültige Sprache für die Satzerkennung.",
    ),
    (
        "Translation requires a model context of at least 1,536 tokens.",
        "Die Übersetzung erfordert ein Kontextfenster von mindestens 1.536 Tokens.",
    ),
    (
        "Incomplete translation.",
        "Die Übersetzung ist unvollständig.",
    ),
    (
        "The language model returned an empty translation. Please retry.",
        "Das Sprachmodell hat eine leere Übersetzung geliefert. Bitte versuche es erneut.",
    ),
    (
        "The translation source contains unpaired UTF16 units.",
        "Der Ausgangstext enthält ungültige UTF-16-Zeichen.",
    ),
    (
        "Saved as a new document. Load an embedding model and index the workspace to add semantic search.",
        "Als neues Dokument gespeichert. Lade ein Einbettungsmodell und indiziere den Workspace, um die semantische Suche zu aktivieren.",
    ),
    (
        "Sentence settings unavailable",
        "Einstellungen für die Satzerkennung nicht verfügbar.",
    ),
    (
        "Sentence segmentation unavailable",
        "Die Satzerkennung ist nicht verfügbar.",
    ),
    (
        "Sentence locale unavailable",
        "Sprache für die Satzerkennung nicht verfügbar.",
    ),
    (
        "The file changed. Review your selection.",
        "Die Datei hat sich geändert. Prüfe die Auswahl erneut.",
    ),
    (
        "Could not reload the document list.",
        "Die Dokumentliste konnte nicht geladen werden.",
    ),
    // Chat and generation.
    (
        "Answer has missing, ambiguous or unknown source markers",
        "Die Quellenangaben in der Antwort fehlen, sind mehrdeutig oder unbekannt.",
    ),
    ("Cancelled", "Abgebrochen."),
    ("Cancelling…", "Wird abgebrochen…"),
    ("Invalid request", "Ungültige Anfrage."),
    (
        "Invalid answer response",
        "Ungültige Antwort des Sprachmodells.",
    ),
    ("Answer failed", "Die Antwort konnte nicht erstellt werden."),
    ("Invalid document revision", "Ungültige Dokumentversion."),
    (
        "The stored generated source is unavailable.",
        "Die gespeicherte Quelle ist nicht verfügbar.",
    ),
    (
        "This folder is no longer connected",
        "Dieser Ordner ist nicht mehr verbunden.",
    ),
    (
        "Workspace storage is shared",
        "Der Speicherort dieses Workspaces wird gemeinsam genutzt.",
    ),
    (
        "Workspace storage is redirected",
        "Der Speicherort dieses Workspaces wurde umgeleitet.",
    ),
    (
        "model_not_ready: Load a language model first",
        "Lade zuerst ein Sprachmodell.",
    ),
    (
        "Some saved models could not load. Check the files in System.",
        "Einige gespeicherte Modelle konnten nicht geladen werden. Prüfe die Dateien unter System.",
    ),
    (
        "Question must contain 1–4096 bytes",
        "Die Frage muss 1–4096 Bytes enthalten.",
    ),
    (
        "Conversation no longer exists",
        "Die Unterhaltung existiert nicht mehr.",
    ),
    (
        "The saved answer changed. Reload the chat.",
        "Die gespeicherte Antwort hat sich geändert. Lade den Chat neu.",
    ),
    (
        "The saved question changed. Reload the chat.",
        "Die gespeicherte Frage hat sich geändert. Lade den Chat neu.",
    ),
    (
        "model_not_ready: Load the selected generation model in Settings first.",
        "Lade zuerst das gewählte Generierungsmodell in den Einstellungen.",
    ),
    (
        "No bundled generation model prepared",
        "Kein gebündeltes Generierungsmodell vorbereitet.",
    ),
    // Models and devices.
    (
        "Load an embedding model first",
        "Lade zuerst ein Einbettungsmodell.",
    ),
    (
        "Load the bundled embedding model in System first",
        "Lade zuerst das gebündelte Einbettungsmodell unter System.",
    ),
    (
        "Load the model before remembering it",
        "Lade das Modell, bevor du es speicherst.",
    ),
    (
        "Load the pinned generation model before enabling on-demand use",
        "Lade das festgelegte Generierungsmodell, bevor du die Nutzung bei Bedarf aktivierst.",
    ),
    ("Select a GPU first", "Wähle zuerst eine GPU."),
    (
        "Choose a GPU from the list",
        "Wähle eine GPU aus der Liste.",
    ),
    ("GPU selected", "GPU ausgewählt."),
    ("Model preference saved", "Modellauswahl gespeichert."),
    ("Model selection cancelled", "Modellauswahl abgebrochen."),
    ("Model loaded", "Modell geladen."),
    ("Models unloaded", "Modelle entladen."),
    // Ollama.
    ("Ollama endpoint saved.", "Ollama-Endpunkt gespeichert."),
    (
        "Ollama generation selected.",
        "Ollama-Generierung ausgewählt.",
    ),
    (
        "Bundled generation selected.",
        "Gebündelte Generierung ausgewählt.",
    ),
    (
        "Ollama reranking selected.",
        "Ollama-Neubewertung ausgewählt.",
    ),
    (
        "Bundled reranking selected.",
        "Gebündelte Neubewertung ausgewählt.",
    ),
    (
        "Bundled embedding selected. Load its model to index workspaces.",
        "Gebündelte Einbettung ausgewählt. Lade das Modell, um Workspaces zu indizieren.",
    ),
    (
        "Could not reach the Ollama endpoint",
        "Der Ollama-Endpunkt ist nicht erreichbar.",
    ),
    (
        "Could not read the Ollama response",
        "Die Ollama-Antwort konnte nicht gelesen werden.",
    ),
    (
        "Could not read the local Ollama response",
        "Die lokale Ollama-Antwort konnte nicht gelesen werden.",
    ),
    (
        "Could not read the Ollama generation stream",
        "Der Ollama-Antwortstrom konnte nicht gelesen werden.",
    ),
    (
        "Could not initialize the Ollama provider",
        "Der Ollama-Anbieter konnte nicht eingerichtet werden.",
    ),
    ("Invalid Ollama response", "Ungültige Ollama-Antwort."),
    (
        "Invalid Ollama version response",
        "Ungültige Versionsantwort von Ollama.",
    ),
    (
        "Invalid Ollama generation record",
        "Ungültiger Ollama-Antwortdatensatz.",
    ),
    ("Invalid Ollama model name", "Ungültiger Ollama-Modellname."),
    (
        "Invalid Ollama bearer token",
        "Ungültiges Ollama-Bearer-Token.",
    ),
    (
        "Ollama response exceeds the size limit",
        "Die Ollama-Antwort überschreitet die Größenbegrenzung.",
    ),
    (
        "Ollama response exceeds the local check limit",
        "Die Ollama-Antwort überschreitet die Grenze der lokalen Prüfung.",
    ),
    (
        "Ollama generation response exceeds the size limit",
        "Die erzeugte Ollama-Antwort überschreitet die Größenbegrenzung.",
    ),
    ("Ollama request stopped", "Ollama-Anfrage gestoppt."),
    (
        "Ollama returned a generation error",
        "Ollama meldete einen Generierungsfehler.",
    ),
    (
        "Ollama returned no complete generation",
        "Ollama lieferte keine vollständige Antwort.",
    ),
    (
        "Ollama returned an incomplete reranking score",
        "Ollama lieferte eine unvollständige Bewertung.",
    ),
    (
        "Ollama reranking requires one number from 0 to 1",
        "Die Ollama-Neubewertung benötigt eine Zahl von 0 bis 1.",
    ),
    (
        "Ollama did not return one embedding",
        "Ollama lieferte keine einzelne Einbettung.",
    ),
    (
        "Ollama reached the generation limit. Try a shorter input.",
        "Ollama hat die Ausgabegrenze erreicht. Versuche eine kürzere Eingabe.",
    ),
    (
        "Ollama Quiz response failed validation",
        "Die Quiz-Antwort von Ollama ist ungültig.",
    ),
    (
        "Ollama was disabled at installation",
        "Ollama wurde bei der Installation deaktiviert.",
    ),
    (
        "Unsupported Ollama embedding dimensions",
        "Nicht unterstützte Einbettungsdimensionen von Ollama.",
    ),
    (
        "Ollama embedding dimensions changed. Verify the model in Settings and reindex.",
        "Die Einbettungsdimensionen haben sich geändert. Prüfe das Modell in den Einstellungen und indiziere neu.",
    ),
    (
        "Verify the Ollama embedding model in Settings before indexing or searching.",
        "Prüfe vor dem Indizieren oder Suchen das Ollama-Einbettungsmodell in den Einstellungen.",
    ),
    (
        "Choose an Ollama embedding model",
        "Wähle ein Ollama-Einbettungsmodell.",
    ),
    (
        "Choose an Ollama generation model",
        "Wähle ein Ollama-Generierungsmodell.",
    ),
    (
        "Choose an Ollama reranking model",
        "Wähle ein Ollama-Neubewertungsmodell.",
    ),
    (
        "Choose an Ollama model in Settings",
        "Wähle ein Ollama-Modell in den Einstellungen.",
    ),
    (
        "Choose a local Ollama port from 1 to 65535",
        "Wähle einen lokalen Ollama-Port von 1 bis 65535.",
    ),
    (
        "Enter a valid Ollama endpoint URL",
        "Gib eine gültige Ollama-Endpunkt-URL ein.",
    ),
    (
        "Use an HTTP(S) endpoint without credentials, query, or fragment",
        "Verwende einen HTTP(S)-Endpunkt ohne Zugangsdaten, Abfrage oder Fragment.",
    ),
    (
        "Confirm this remote Ollama endpoint with your account password first",
        "Bestätige diesen entfernten Ollama-Endpunkt zuerst mit deinem Kontopasswort.",
    ),
    (
        "Enter your current password to confirm this remote endpoint",
        "Gib dein aktuelles Passwort ein, um diesen entfernten Endpunkt zu bestätigen.",
    ),
    // Speech.
    (
        "Speech runtime directory is unavailable",
        "Das Verzeichnis der Spracherkennung ist nicht verfügbar.",
    ),
    (
        "Install the LokLM speech runtime next to the executable",
        "Installiere die LokLM-Sprachlaufzeit neben der Programmdatei.",
    ),
    (
        "Invalid transcription language or speaker count",
        "Ungültige Transkriptionssprache oder Sprecherzahl.",
    ),
    ("Unknown Whisper model", "Unbekanntes Whisper-Modell."),
    (
        "Speech result exceeds 4 MiB",
        "Das Transkriptionsergebnis ist größer als 4 MiB.",
    ),
    (
        "Select a non-empty audio or video file of up to 512 MiB",
        "Wähle eine nicht leere Audio- oder Videodatei bis 512 MiB.",
    ),
    (
        "Select a regular audio or video file",
        "Wähle eine reguläre Audio- oder Videodatei.",
    ),
    (
        "Select audio with a duration greater than zero and at most 30 minutes",
        "Wähle eine Aufnahme mit mehr als null und höchstens 30 Minuten Länge.",
    ),
    (
        "Select supported audio or video files only",
        "Wähle nur unterstützte Audio- oder Videodateien.",
    ),
    (
        "Select up to eight audio files",
        "Wähle bis zu acht Audiodateien.",
    ),
    (
        "Too many transcript segments",
        "Zu viele Transkriptabschnitte.",
    ),
    (
        "Transcript exceeds 4 MiB",
        "Das Transkript ist größer als 4 MiB.",
    ),
    (
        "Export folder is unavailable",
        "Der Exportordner ist nicht verfügbar.",
    ),
    // Quiz.
    (
        "Another quiz is still running or stopping",
        "Ein anderes Quiz läuft noch oder wird gestoppt.",
    ),
    (
        "Wait for the current quiz operation to stop before retrying",
        "Warte, bis der aktuelle Quizvorgang beendet ist.",
    ),
    (
        "Wait for the quiz operation to finish stopping before using or replacing models",
        "Warte, bis der Quizvorgang beendet ist, bevor du Modelle nutzt oder wechselst.",
    ),
    (
        "No indexable content in selected documents",
        "Die ausgewählten Dokumente enthalten keinen indexierbaren Inhalt.",
    ),
    (
        "Quiz output exceeds limits; nothing was published",
        "Die Quizausgabe überschreitet die Grenzen. Nichts wurde übernommen.",
    ),
    (
        "Quiz name must be 1–128 characters",
        "Der Quizname muss 1–128 Zeichen haben.",
    ),
    ("Quiz no longer exists", "Das Quiz existiert nicht mehr."),
    (
        "Attempt no longer exists",
        "Der Versuch existiert nicht mehr.",
    ),
    (
        "Quiz changed; reload before retrying",
        "Das Quiz hat sich geändert. Lade es vor dem nächsten Versuch neu.",
    ),
    (
        "Quiz page changed; reload",
        "Die Quizliste hat sich geändert. Lade sie neu.",
    ),
    (
        "History page changed; reload",
        "Der Verlauf hat sich geändert. Lade ihn neu.",
    ),
    (
        "Select documents within the supported limit",
        "Wähle Dokumente innerhalb der unterstützten Grenze.",
    ),
    (
        "Select at least two distinct quizzes",
        "Wähle mindestens zwei verschiedene Quizze.",
    ),
    (
        "A selected document is not ready",
        "Ein ausgewähltes Dokument ist noch nicht bereit.",
    ),
    (
        "Source changed during generation; retry with current material",
        "Die Quelle hat sich während der Erstellung geändert. Versuche es mit dem aktuellen Material erneut.",
    ),
    (
        "Selected material exceeds limits; nothing was sliced",
        "Das ausgewählte Material ist zu umfangreich.",
    ),
    (
        "Only a failed quiz can be retried",
        "Nur ein fehlgeschlagenes Quiz kann erneut erstellt werden.",
    ),
    (
        "No accepted questions or question limit exceeded",
        "Keine verwendbaren Fragen oder Fragengrenze überschritten.",
    ),
];

fn fixed(text: &str) -> Option<String> {
    FIXED
        .iter()
        .find(|(en, _)| *en == text)
        .map(|(_, de)| (*de).to_owned())
}

/// `text` between a fixed head and tail.
fn between<'a>(text: &'a str, head: &str, tail: &str) -> Option<&'a str> {
    text.strip_prefix(head)?.strip_suffix(tail)
}

fn line(text: &str) -> String {
    if let Some(known) = fixed(text) {
        return known;
    }
    if text.starts_with("Invalid input: ") || text.starts_with("Unsupported format: ") {
        return backend(text, true);
    }
    known_line(text).unwrap_or_else(|| text.to_owned())
}

fn sentence(text: &str) -> String {
    if text.ends_with(['.', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

fn known_line(text: &str) -> Option<String> {
    if let Some(known) = fixed(text) {
        return Some(known);
    }
    if Code::classify(text) != Code::Unknown {
        return Some(backend(text, true));
    }
    if let Some((version, archive)) = between(
        text,
        "Converted the v",
        ". Legacy database tables were not imported. Unlock with your original password.",
    )
    .and_then(|v| v.split_once(" copy. The encrypted original is in "))
        && matches!(version, "4" | "5")
    {
        return Some(format!(
            "Kopie von Version {version} konvertiert. Das verschlüsselte Original liegt in {archive}. Alte Datenbanktabellen wurden nicht importiert. Entsperre die Kopie mit deinem ursprünglichen Passwort."
        ));
    }
    if let Some(reason) = text.strip_prefix("Folder connected. Could not classify workspace: ") {
        return Some(format!(
            "Ordner verbunden. Workspace konnte nicht eingeordnet werden: {}",
            backend(reason, true)
        ));
    }
    if let Some(reason) = text.strip_suffix(" Check the current stored revision before retrying.") {
        return Some(format!(
            "{} Prüfe vor dem nächsten Versuch den gespeicherten Stand.",
            sentence(&line(reason))
        ));
    }
    if let Some(count) = between(
        text,
        "Indexed ",
        " passages. Completed chunks are restart checkpoints.",
    ) {
        return Some(format!(
            "{count} Abschnitte indiziert. Fertige Abschnitte bleiben erhalten."
        ));
    }
    if let Some(rest) = between(text, "Indexed ", " workspaces need a retry.")
        && let Some((passages, failed)) = rest.split_once(" passages. ")
    {
        return Some(format!(
            "{passages} Abschnitte indiziert. {failed} Workspaces müssen wiederholt werden."
        ));
    }
    if let Some(rest) = between(text, "Indexed ", " workspaces.")
        && let Some((passages, count)) = rest.split_once(" passages across ")
    {
        return Some(format!(
            "{passages} Abschnitte in {count} Workspaces indiziert."
        ));
    }
    // Backfill diagnostics: "#<workspace> · <error>".
    if let Some((workspace, reason)) = text.split_once(" · ")
        && workspace.starts_with('#')
    {
        return Some(format!("{workspace} · {}", backend(reason, true)));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_reports_keep_user_supplied_workspace_names() {
        let reply = "Quellen umgestellt. Indexierung gestoppt für Arbeitsbereich 1. Fertige Abschnitte bleiben erhalten. Öffne jeden betroffenen Arbeitsbereich und wähle „Arbeitsbereich indexieren“.";
        assert_eq!(localize(reply, true), "Quellen umgestellt. Indexierung gestoppt für Arbeitsbereich 1. Fertige Abschnitte bleiben erhalten. Öffne jeden betroffenen Workspace und wähle „Workspace indexieren“.");
        assert_eq!(localize("Alle Quellen umgestellt. 2 Arbeitsbereiche neu indiziert.", true), "Alle Quellen umgestellt. 2 Workspaces neu indexiert.");
    }

    #[test]
    fn german_messages_replace_envelopes_and_codes() {
        for (raw, german) in [
            ("Settings saved", "Einstellungen gespeichert."),
            (
                "Invalid input: Ollama returned HTTP 500",
                "Ollama antwortete mit HTTP 500.",
            ),
            (
                "Invalid input: QUIZ: Quiz no longer exists",
                "Das Quiz existiert nicht mehr.",
            ),
            (
                "Invalid input: something new",
                "Prüfe deine Eingabe und versuche es erneut.",
            ),
            (
                "Unsupported format: Unsupported document file type; original data was not modified",
                "Nicht unterstütztes Format: Nicht unterstützter Dokumenttyp. Die Originaldaten wurden nicht geändert.",
            ),
            (
                "#2 · Database operation failed",
                "#2 · Datenbankvorgang fehlgeschlagen.",
            ),
            (
                "Indexed 4 passages across 2 workspaces.",
                "4 Abschnitte in 2 Workspaces indiziert.",
            ),
            ("Bereits auf Deutsch.", "Bereits auf Deutsch."),
        ] {
            assert_eq!(localize(raw, true), german, "{raw}");
            if !raw.starts_with("Invalid input: ") {
                assert_eq!(localize(raw, false), raw);
            }
        }
    }

    #[test]
    fn unknown_rejections_do_not_leak_provider_text_or_paths() {
        for raw in [
            "internal failure /private/path",
            "Invalid input: /private/path",
            "Invalid input: QUIZ: /private/path",
            "Ollama returned HTTP 500 /private/path",
            "Could not export transcript: /private/path",
            "unknown\n/private/path",
        ] {
            assert_ne!(backend(raw, true), backend(raw, false));
            for de in [true, false] {
                assert!(!backend(raw, de).contains("/private/path"));
            }
        }
    }

    #[test]
    fn translation_save_preserves_the_commit_and_retry_instructions() {
        let raw = "Saved as a new document; embedding failed: /private/path. Index the workspace to retry. Refresh the document list to see the saved translation.";
        for de in [true, false] {
            let display = localize(raw, de);
            assert!(!display.contains("/private"));
            assert!(display.contains(if de {
                "Dokument gespeichert"
            } else {
                "document saved"
            }));
            assert!(display.contains(if de { "Aktualisiere" } else { "Refresh" }));
        }
    }

    #[test]
    fn stable_codes_keep_parameters_and_both_locales() {
        assert_eq!(
            Code::classify("Invalid input: Ollama returned HTTP 503"),
            Code::ProviderHttp(503)
        );
        assert_eq!(
            backend("Invalid input: QUIZ: Quiz no longer exists", false),
            "Quiz no longer exists"
        );
        assert_eq!(
            backend("no_content: diagnostic", true),
            "Dieses Dokument enthält keinen indexierten Text."
        );
        assert_eq!(
            backend("no_content: diagnostic", false),
            "This document has no indexed text."
        );
        for (en, de) in FIXED {
            assert_eq!(backend(en, true), *de);
            assert_eq!(
                backend(en, false),
                en.strip_prefix("model_not_ready: ").unwrap_or(en)
            );
        }
    }
}
