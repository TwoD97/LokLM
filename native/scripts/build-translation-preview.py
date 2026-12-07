"""Bounded Translation core/native/UI tests and normal CUDA build; no model execution."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from pinned_rust import configure as pinned_rust

ROOT = Path(__file__).resolve().parents[2]
HELPERS = ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'
sys.path.insert(0, str(HELPERS))
from job_api import C, EXTENDED, active, checked, k, memory, n


def sha(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir()
    previous = ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/normal-build/supervise.py'
    spec = importlib.util.spec_from_file_location('previous_native_build', previous)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    env = os.environ.copy()
    env.update(module.configuration())
    toolchain = pinned_rust(env)
    module.CARGO = Path(toolchain['cargo'])
    module.ARGV[0] = toolchain['cargo']
    env['CARGO_BUILD_JOBS'] = '1'
    env['RUST_TEST_THREADS'] = '1'
    env['CMAKE_BUILD_PARALLEL_LEVEL'] = '1'
    env['PATH'] = 'C:/Users/2D-Base/AppData/Local/trunkrs/trunk/cache/wasm-bindgen-0.2.130;' + env['PATH']
    env['NO_COLOR'] = 'true'
    report = {'state': 'preflight', 'phases': [], 'model_execution': False, 'toolchain': toolchain, 'source_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(), 'features': ['gpu-cuda'], 'normal_executable': True, 'cuda_architectures': env.get('CMAKE_CUDA_ARCHITECTURES')}
    tracked = subprocess.check_output(['git', 'ls-files', 'native'], cwd=ROOT, text=True).splitlines()
    source_paths = [ROOT/p for p in tracked if (ROOT/p).is_file()]
    source_paths += sorted((ROOT/'src/renderer/src').rglob('*.css'))
    before = {str(p.relative_to(ROOT)): sha(p) for p in source_paths}
    report['source_sha256'] = before
    old_exe = Path('E:/LokLM-Releases/Windows-CUDA-Preview-20261129/loklm-native.exe')
    old_sha = sha(old_exe)
    if (ROOT / 'native/dist').exists():
        shutil.copytree(ROOT / 'native/dist', output / 'previous-dist')
    job = k.CreateJobObjectW(None, None)
    checked(job)
    child = None
    started = time.monotonic()
    try:
        if memory() < 6 * 1024**3:
            raise RuntimeError('Need 6 GiB free RAM before frontend/native rebuild')
        limits = EXTENDED()
        limits.basic.flags = 0x2000 | 0x10
        limits.basic.affinity = 3
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        frontend_env = dict(env, CARGO_TARGET_DIR=str(ROOT / 'native/target'))
        cargo = str(module.CARGO)
        common = ['--offline', '--locked', '--manifest-path', 'native/Cargo.toml', '--target', 'x86_64-pc-windows-msvc', '--release', '-j', '1']
        phases = [
            ('core-translation-storage', [cargo, 'test', *common, '-p', 'loklm-core', '--test', 'organizer', '--test', 'settings', '--test', 'writing', '--test', 'language', '--test', 'translation', '--test', 'translation_documents', '--test', 'versioned_imports', '--test', 'document_revisions', '--test', 'scoped_retrieval'], ROOT, env),
            ('core-clippy', [cargo, 'clippy', *common, '-p', 'loklm-core', '--test', 'organizer', '--test', 'settings', '--test', 'writing', '--test', 'language', '--test', 'translation', '--test', 'translation_documents', '--test', 'versioned_imports', '--test', 'document_revisions', '--test', 'scoped_retrieval', '--', '-D', 'warnings'], ROOT, env),
            # The frontend bundle must exist before any desktop target compiles:
            # tauri::generate_context! refuses a missing frontendDist at compile
            # time, so the UI check and trunk bundle precede the desktop tests.
            ('ui-clippy', [cargo, 'clippy', '--offline', '--locked', '-p', 'loklm-ui', '--all-targets', '--target', 'wasm32-unknown-unknown', '-j', '1', '--', '-D', 'warnings'], ROOT/'native', frontend_env),
            ('wasm', [shutil.which('trunk'), 'build', '--release', '--offline', '--locked'], ROOT / 'native', frontend_env),
            ('seed-conversation', [cargo, 'build', *common, '-p', 'loklm-core', '--example', 'seed_translation_conversation'], ROOT, env),
            # Keep the application roots/host dependency features selected. A
            # standalone inference root selects a different bindgen/walkdir
            # graph and needlessly rebuilds the same CUDA backend from scratch.
            ('inference-desktop-tests', [cargo, 'test', *common, '-p', 'loklm-native', '-p', 'loklm-inference', '--lib', '--bin', 'loklm-native', '--no-default-features', '--features', 'loklm-native/gpu-cuda'], ROOT, env),
            ('inference-desktop-clippy', [cargo, 'clippy', *common, '-p', 'loklm-native', '-p', 'loklm-inference', '--lib', '--bin', 'loklm-native', '--no-default-features', '--features', 'loklm-native/gpu-cuda', '--', '-D', 'warnings'], ROOT, env),
            ('desktop-clippy', [cargo, 'clippy', *module.ARGV[2:-1], '1', '--', '-D', 'warnings'], ROOT, env),
            ('native', module.ARGV[:-1] + ['1'], ROOT, env),
        ]
        for name, command, cwd, phase_env in phases:
            phase_start = time.monotonic()
            if name in ('desktop-clippy', 'native'):
                # Cargo does not notice a changed frontend bundle on its own:
                # tauri::generate_context! embeds native/dist only when the
                # desktop crate recompiles. Touching the root keeps a UI-only
                # change from shipping a stale bundle inside a fresh executable.
                (ROOT / 'native/desktop/src/main.rs').touch()
            with (output / f'{name}.log').open('wb') as log:
                child = subprocess.Popen(command, cwd=cwd, env=phase_env, stdout=log, stderr=subprocess.STDOUT,
                                         creationflags=0x4 | 0x08000000)
                try:
                    checked(k.AssignProcessToJobObject(job, int(child._handle)))
                    if n.NtResumeProcess(int(child._handle)) != 0:
                        raise RuntimeError('Cannot resume owned build')
                except BaseException:
                    child.kill()
                    child.wait(timeout=10)
                    raise
                while child.poll() is None:
                    if (output / 'cancel').exists():
                        raise RuntimeError('Coordinator cancelled this attempt; partial logs/cache retained')
                    if time.monotonic() - started > 2400:
                        raise TimeoutError('40-minute tests/build limit')
                    if memory() < 5 * 1024**3:
                        raise RuntimeError('5 GiB free RAM stop floor reached')
                    time.sleep(.25)
            report['phases'].append({'name': name, 'argv': command, 'exit_code': child.returncode,
                                     'elapsed_seconds': round(time.monotonic() - phase_start, 3)})
            if child.returncode:
                raise RuntimeError(f'{name} failed; inspect retained log')
        release = module.TARGET / 'x86_64-pc-windows-msvc/release'
        built = release / 'loklm-native.exe'
        shutil.copyfile(built, output / 'loklm-native.exe')
        report['executable'] = {'path': str(output / 'loklm-native.exe'), 'sha256': sha(built), 'bytes': built.stat().st_size}
        seeder = output / 'seed-translation-conversation.exe'
        shutil.copyfile(release / 'examples/seed_translation_conversation.exe', seeder)
        report['seeder'] = {'path': str(seeder), 'sha256': sha(seeder), 'bytes': seeder.stat().st_size}
        report['dist_sha256'] = {p.name: sha(p) for p in (ROOT / 'native/dist').iterdir() if p.is_file()}
        report['state'] = 'passed'
    except BaseException as exc:
        report.update(state='failed', error=str(exc))
    finally:
        checked(k.TerminateJobObject(job, 126))
        if child is not None:
            child.wait(timeout=20)
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        report['owned_processes_after_cleanup'] = active(job)
        checked(k.CloseHandle(job))
        report['source_unchanged'] = before == {str(p.relative_to(ROOT)): sha(p) for p in source_paths}
        report['previous_preview_unchanged'] = old_sha == sha(old_exe)
        if report['owned_processes_after_cleanup'] or not report['source_unchanged'] or not report['previous_preview_unchanged']:
            report['state'] = 'failed'
        report['elapsed_seconds'] = round(time.monotonic() - started, 3)
        (output / 'result.json').write_text(json.dumps(report, indent=2) + '\n')
        print(json.dumps(report, indent=2))
    return 0 if report['state'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
