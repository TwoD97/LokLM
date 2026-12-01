"""Pure Translation boundary tests after the scheduled native window releases CPU.

No model, native application, training, dependency fetch, or automatic retry.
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
from pinned_rust import configure

ROOT = Path(__file__).resolve().parents[2]
HELPERS = ROOT/'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'
sys.path.insert(0, str(HELPERS))
from job_api import C, EXTENDED, active, checked, k, memory, n


def identity():
    def git(*args):
        return subprocess.check_output(['git', '--no-optional-locks', *args], cwd=ROOT, text=True, timeout=15).strip()
    paths = ['native/Cargo.lock', 'native/crates/core/src/lib.rs', 'native/crates/core/src/qa.rs',
             'native/crates/core/src/translation.rs', 'native/crates/core/src/translation_languages.rs', 'native/crates/core/tests/translation.rs',
             'native/crates/core/tests/fixtures/translation-original.json',
             'native/crates/core/src/language.rs', 'native/crates/core/tests/language.rs',
             'native/crates/core/tests/fixtures/language-original.json',
             *[str(p.relative_to(ROOT)).replace('\\','/') for p in
               sorted((ROOT/'native/crates/core/vendor/eld-original').iterdir()) if p.is_file()]]
    return {'head': git('rev-parse', 'HEAD'), 'worktree': git('status', '--porcelain'),
            'sha256': {p: hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in paths}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--after', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir()
    report = {'state': 'waiting_for_scheduled_release', 'source': identity(),
              'after': str(args.after.absolute()), 'model_execution': False, 'phases': []}
    original = report['source']
    job = child = None
    def save():
        report['updated_utc'] = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        tmp = output/'result.tmp'
        tmp.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
        tmp.replace(output/'result.json')
    try:
        waiting = time.monotonic()
        stable_since = None
        while True:
            if (output/'cancel').exists():
                raise RuntimeError('Cancelled before compiler launch')
            if time.monotonic()-waiting > 43200:
                raise TimeoutError('12-hour queue limit')
            try:
                parent = json.loads(args.after.read_text(encoding='utf-8'))
            except (OSError, ValueError):
                parent = {}
            if parent.get('state') == 'failed':
                raise RuntimeError('Prerequisite failed; no Translation compiler launched')
            if parent.get('state') in ('passed', 'smoke_passed_quality_review_pending') and parent.get('owned_processes_after_cleanup') == 0:
                command = '@(Get-Process cargo,rustc,nvcc,cicc,cl,cmake,MSBuild,loklm-native -ErrorAction SilentlyContinue).Count'
                result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', command],
                                        capture_output=True, text=True, timeout=15, check=True,
                                        creationflags=subprocess.CREATE_NO_WINDOW)
                if int(result.stdout.strip()) == 0:
                    stable_since = stable_since or time.monotonic()
                    if time.monotonic()-stable_since >= 10:
                        break
                else:
                    stable_since = None
            save()
            time.sleep(5)
        if identity() != original:
            raise RuntimeError('Translation source drift while queued')
        if memory() < 6*1024**3:
            raise RuntimeError('Need 6 GiB free memory before compiler launch')
        spec = importlib.util.spec_from_file_location('native_build_environment',
            ROOT/'docs/migration/evidence/gpu-document-integration-20261125/normal-build/supervise.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        env = dict(os.environ, **module.configuration())
        compiler = configure(env)
        env.update(CARGO_BUILD_JOBS='1', RUST_TEST_THREADS='1', CARGO_NET_OFFLINE='true')
        report['toolchain'] = compiler
        common = ['--offline', '--locked', '--manifest-path', 'native/Cargo.toml',
                  '--target', 'x86_64-pc-windows-msvc', '--release', '-j', '1',
                  '-p', 'loklm-core', '--no-default-features', '--test', 'translation']
        job = k.CreateJobObjectW(None, None)
        checked(job)
        limits = EXTENDED()
        limits.basic.flags = 0x2000 | 0x10
        limits.basic.affinity = 3
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        start = time.monotonic()
        for phase, command in [('tests', [compiler['cargo'], 'test', *common]),
                               ('clippy', [compiler['cargo'], 'clippy', *common, '--', '-D', 'warnings'])]:
            report.update(state='running', phase=phase)
            save()
            with (output/(phase+'.log')).open('xb') as log:
                child = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                         creationflags=0x4 | 0x08000000)
                try:
                    checked(k.AssignProcessToJobObject(job, int(child._handle)))
                    if n.NtResumeProcess(int(child._handle)) != 0:
                        raise RuntimeError('Cannot resume owned compiler')
                except BaseException:
                    child.kill()
                    child.wait(timeout=10)
                    raise
                while child.poll() is None:
                    if time.monotonic()-start > 600:
                        raise TimeoutError('10-minute compiler bound')
                    if memory() < 5*1024**3:
                        raise RuntimeError('5 GiB free memory stop floor')
                    time.sleep(.25)
            report['phases'].append({'name': phase, 'argv': command, 'exit_code': child.returncode})
            if child.returncode:
                raise RuntimeError(phase+' failed; no automatic retry')
        report['state'] = 'passed'
        report['elapsed_seconds'] = round(time.monotonic()-start, 3)
    except BaseException as exc:
        report.update(state='failed', error=str(exc))
    finally:
        if job is not None:
            checked(k.TerminateJobObject(job, 126))
            if child is not None:
                child.wait(timeout=20)
            deadline = time.monotonic()+10
            while active(job) and time.monotonic() < deadline:
                time.sleep(.1)
            report['owned_processes_after_cleanup'] = active(job)
            checked(k.CloseHandle(job))
            if report['owned_processes_after_cleanup']:
                report['state'] = 'failed'
        report['source_unchanged'] = identity() == original
        if not report['source_unchanged']:
            report['state'] = 'failed'
        save()
    return 0 if report['state'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
