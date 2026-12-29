"""Build the native-only, unsigned per-user setup after payload admission."""
import hashlib
import importlib.util
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]


def installed_digest(app):
    # Use the same binary marker admission as package-cuda-preview.ps1.
    spec = importlib.util.spec_from_file_location('integrity', Path(__file__).with_name('tauri-bundle-integrity.py'))
    integrity = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(integrity)
    return hashlib.sha256(integrity.nsis_bytes(app.read_bytes())).hexdigest()


def wrap(payload, app, expanded, product, stage, env):
    stage.mkdir()
    with payload.open('rb') as source:
        expected = hashlib.file_digest(source, 'sha256').hexdigest()
    build = dict(env, CARGO_TARGET_DIR=str(stage / 'target'), CARGO_BUILD_JOBS='2',
                 LOKLM_SETUP_PRODUCT=product, LOKLM_SETUP_HASH=expected,
                 LOKLM_SETUP_BYTES=str(payload.stat().st_size), LOKLM_SETUP_INSTALLED=installed_digest(app),
                 LOKLM_SETUP_EXPANDED=str(expanded + 128 * 1024**2))
    subprocess.run(['node', str(ROOT / 'native/setup/stage.mjs'), str(stage)], env=build, check=True)
    subprocess.run(['cargo', 'build', '--offline', '--locked', '--release', '-j', '2'],
                   cwd=stage, env=build, check=True)
    stub = stage / 'target/release/loklm-native-setup.exe'
    output = stage / f'{product}-Setup.exe'
    partial = output.with_suffix('.partial')
    with partial.open('xb') as out, stub.open('rb') as head, payload.open('rb') as body:
        shutil.copyfileobj(head, out)
        digest = hashlib.sha256()
        while chunk := body.read(1024 * 1024):
            digest.update(chunk)
            out.write(chunk)
        if digest.hexdigest() != expected:
            raise ValueError('The verified NSIS payload changed during packaging')
    partial.rename(output)
    return output
