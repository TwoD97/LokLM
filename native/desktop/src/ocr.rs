use loklm_core::{Error, Result, session::Ticket};
use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    process::Command,
    time::Duration,
};

const MAX_OUTPUT: u64 = 4 * 1024 * 1024;

pub fn available() -> bool {
    runtime().is_ok()
}

fn runtime() -> Result<PathBuf> {
    let path = std::env::var_os("LOKLM_NATIVE_OCR_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_exe()?.with_file_name("ocr"));
    if path.is_absolute() && path.join("tessdata").is_dir() && path.join("node_modules").is_dir() {
        return Ok(path);
    }
    Err(Error::Unsupported(
        "Offline OCR runtime is unavailable".into(),
    ))
}

pub enum Format {
    Image,
    Pdf,
    Docx,
}

pub type Page = (u32, String, Vec<String>);

pub fn extract(bytes: &[u8], format: Format, ticket: &Ticket) -> Result<Vec<Page>> {
    ticket.check()?;
    let root = runtime()?;
    let format = match format {
        Format::Image => "image",
        Format::Pdf => "pdf",
        Format::Docx => {
            loklm_documents::check_ocr_archive(bytes, ticket)?;
            "docx"
        }
    };
    let input = tempfile::NamedTempFile::new()?;
    input.as_file().write_all(bytes)?;
    let output = tempfile::NamedTempFile::new()?;
    let script = tempfile::Builder::new().suffix(".cjs").tempfile()?;
    script
        .as_file()
        .write_all(include_bytes!("ocr_worker.cjs"))?;
    let request = tempfile::NamedTempFile::new()?;
    serde_json::to_writer(
        request.as_file(),
        &serde_json::json!({
            "root": root, "input": input.path(), "output": output.path(), "format": format
        }),
    )?;
    let mut command = Command::new(root.join(if cfg!(windows) { "node.exe" } else { "node" }));
    command
        .arg(script.path())
        .arg(request.path())
        .current_dir(&root)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH");
    crate::speech::run(
        &mut command,
        "Offline OCR",
        Duration::from_secs(180),
        ticket,
        || Ok(()),
    )?;
    let mut result = Vec::new();
    File::open(output.path())?
        .take(MAX_OUTPUT + 1)
        .read_to_end(&mut result)?;
    if result.len() as u64 > MAX_OUTPUT {
        return Err(Error::Invalid("OCR text exceeds 4 MiB".into()));
    }
    let mut pages: Vec<Page> = serde_json::from_slice(&result)?;
    pages.retain(|(_, text, _)| !text.trim().is_empty());
    ticket.check()?;
    if pages.is_empty() {
        return Err(Error::Invalid("No text recognized in the document".into()));
    }
    Ok(pages)
}
