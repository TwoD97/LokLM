"""Resume the pinned CUDA compiler only after UI work releases memory/CPU.

No model operation. Reuses the reviewed Windows Job supervisor and genuine
Candle/quant caches; never invents a checkpoint for the incomplete core batch.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ADAPTER = Path(__file__).resolve().parents[1]
PREVIOUS = (Path(os.environ.get('LOCALAPPDATA') or Path.home() / 'AppData' / 'Local') / 'LokLM-build-cache'
            / 'mistral-fb4cdc3-sm120a' / 'sdk-compile-20261121-continuation2-plan')
PINS = {
    'supervise-2700s-proposal.py': 'c521bb27d36c2d66ce1ab3e80b6b1df48e18ded3b37165e83b56a399430d9115',
    'timing_telemetry.py': '25a49843a21bbacae743d211a5f3d5a65ace73c54b16dbff8ca156f4833878d1',
    'completed-cache-identity.json': 'fd90b7237cb621809a8fe9b7f9d988efbb56be57a221342b0c9e79c060d0ad28',
    'native-stage-progress.json': 'afb018b69ee46600225923d7e3446790bd0146f512cf4070a95311b10c498476',
}
RUST_VERSION = '1.95.0-x86_64-pc-windows-msvc'
RUST_COMMIT = '59807616e1fa2540724bfbac14d7976d7e4a3860'


def pin_compiler():
    # Match the retained target's measured compiler. Never follow moving stable
    # or ask rustup to install/update a toolchain while resuming native caches.
    rustc = subprocess.check_output(
        ['rustup', 'which', '--toolchain', RUST_VERSION, 'rustc'],
        text=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW,
    )
    binary = Path(rustc.strip()).parent
    for name in ('cargo.exe', 'rustc.exe', 'rustdoc.exe'):
        if not (binary / name).is_file():
            raise RuntimeError('Pinned compiler missing: ' + str(binary / name))
    version = subprocess.check_output([str(binary / 'rustc.exe'), '-Vv'], text=True, timeout=15,
                                      creationflags=subprocess.CREATE_NO_WINDOW)
    if 'commit-hash: ' + RUST_COMMIT not in version or 'release: 1.95.0' not in version:
        raise RuntimeError('Pinned compiler identity mismatch')
    os.environ.update(RUSTUP_TOOLCHAIN=RUST_VERSION, RUSTC=str(binary / 'rustc.exe'),
                      RUSTDOC=str(binary / 'rustdoc.exe'),
                      PATH=str(binary) + ';' + os.environ.get('PATH', ''))
    return {'version': RUST_VERSION, 'rustc_verbose': version, 'cargo': str(binary / 'cargo.exe')}


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def load_supervisor():
    if not PREVIOUS.is_dir():
        raise RuntimeError(f'Retained continuation cache missing at {PREVIOUS}; '
                           'use build_cuda_smoke.ps1 for a fresh runtime target')
    for name, expected in PINS.items():
        if digest(PREVIOUS / name) != expected:
            raise RuntimeError('Retained compiler evidence changed: ' + name)
    sys.path.insert(0, str(PREVIOUS))
    spec = importlib.util.spec_from_file_location('retained_sdk_supervisor', PREVIOUS / 'supervise-2700s-proposal.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def verify_quant():
    batch = json.loads((PREVIOUS / 'native-stage-progress.json').read_text())['batches']['mistralrs-quant']
    for row in batch['objects'] + batch['archives'] + batch['caches']:
        path = Path(row['path'])
        if digest(path) != row['sha256']:
            raise RuntimeError('Completed quant artifact changed: ' + str(path))
        if 'bytes' in row and path.stat().st_size != row['bytes']:
            raise RuntimeError('Completed quant artifact size changed')
    records = [r for cache in batch['caches'] for r in cache['records']]
    if len(records) != 61:
        raise RuntimeError('Expected exactly 61 completed quant kernels')
    for row in records:
        if digest(Path(row['source_path'])) != row['source_sha256']:
            raise RuntimeError('Quant source changed')
        if digest(Path(row['record']['object_path'])) != row['object_sha256']:
            raise RuntimeError('Quant object changed')
    return {'kernels': 61, 'archives': batch['archives']}


def identity():
    def git(*args):
        return subprocess.check_output(['git', '--no-optional-locks', *args], cwd=ADAPTER, timeout=15, text=True).strip()
    return {'head': git('rev-parse', 'HEAD'), 'worktree': git('status', '--porcelain', '--untracked-files=all')}


def ready(free_bytes, released, compiler_busy, admission_gib=12):
    if admission_gib not in (10, 12):
        raise ValueError('Only reviewed 10/12 GiB admission profiles are supported')
    return released and compiler_busy is False and free_bytes >= admission_gib * 1024**3


def compiler_busy():
    command = "@(Get-Process cargo,rustc,nvcc,cicc,cl,cmake,MSBuild -ErrorAction SilentlyContinue).Count"
    result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', command],
                            capture_output=True, text=True, timeout=15, check=True,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    return int(result.stdout.strip()) != 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--release-file', type=Path)
    parser.add_argument('--verify-only', action='store_true')
    parser.add_argument('--admission-free-gib', type=int, choices=(10, 12), default=12)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir(parents=True)  # Never reuse evidence or an existing queue.
    state = {'state': 'verifying', 'compiler_limit_seconds': 5400, 'queue_limit_seconds': 43200,
             'admission_free_gib': args.admission_free_gib, 'stop_free_gib': 6, 'model_execution': False}
    def save():
        state['updated_utc'] = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        temporary = output / 'queue.tmp'
        temporary.write_text(json.dumps(state, indent=2) + '\n')
        temporary.replace(output / 'queue.json')
    try:
        state['toolchain'] = pin_compiler()
        supervisor = load_supervisor()
        state['source'] = identity()
        state['pinned_sources'] = supervisor.verify()
        state['candle_cache'] = supervisor.verify_partial_target()
        state['quant_cache'] = verify_quant()
        if args.verify_only:
            state['state'] = 'verified_without_compiler'
            save()
            return 0
        if not args.release_file or state['source']['worktree']:
            raise RuntimeError('Require a UI release file and a clean source checkpoint')
        started = time.monotonic()
        stable_since = None
        state['state'] = 'waiting_for_ui_release_and_memory'
        save()
        while True:
            if (output / 'cancel').exists():
                raise RuntimeError('Queue cancelled before compiler launch')
            if time.monotonic() - started >= 43200:
                raise TimeoutError('12-hour queue expired without starting compiler')
            free = supervisor.memory()
            released = args.release_file.is_file()
            busy = compiler_busy() if released and free >= args.admission_free_gib * 1024**3 else None
            state.update(free_bytes=free, ui_released=released, compiler_busy=busy)
            if ready(free, released, busy, args.admission_free_gib):
                stable_since = stable_since or time.monotonic()
                if time.monotonic() - stable_since >= 30:
                    break
            else:
                stable_since = None
            save()
            time.sleep(5)
        if identity() != state['source']:
            raise RuntimeError('Source changed while waiting; no compiler launched')
        state['quant_cache_at_launch'] = verify_quant()
        state['state'] = 'compiler_running'
        save()
        (output / 'completed-cache-identity.json').write_bytes((PREVIOUS / 'completed-cache-identity.json').read_bytes())
        supervisor.HERE = output
        supervisor.LIMIT = 5400
        supervisor.FLOOR = 6 * 1024**3
        sys.argv = [sys.argv[0], '--authorized-continuation']
        code = supervisor.main()  # Supervised child tree; no detach or silent retry.
        state.update(state='compiler_passed' if code == 0 else 'compiler_failed', exit_code=code)
        save()
        return code
    except BaseException as exc:
        state.update(state='failed', error=str(exc))
        save()
        raise


if __name__ == '__main__':
    raise SystemExit(main())
