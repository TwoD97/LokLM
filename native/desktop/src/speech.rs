use loklm_core::{Error, Result, session::Ticket};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const MAX_SAMPLES: u64 = 30 * 60 * 16_000;
const LIMIT: u64 = 4 * 1024 * 1024;
const WORKER: &str = include_str!("speech_worker.cjs");

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub model: String,
    pub language: String,
    pub translate: bool,
    pub diarize: bool,
    pub speakers: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    start: f64,
    end: f64,
    text: String,
    #[serde(default)]
    speaker: Option<String>,
}

#[derive(Deserialize)]
struct Turn {
    start: f64,
    end: f64,
    speaker: usize,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Txt,
    Srt,
    Vtt,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Srt => "srt",
            Self::Vtt => "vtt",
        }
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        if self.speakers > 20
            || !matches!(
                self.language.as_str(),
                "auto"
                    | "en"
                    | "de"
                    | "fr"
                    | "es"
                    | "it"
                    | "pt"
                    | "nl"
                    | "pl"
                    | "ru"
                    | "ja"
                    | "zh"
                    | "ko"
            )
        {
            return Err(invalid("Invalid transcription language or speaker count"));
        }
        model_pin(&self.model)?;
        Ok(())
    }
}

fn model_pin(model: &str) -> Result<(&'static str, &'static str)> {
    match model {
        "tiny" => Ok((
            "ggml-tiny.bin",
            "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21",
        )),
        "base" => Ok((
            "ggml-base.bin",
            "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        )),
        "small" => Ok((
            "ggml-small.bin",
            "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        )),
        "medium" => Ok((
            "ggml-medium.bin",
            "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208",
        )),
        _ => Err(invalid("Unknown Whisper model")),
    }
}

fn runtime_root() -> Option<PathBuf> {
    std::env::var_os("LOKLM_NATIVE_SPEECH_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(|dir| dir.join("speech")))
        })
}

// Presence is sufficient for the activity panel. Decode still verifies the pin.
pub(super) fn model_present() -> Option<bool> {
    let models = runtime_root()?.join("models");
    Some(["tiny", "base", "small", "medium"].into_iter().any(|name| {
        model_pin(name).is_ok_and(|(file, _)| models.join(file).is_file())
    }))
}

fn model(root: &Path, file: &str, expected: &str, ticket: &Ticket) -> Result<PathBuf> {
    let path = root.join("models").join(file);
    let mut input =
        File::open(&path).map_err(|_| invalid(format!("Speech model is missing: {file}")))?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 128 * 1024];
    loop {
        ticket.check()?;
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    if hex::encode(digest.finalize()) != expected {
        return Err(invalid(format!("Speech model checksum differs: {file}")));
    }
    Ok(path)
}

struct OwnedChild(Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

// Native decoder and canvas allocations are outside Node's V8 heap.
// Keep the handle alive until the child exits, including cancellation.
#[cfg(windows)]
fn constrain_decoder(child: &Child, bytes: usize) -> Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_JOB_MEMORY, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    // SAFETY: unnamed job with default security, owned exactly once. Both
    // handles and the limits buffer remain valid through the synchronous calls.
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let job = OwnedHandle::from_raw_handle(handle);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_JOB_MEMORY | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        limits.JobMemoryLimit = bytes;
        if SetInformationJobObject(
            handle, JobObjectExtendedLimitInformation, std::ptr::addr_of!(limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0 || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(job)
    }
}

fn run(
    command: &mut Command,
    phase: &str,
    timeout: Duration,
    ticket: &Ticket,
    progress: impl FnMut() -> Result<()>,
) -> Result<()> {
    run_worker(command, phase, timeout, ticket, None, progress)
}

pub(crate) fn run_worker(
    command: &mut Command,
    phase: &str,
    timeout: Duration,
    ticket: &Ticket,
    decoder_limit: Option<usize>,
    mut progress: impl FnMut() -> Result<()>,
) -> Result<()> {
    ticket.check()?;
    command
        .stdin(if cfg!(windows) && decoder_limit.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = OwnedChild(
        command
            .spawn()
            .map_err(|e| invalid(format!("{phase} could not start: {e}")))?,
    );
    #[cfg(windows)]
    let _job = if let Some(bytes) = decoder_limit {
        let job = constrain_decoder(&child.0, bytes)?;
        ticket.check()?;
        child.0.stdin.take().ok_or_else(|| invalid("Missing decoder gate"))?.write_all(&[1])?;
        Some(job)
    } else {
        None
    };
    let start = Instant::now();
    loop {
        ticket.check()?;
        if let Some(status) = child.0.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(invalid(format!("{phase} failed ({status})")))
            };
        }
        if start.elapsed() >= timeout {
            return Err(invalid(format!("{phase} exceeded its time limit")));
        }
        progress()?;
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn worker<T: serde::de::DeserializeOwned>(
    root: &Path,
    dir: &Path,
    config: Value,
    ticket: &Ticket,
    progress: impl FnMut() -> Result<()>,
) -> Result<T> {
    let request = dir.join("request.json");
    let output = dir.join("result.json");
    let _ = fs::remove_file(&output);
    fs::write(&request, serde_json::to_vec(&config)?)?;
    let executable = root.join(if cfg!(windows) { "node.exe" } else { "node" });
    let mut command = Command::new(executable);
    command
        .arg("-e")
        .arg(WORKER)
        .arg(request)
        .current_dir(root)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env("GGML_VK_VISIBLE_DEVICES", " ")
        .env("CUDA_VISIBLE_DEVICES", "-1");
    run(
        &mut command,
        "Speech worker",
        Duration::from_secs(900),
        ticket,
        progress,
    )?;
    let mut bytes = Vec::new();
    File::open(output)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(invalid("Speech result exceeds 4 MiB"));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn align(segments: &mut [Segment], turns: &[Turn], ticket: &Ticket) -> Result<()> {
    for segment in segments {
        ticket.check()?;
        let mut best = None;
        let mut score = -1.;
        let mut distance = f64::INFINITY;
        for turn in turns.iter().filter(|turn| {
            turn.start.is_finite()
                && turn.end.is_finite()
                && turn.end >= turn.start
                && turn.speaker < 1000
        }) {
            let overlap = (segment.end.min(turn.end) - segment.start.max(turn.start)).max(0.);
            let offset = ((segment.start + segment.end - turn.start - turn.end) / 2.).abs();
            if overlap > score || overlap == 0. && score == 0. && offset < distance {
                best = Some(turn.speaker);
                score = overlap;
                distance = offset;
            }
        }
        segment.speaker = best.map(|id| format!("Speaker {}", id + 1));
    }
    Ok(())
}

fn validate_input_size(bytes: u64) -> Result<()> {
    if bytes == 0 || bytes > 512 * 1024 * 1024 {
        return Err(invalid("Select a non-empty audio or video file of up to 512 MiB"));
    }
    Ok(())
}

fn validate_input(input: &Path) -> Result<()> {
    let metadata = fs::metadata(input)?;
    if !metadata.is_file() {
        return Err(invalid("Select a regular audio or video file"));
    }
    validate_input_size(metadata.len())
}

fn decode(ffmpeg: &Path, input: &Path, pcm: &Path, ticket: &Ticket) -> Result<()> {
    let mut command = Command::new(ffmpeg);
    #[cfg(test)]
    command.args(["-threads", "1", "-filter_threads", "1", "-hwaccel", "none"]);
    command
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-format_whitelist",
            "wav,mp3,mov,ogg,flac,matroska,aac,aiff,w64,asf,caf,amr,avi",
            "-i",
        ])
        .arg(input)
        .args([
            "-vn", "-sn", "-dn", "-map", "0:a:0", "-ac", "1", "-ar", "16000", "-t", "1801", "-f",
            "f32le",
        ])
        .arg(pcm);
    run(
        &mut command,
        "Audio decoder",
        Duration::from_secs(120),
        ticket,
        || Ok(()),
    )?;
    let bytes = fs::metadata(pcm)?.len();
    if bytes == 0 || bytes % 4 != 0 || bytes > MAX_SAMPLES * 4 {
        return Err(invalid("Select audio with a duration greater than zero and at most 30 minutes"));
    }
    Ok(())
}

pub fn transcribe(
    input: &Path,
    options: Options,
    ticket: &Ticket,
    mut notify: impl FnMut(&str, u8, Option<Value>) -> Result<()>,
) -> Result<Value> {
    options.validate()?;
    ticket.check()?;
    validate_input(input)?;
    let root = runtime_root()
        .ok_or_else(|| invalid("Speech runtime directory is unavailable"))?;
    let root = fs::canonicalize(root)
        .map_err(|_| invalid("Install the LokLM speech runtime next to the executable"))?;
    let (name, pin) = model_pin(&options.model)?;
    let whisper = model(&root, name, pin, ticket)?;
    let scratch = tempfile::Builder::new().prefix("loklm-speech-").tempdir()?;
    let pcm = scratch.path().join("samples.f32");
    let output = scratch.path().join("result.json");
    let tick = scratch.path().join("progress");
    let ffmpeg = root.join(if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    });
    notify("decoding", 0, None)?;
    decode(&ffmpeg, input, &pcm, ticket)?;
    let threads = std::thread::available_parallelism().map_or(1, |value| value.get().min(4));
    let mut progress = 0;
    notify("transcribing", 0, None)?;
    let mut segments: Vec<Segment> = worker(
        &root,
        scratch.path(),
        json!({
            "root":root,"audio":pcm,"output":output,"progress":tick,"model":whisper,"language":options.language,"translate":options.translate,"threads":threads
        }),
        ticket,
        || {
            if let Ok(value) = fs::read_to_string(&tick)
                && let Ok(value) = value.trim().parse::<u8>()
                && value > progress
            {
                progress = value.min(100);
                notify("transcribing", progress, None)?;
            }
            Ok(())
        },
    )?;
    let mut warning = None;
    if options.diarize && !segments.is_empty() {
        notify("diarizing", 0, Some(json!({
            "segments": segments, "text": render(&segments, Format::Txt)?,
        })))?;
        let result = (|| {
            let segmentation = model(
                &root,
                "diarize-segmentation.onnx",
                "220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079",
                ticket,
            )?;
            let embedding = model(
                &root,
                "diarize-embedding.onnx",
                "1a331345f04805badbb495c775a6ddffcdd1a732567d5ec8b3d5749e3c7a5e4b",
                ticket,
            )?;
            let turns: Vec<Turn> = worker(
                &root,
                scratch.path(),
                json!({
                    "root":root,"audio":pcm,"output":output,"diarize":true,"segmentation":segmentation,"embedding":embedding,"threads":threads,"speakers":options.speakers
                }),
                ticket,
                || Ok(()),
            )?;
            align(&mut segments, &turns, ticket)
        })();
        if let Err(error) = result {
            ticket.check()?;
            warning = Some(error.to_string());
        }
    }
    let text = render(&segments, Format::Txt)?;
    ticket.check()?;
    Ok(json!({"segments":segments,"text":text,"warning":warning}))
}

fn clock(seconds: f64, separator: char) -> String {
    let millis = (seconds * 1000.).round() as u64;
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        millis / 3_600_000,
        millis / 60_000 % 60,
        millis / 1000 % 60,
        millis % 1000
    )
}

pub fn render(segments: &[Segment], format: Format) -> Result<String> {
    if segments.len() > 20_000 {
        return Err(invalid("Too many transcript segments"));
    }
    let mut out = String::new();
    if matches!(format, Format::Vtt) {
        out.push_str("WEBVTT\n\n");
    }
    for (index, segment) in segments.iter().enumerate() {
        if !segment.start.is_finite()
            || !segment.end.is_finite()
            || segment.start < 0.
            || segment.end < segment.start
            || segment.end > 1805.
            || segment.text.contains('\0')
            || segment
                .speaker
                .as_ref()
                .is_some_and(|speaker| speaker.len() > 80 || speaker.contains(['\n', '\r', '\0']))
        {
            return Err(invalid("Invalid transcript segment"));
        }
        if index > 0 {
            out.push('\n');
        }
        if !matches!(format, Format::Txt) {
            let separator = if matches!(format, Format::Srt) {
                ','
            } else {
                '.'
            };
            if matches!(format, Format::Srt) {
                out.push_str(&format!("{}\n", index + 1));
            }
            out.push_str(&format!(
                "{} --> {}\n",
                clock(segment.start, separator),
                clock(segment.end, separator)
            ));
        }
        if let Some(label) = &segment.speaker {
            out.push_str(label);
            out.push_str(": ");
        }
        out.push_str(&segment.text);
        if matches!(format, Format::Srt)
            || matches!(format, Format::Vtt) && index + 1 < segments.len()
        {
            out.push('\n');
        }
        if out.len() as u64 > LIMIT {
            return Err(invalid("Transcript exceeds 4 MiB"));
        }
    }
    Ok(out)
}

pub fn export(path: &Path, format: Format, segments: &[Segment], ticket: &Ticket) -> Result<()> {
    let text = render(segments, format)?;
    let parent = path
        .parent()
        .ok_or_else(|| invalid("Export folder is unavailable"))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    ticket.check()?;
    file.persist_noclobber(path)
        .map_err(|error| invalid(format!("Could not export transcript: {}", error.error)))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_export_matches_original_and_never_clobbers_or_publishes_after_stop() {
        let segments = [
            Segment { start: 0.1, end: 59.9999, text: "Übung".into(), speaker: Some("Ada".into()) },
            Segment { start: 60., end: 62.003, text: "two".into(), speaker: None },
        ];
        let sessions = loklm_core::session::Sessions::default();
        sessions.publish(0).unwrap();
        let ticket = sessions.ticket().unwrap();
        let dir = tempfile::tempdir().unwrap();
        for (format, expected) in [
            (Format::Txt, "Ada: Übung\ntwo"),
            (Format::Srt, "1\n00:00:00,100 --> 00:01:00,000\nAda: Übung\n\n2\n00:01:00,000 --> 00:01:02,003\ntwo\n"),
            (Format::Vtt, "WEBVTT\n\n00:00:00.100 --> 00:01:00.000\nAda: Übung\n\n00:01:00.000 --> 00:01:02.003\ntwo"),
        ] {
            let path = dir.path().join(format!("Übung.{}", format.extension()));
            export(&path, format, &segments, &ticket).unwrap();
            assert!(export(&path, format, &[], &ticket).is_err());
            assert_eq!(fs::read_to_string(path).unwrap(), expected);
        }
        ticket.cancel();
        let path = dir.path().join("cancelled.txt");
        assert!(matches!(export(&path, Format::Txt, &segments, &ticket), Err(Error::Revoked)));
        assert!(!path.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
    }

    #[test]
    #[ignore = "Requires absolute LOKLM_TEST_FFMPEG and LOKLM_TEST_TONE paths"]
    fn media_decode_synthetic_tone() {
        let decoder = PathBuf::from(std::env::var_os("LOKLM_TEST_FFMPEG").unwrap());
        let source = PathBuf::from(std::env::var_os("LOKLM_TEST_TONE").unwrap());
        assert!(decoder.is_absolute() && decoder.is_file());
        assert!(source.is_absolute() && fs::metadata(&source).unwrap().len() == 16044);
        let wav = fs::read(source).unwrap();
        // Only the half-second synthetic tone from native-private-os-flows.mjs.
        assert_eq!(
            hex::encode(Sha256::digest(&wav)),
            "a4a6463b5361a3fc271727381dea4d46f282f3f9763d012537da8b80ca3d6189"
        );
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("Übung 01.WAV");
        let output = dir.path().join("samples.f32");
        fs::write(&input, &wav).unwrap();
        let sessions = loklm_core::session::Sessions::default();
        sessions.publish(0).unwrap();
        let ticket = sessions.ticket().unwrap();
        decode(&decoder, &input, &output, &ticket).unwrap();
        let pcm = fs::read(&output).unwrap();
        assert_eq!(pcm.len(), 8000 * 4);
        for (frame, sample) in pcm.chunks_exact(4).zip(wav[44..].chunks_exact(2)) {
            let actual = f32::from_le_bytes(frame.try_into().unwrap());
            let expected = f32::from(i16::from_le_bytes(sample.try_into().unwrap())) / 32768.0;
            assert!((actual - expected).abs() < 1e-6);
        }
        fs::write(&input, b"invalid RIFF fixture").unwrap();
        let bad = dir.path().join("bad.f32");
        let error = decode(&decoder, &input, &bad, &ticket).unwrap_err();
        assert!(error.to_string().contains("Audio decoder failed"));
        ticket.cancel();
        let cancelled = dir.path().join("cancelled.f32");
        assert!(matches!(decode(&decoder, &input, &cancelled, &ticket), Err(Error::Revoked)));
        assert!(!cancelled.exists());
    }

    #[test]
    fn media_input_checks_size_before_runtime_lookup() {
        let limit = 512 * 1024 * 1024;
        assert!(validate_input_size(limit).is_ok());
        assert!(validate_input_size(limit + 1).is_err());
        let root = tempfile::tempdir().unwrap();
        let clip = root.path().join("clip.wav");
        assert!(validate_input(root.path()).is_err());
        assert!(validate_input(&clip).is_err());
        fs::write(&clip, []).unwrap();
        assert!(validate_input(&clip).is_err());
        fs::write(&clip, b"fixture").unwrap();
        validate_input(&clip).unwrap();
    }
}
