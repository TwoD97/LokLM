"""Select the measured Rust compiler without changing global rustup defaults."""
from pathlib import Path
import subprocess

VERSION = '1.95.0-x86_64-pc-windows-msvc'
COMMIT = '59807616e1fa2540724bfbac14d7976d7e4a3860'
BIN = Path('C:/Users/2D-Base/.rustup/toolchains') / VERSION / 'bin'


def configure(env):
    for name in ('cargo.exe', 'rustc.exe', 'rustdoc.exe', 'cargo-clippy.exe', 'clippy-driver.exe'):
        if not (BIN/name).is_file():
            raise RuntimeError('Required pinned tool missing: ' + str(BIN/name))
    version = subprocess.check_output([str(BIN/'rustc.exe'), '-Vv'], text=True, timeout=15,
                                      creationflags=subprocess.CREATE_NO_WINDOW)
    if 'commit-hash: '+COMMIT not in version or 'release: 1.95.0' not in version:
        raise RuntimeError('Compiler identity mismatch')
    env.update(RUSTUP_TOOLCHAIN=VERSION, RUSTC=str(BIN/'rustc.exe'), RUSTDOC=str(BIN/'rustdoc.exe'),
               PATH=str(BIN)+';'+env.get('PATH',''))
    return {'version': VERSION, 'rustc_verbose': version, 'cargo': str(BIN/'cargo.exe')}
