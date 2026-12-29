#![windows_subsystem = "windows"]
mod models;

use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Seek, SeekFrom},
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path, PathBuf, Prefix},
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const NAME: &str = match option_env!("LOKLM_SETUP_PRODUCT") {
    Some(name) => name,
    None => "LokLM Native Preview",
};
const HASH: Option<&str> = option_env!("LOKLM_SETUP_HASH");
static CANCEL: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static COMMITTING: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);

fn check() -> Result<()> {
    if CANCEL.load(Ordering::Acquire) {
        Err("cancelled".into())
    } else {
        Ok(())
    }
}

fn local(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        && !path.components().any(|c| matches!(c, Component::ParentDir))
        && path
            .ancestors()
            .filter(|p| p.is_absolute())
            .all(|p| fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x400 == 0))
}
fn free(path: &Path) -> Result<u64> {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    if unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut bytes,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err("disk".into());
    }
    Ok(bytes)
}
fn base(app: &tauri::AppHandle) -> Result<PathBuf> {
    Ok(app.path().local_data_dir()?)
}
fn exe(app: &tauri::AppHandle) -> Result<PathBuf> {
    Ok(base(app)?.join(NAME).join("loklm-native.exe"))
}

#[tauri::command]
fn get_state(app: tauri::AppHandle) -> std::result::Result<Value, String> {
    let path = exe(&app).map_err(|e| e.to_string())?;
    let dir = path.parent().unwrap();
    Ok(
        json!({"payloadReady":HASH.is_some(),"defaultInstallDir":dir,"existingInstallDir":path.exists().then_some(dir)}),
    )
}
#[tauri::command]
fn get_license() -> &'static str {
    include_str!("../LICENSE")
}
#[tauri::command]
async fn choose_dir(app: tauri::AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .blocking_pick_folder()?
        .into_path()
        .ok()
        .filter(|p| local(p))
}
#[tauri::command]
fn storage_settings() -> std::result::Result<(), String> {
    std::process::Command::new("explorer.exe").arg("ms-settings:storagesense")
        .spawn().map(|_| ()).map_err(|_| "failed".into())
}
#[tauri::command]
fn cancel() {
    if !COMMITTING.load(Ordering::Acquire) {
        CANCEL.store(true, Ordering::Release)
    }
}
#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    if !RUNNING.load(Ordering::Acquire) {
        app.exit(0)
    }
}
#[tauri::command]
fn minimize_window(window: tauri::Window) {
    let _ = window.minimize();
}
#[tauri::command]
fn launch(app: tauri::AppHandle) -> std::result::Result<(), String> {
    let path = exe(&app).map_err(|e| e.to_string())?;
    if !local(&path) || !INSTALLED.load(Ordering::Acquire) {
        return Err("failed".into());
    }
    std::process::Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct Options {
    folder: String,
    selected: [bool; 3],
    shortcuts: bool,
    language: String,
}

fn payload_args(dir: &Path, shortcuts: bool) -> Vec<&'static str> {
    let mut args = vec!["/S"];
    if !shortcuts {
        args.push("/NS");
    }
    if dir.join("uninstall.exe").exists() {
        args.push("/UPDATE");
    }
    args
}

#[test]
fn fresh_repair_and_upgrade_are_per_user_and_preserve_data() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(payload_args(d.path(), true), ["/S"]);
    assert_eq!(payload_args(d.path(), false), ["/S", "/NS"]);
    fs::write(d.path().join("uninstall.exe"), b"synthetic").unwrap();
    for version in ["previous", "same"] {
        fs::write(d.path().join("loklm-native.exe"), version).unwrap();
        assert_eq!(payload_args(d.path(), true), ["/S", "/UPDATE"]);
    }
}

fn apply(app: &tauri::AppHandle, opts: Options) -> Result<Value> {
    let hash = HASH.ok_or("payload")?;
    let size = option_env!("LOKLM_SETUP_BYTES")
        .ok_or("payload")?
        .parse::<u64>()?;
    let expanded = option_env!("LOKLM_SETUP_EXPANDED")
        .ok_or("payload")?
        .parse::<u64>()?;
    let path = exe(app)?;
    let dir = path.parent().unwrap();
    if dir.exists() && !local(dir) {
        return Err("failed".into());
    }
    let data = base(app)?.join("com.loklm.native.preview");
    let cache = data.join("models");
    fs::create_dir_all(&cache)?;
    if !local(&cache) {
        return Err("failed".into());
    }
    // Prevent two wizard copies from sharing a partial or racing NSIS.
    let lock = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(data.join("setup.lock"))?;
    lock.try_lock()?;
    let stage = tempfile::tempdir_in(&data)?;
    let payload = stage.path().join("payload.exe");
    models::space(free(&data)?, size + expanded)?;
    let mut source = std::env::current_exe().and_then(File::open)?;
    source.seek(SeekFrom::End(-i64::try_from(size)?))?;
    std::io::copy(&mut source, &mut File::create(&payload)?)?;
    if !models::verify(&payload, size, hash)? {
        return Err("payload".into());
    }
    let mut dirs = vec![
        cache.clone(),
        std::env::current_exe()?.parent().unwrap().join("models"),
    ];
    let receipt = data.join("setup.json");
    if let Ok(saved) = fs::read(&receipt).and_then(|b| Ok(serde_json::from_slice::<Value>(&b)?))
        && let Some(paths) = saved["paths"].as_array()
    {
        dirs.extend(
            paths
                .iter()
                .filter_map(|p| Some(Path::new(p.as_str()?).parent()?.to_owned())),
        );
    }
    if !opts.folder.is_empty() {
        dirs.insert(0, opts.folder.into())
    }
    dirs.retain(|d| local(d));
    let progress = |step: &str, percent: u64, bytes: u64, total: u64| {
        let _ = app.emit("installer:progress", json!({"step":step,"percent":percent,"bytes":bytes,"total":total}));
    };
    let paths = models::prepare(
        opts.selected,
        &dirs,
        &cache,
        free(&data)?,
        expanded,
        progress,
    )?;
    // Stop accepting cancellation before Windows starts modifying the installation.
    COMMITTING.store(true, Ordering::Release);
    check()?;
    if path.exists() {
        // An open Windows executable cannot be opened for writing. Do not let
        // silent NSIS shut down a running native session.
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .map_err(|_| "running")?;
    }
    progress("copying-files", 90, 0, 0);
    let mut cmd = std::process::Command::new(payload);
    cmd.args(payload_args(dir, opts.shortcuts));
    // NSIS requires /D last, without quotes, including when the path contains spaces.
    use std::os::windows::process::CommandExt;
    if !cmd
        .raw_arg(format!("/D={}", dir.display()))
        .status()?
        .success()
        || !local(&path)
    {
        return Err("failed".into());
    }
    let installed = option_env!("LOKLM_SETUP_INSTALLED").ok_or("payload")?;
    if !models::verify(&path, path.metadata()?.len(), installed)? {
        return Err("payload".into());
    }
    let mut temp = tempfile::NamedTempFile::new_in(&data)?;
    serde_json::to_writer(
        &mut temp,
        &json!({"version":1,"paths":paths,"language":opts.language}),
    )?;
    temp.as_file().sync_all()?;
    temp.persist(&receipt)?;
    INSTALLED.store(true, Ordering::Release);
    progress("done", 100, 0, 0);
    Ok(json!({"appExePath":path,"installDir":dir}))
}
#[tauri::command]
async fn install(app: tauri::AppHandle, options: Options) -> std::result::Result<Value, String> {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return Err("failed".into());
    }
    CANCEL.store(false, Ordering::Release);
    COMMITTING.store(false, Ordering::Release);
    let result = tauri::async_runtime::spawn_blocking(move || {
        apply(&app, options).map_err(|e| e.to_string())
    })
    .await;
    RUNNING.store(false, Ordering::Release);
    result.map_err(|_| "failed")?
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|_, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && RUNNING.load(Ordering::Acquire)
            {
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_license,
            choose_dir,
            storage_settings,
            cancel,
            close_app,
            minimize_window,
            launch,
            install
        ])
        .run(tauri::generate_context!())
        .expect("native wizard");
}
