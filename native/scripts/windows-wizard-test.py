"""Disposable GitHub-hosted Windows runner only. Nothing leaves the runner."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
import urllib.request
import winreg

from playwright.sync_api import sync_playwright
from pywinauto import Desktop
import package_wizard

ROOT = Path(__file__).resolve().parents[2]
WORK = Path("C:/nci")
PRODUCT = "LokLM Native Preview"
LOCAL = Path(os.environ["LOCALAPPDATA"])
NATIVE = LOCAL / PRODUCT
PROFILE = LOCAL / "com.loklm.native.preview"
ELECTRON = LOCAL / "Programs" / "LokLM"
REG = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
EXE = NATIVE / "loklm-native.exe"


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def wait_for(probe, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = probe()
        if result:
            return result
        time.sleep(0.25)
    raise TimeoutError(probe.__name__)


def registration(name):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, REG + "\\" + name) as key:
            return {k: winreg.QueryValueEx(key, k)[0] for k in ("DisplayVersion", "UninstallString")}
    except FileNotFoundError:
        return None


def package():
    desktop = ROOT / "native/desktop"
    config = json.loads((desktop / "tauri.installer.conf.json").read_bytes())
    # No private OCR, speech or CUDA payload. Only the public license and executable.
    config["bundle"]["resources"] = {}
    config["bundle"]["windows"]["nsis"].update(languages=["English"], displayLanguageSelector=False)
    overlay = WORK / "ci.conf.json"
    app = WORK / "build/release/loklm-native.exe"
    clean = WORK / "original.exe"
    shutil.copyfile(app, clean)
    current = json.loads((desktop / "tauri.conf.json").read_bytes())["version"]
    for version in ("0.0.9", current):
        config["version"] = version
        overlay.write_text(json.dumps(config))
        if version == current:
            shutil.copyfile(clean, app)
        else:
            subprocess.run(
                ["cargo", "build", "--release", "--locked", "--manifest-path", "native/Cargo.toml",
                 "-p", "loklm-native", "--no-default-features"], cwd=ROOT, check=True,
                env=dict(os.environ, CARGO_TARGET_DIR=str(WORK / "build"),
                         TAURI_CONFIG=json.dumps({"version": version})))
            assert sha(app) != sha(clean), "Older desktop must be a distinct build"
        subprocess.run(["cargo", "tauri", "bundle", "--ci", "--no-sign", "--bundles", "nsis",
                        "--config", str(overlay)], cwd=desktop, check=True,
                       env=dict(os.environ, CARGO_TARGET_DIR=str(WORK / "build")))
        payload, = list((app.parent / "bundle/nsis").glob("*-setup.exe"))
        payload.rename(WORK / f"{version}.exe")
    setup = package_wizard.wrap(WORK / f"{current}.exe", clean, clean.stat().st_size,
                                PRODUCT, WORK / "wizard", os.environ)
    return setup, current, package_wizard.installed_digest(clean)


@contextmanager
def webview(pw, exe):
    profile = WORK / f"web-{time.time_ns()}"
    args = "--disable-gpu --remote-debugging-address=127.0.0.1 --remote-debugging-port=0"
    env = dict(os.environ, WEBVIEW2_USER_DATA_FOLDER=str(profile),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=args)
    process = subprocess.Popen([str(exe)], cwd=exe.parent, env=env)
    browser = None
    try:
        def port():
            assert process.poll() is None, "Application exited early"
            try:
                return int((profile / "EBWebView/DevToolsActivePort").read_text().splitlines()[0])
            except (OSError, ValueError, IndexError):
                return None
        browser = pw.chromium.connect_over_cdp(f"http://127.0.0.1:{wait_for(port)}")
        page = wait_for(lambda: next((p for c in browser.contexts for p in c.pages), None))
        page.set_default_timeout(60000)
        yield page
    finally:
        if browser:
            browser.close()
        if process.poll() is None:
            process.kill()
        process.wait(timeout=20)


def install_electron(pw):
    # The published setup uses its normal lite tier and its own download endpoints.
    exe = WORK / "LokLM-x64.exe"
    urllib.request.urlretrieve("https://github.com/TwoD97/LokLM/releases/download/v0.7.5/LokLM-x64.exe", exe)
    assert sha(exe) == "5ca85422c1acbb3a73d9925799c4cfb9a0c76298320d5f851fccc1217b22a34a"
    with webview(pw, exe) as page:
        page.wait_for_function("() => !!window.installer?.install")
        page.evaluate("""dir => {
          window.installer.install({installDir:dir,createDesktopShortcut:true,
            createStartMenuShortcut:true,enableAutostart:false,tier:'lite',downloadCuda:false,
            enableOllamaConnector:false}).then(()=>window.result='ok',()=>window.result='failed')
        }""", str(ELECTRON))
        page.wait_for_function("() => !!window.result", timeout=1200000)
        assert page.evaluate("window.result") == "ok", "Published installation failed"
    assert registration("LokLM")["DisplayVersion"] == "0.7.5"
    assert (ELECTRON / "LokLM.exe").is_file()
    (ELECTRON / "synthetic.txt").write_text("preserve")


def electron_inventory():
    locations = [ELECTRON, LOCAL / "LokLM", Path(os.environ["APPDATA"]) / "LokLM",
                 Path.home() / "Desktop", Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu"]
    files = {path: sha(path) for directory in locations for path in directory.rglob("*")
             if path.is_file() and (directory in locations[:3] or path.name == "LokLM.lnk")}
    return registration("LokLM"), files


def install(pw, setup, current, digest, existing):
    with webview(pw, setup) as page:
        page.wait_for_selector("body.is-booted")
        assert page.evaluate("Boolean(installerState.existingInstallDir)") == existing
        page.click('[data-locale="en"]')
        page.click("#next")
        page.locator("#license-body").evaluate("e => e.scrollTop=e.scrollHeight")
        page.check("#license-accept")
        page.click("#next")
        models = page.locator("#models input")
        assert models.count() == 3
        for model in models.all():
            model.uncheck()
        page.click("#next")
        page.click("#next")
        page.click("#next")
        page.wait_for_selector('[data-page="finish"].is-active, #install-error:not([hidden])',
                               timeout=300000)
        assert page.is_hidden("#install-error"), page.inner_text("#install-error")
    assert sha(EXE) == digest
    assert registration(PRODUCT)["DisplayVersion"] == current
    assert json.loads((PROFILE / "setup.json").read_bytes())["paths"] == []


def uninstall(remove):
    assert str(NATIVE).lower() in registration(PRODUCT)["UninstallString"].lower()
    subprocess.Popen([str(NATIVE / "uninstall.exe")], cwd=WORK)
    dialog = Desktop(backend="win32").window(title_re=".*LokLM Native Preview.*", class_name="#32770")
    dialog.wait("visible enabled", timeout=60)
    def checkbox():
        return next((b for b in dialog.descendants(class_name="Button")
                     if b.is_visible() and b.style() & 15 in (2, 3)), None)
    box = wait_for(checkbox)
    if bool(box.get_check_state()) != remove:
        box.click()
    assert bool(box.get_check_state()) == remove
    dialog.child_window(control_id=1, class_name="Button").click()
    wait_for(lambda: not EXE.exists() and registration(PRODUCT) is None)
    if dialog.exists(timeout=2):
        close = dialog.child_window(control_id=1, class_name="Button")
        if close.exists(timeout=2):
            close.wait("enabled", timeout=30)
            close.click()
    wait_for(lambda: not (NATIVE / "uninstall.exe").exists())


def lifecycle():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    assert os.environ.get("INSTALL_RUNNER") == "github-hosted"
    assert os.environ["GITHUB_REF"] == "refs/heads/TwoD97/native-install-test"
    assert os.environ["GITHUB_REPOSITORY"] == "TwoD97/LokLM"
    assert not any(path.exists() for path in [NATIVE, PROFILE, ELECTRON])
    assert not registration("LokLM") and not registration(PRODUCT)
    setup, current, digest = package()
    with sync_playwright() as pw:
        # Keep native diagnostics even if the published model host is unavailable.
        legacy = None
        try:
            install_electron(pw)
            legacy = electron_inventory()
            print("Published Electron installed", flush=True)
        except Exception as error:
            print("Electron setup could not complete", type(error).__name__, flush=True)
        install(pw, setup, current, digest, False)
        with webview(pw, EXE) as page:
            page.wait_for_selector("#register-confirm")
            assert page.is_visible("#password")
        print("Fresh wizard install and first start passed", flush=True)
        marker = PROFILE / "synthetic.txt"
        marker.write_text("preserve")
        uninstall(False)
        assert marker.read_text() == "preserve"
        print("Keep data passed", flush=True)
        subprocess.run([str(WORK / "0.0.9.exe"), "/S"], check=True, timeout=300)
        assert registration(PRODUCT)["DisplayVersion"] == "0.0.9" and EXE.exists()
        assert sha(EXE) != digest
        install(pw, setup, current, digest, True)
        assert marker.read_text() == "preserve"
        print("Upgrade passed", flush=True)
        with EXE.open("ab") as stream:
            stream.write(b"synthetic-damage")
        assert sha(EXE) != digest
        install(pw, setup, current, digest, True)
        assert marker.read_text() == "preserve"
        print("Repair passed", flush=True)
        uninstall(True)
        wait_for(lambda: not PROFILE.exists())
        print("Remove data passed", flush=True)
        assert legacy is not None and legacy == electron_inventory(), "Electron isolation unverified"
        print("Electron installation, registration, data and shortcuts preserved", flush=True)


if __name__ == "__main__":
    lifecycle()

