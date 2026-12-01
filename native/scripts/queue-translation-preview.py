"""Wait for the existing Mistral link owner, then run one Translation build.

No model execution, retry, download, or termination of another owner's process.
The child has its own tests/build limits; this wrapper also owns its process tree.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'))
from job_api import C, EXTENDED, active, checked, k, n


def identity():
    return {key: subprocess.check_output(['git', '--no-optional-locks', *args], cwd=ROOT,
                text=True, timeout=15).strip() for key, args in
            [('head', ['rev-parse', 'HEAD']), ('worktree', ['status', '--porcelain'])]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--after', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--build-output', type=Path, required=True)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir()
    if args.build_output.exists():
        raise RuntimeError('Build destination exists; no retry or overwrite')
    before = identity()
    report = dict(state='waiting_for_mistral_link', source=before, model_execution=False,
                  owner_pid=os.getpid(), after=str(args.after.absolute()),
                  build_output=str(args.build_output.absolute()))
    job = child = None

    def save():
        report['updated_utc'] = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        temporary = output / 'queue.tmp'
        temporary.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
        temporary.replace(output / 'queue.json')

    try:
        started = time.monotonic()
        stable_since = None
        while True:
            if (output / 'cancel').exists():
                raise RuntimeError('Cancelled before build launch')
            if time.monotonic() - started > 6000:
                raise TimeoutError('100-minute queue limit')
            parent = json.loads(args.after.read_text(encoding='utf-8'))
            if parent.get('state') == 'failed':
                raise RuntimeError('Mistral link failed; coordinator review required')
            if parent.get('state') == 'linked_tests_not_executed':
                if parent.get('source_unchanged') is not True or parent.get('owned_processes_after_cleanup') != 0:
                    raise RuntimeError('Mistral owner did not verify cleanup/source')
                result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command',
                    '@(Get-Process cargo,rustc,nvcc,cicc,ptxas,cl,cmake,MSBuild,loklm-native -ErrorAction SilentlyContinue).Count'],
                    capture_output=True, text=True, timeout=15, check=True,
                    creationflags=subprocess.CREATE_NO_WINDOW)
                if result.stdout.strip() == '0':
                    stable_since = stable_since or time.monotonic()
                    if time.monotonic() - stable_since >= 10:
                        break
                else:
                    stable_since = None
            report['waiting_seconds'] = round(time.monotonic() - started, 1)
            save()
            time.sleep(5)
        if identity() != before:
            raise RuntimeError('Source changed while queued; no build launched')
        job = k.CreateJobObjectW(None, None)
        checked(job)
        limits = EXTENDED()
        limits.basic.flags = 0x2000
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        command = [sys.executable, '-B', str(ROOT / 'native/scripts/build-translation-preview.py'),
                   '--output', str(args.build_output.absolute())]
        with (output / 'build-supervisor.log').open('xb') as log:
            child = subprocess.Popen(command, cwd=ROOT, stdin=subprocess.DEVNULL,
                stdout=log, stderr=subprocess.STDOUT, creationflags=0x4 | 0x08000000)
            try:
                checked(k.AssignProcessToJobObject(job, int(child._handle)))
                if n.NtResumeProcess(int(child._handle)) != 0:
                    raise RuntimeError('Cannot resume owned build supervisor')
            except BaseException:
                child.kill()
                child.wait(timeout=15)
                raise
            started = time.monotonic()
            report.update(state='building_translation', pid=child.pid, argv=command)
            save()
            while child.poll() is None:
                if (output / 'cancel').exists():
                    raise RuntimeError('Coordinator cancelled queued build')
                if time.monotonic() - started > 2550:
                    raise TimeoutError('Build-supervisor outer time limit')
                report['build_elapsed_seconds'] = round(time.monotonic() - started, 1)
                save()
                time.sleep(5)
        result = json.loads((args.build_output / 'result.json').read_text(encoding='utf-8'))
        report['exit_code'] = child.returncode
        if child.returncode or result.get('state') != 'passed' or result.get('owned_processes_after_cleanup') != 0:
            raise RuntimeError('Translation validation failed; preserve exact child results')
        report['state'] = 'build_passed_native_ui_pending'
    except BaseException as error:
        report.update(state='failed', error=str(error))
    finally:
        if job is not None:
            checked(k.TerminateJobObject(job, 126))
            if child is not None:
                child.wait(timeout=30)
            deadline = time.monotonic() + 15
            while active(job) and time.monotonic() < deadline:
                time.sleep(.1)
            report['owned_processes_after_cleanup'] = active(job)
            checked(k.CloseHandle(job))
            if report['owned_processes_after_cleanup']:
                report['state'] = 'failed'
        save()
    return 0 if report['state'] == 'build_passed_native_ui_pending' else 1


if __name__ == '__main__':
    raise SystemExit(main())
