"""Bounded NSIS packaging of the accepted preview; no application/model launch."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'))
from job_api import C, EXTENDED, active, checked, k, memory, n


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ('input', 'package', 'smoke', 'output'):
        parser.add_argument('--' + flag, required=True, type=Path)
    args = parser.parse_args()
    out = args.output.absolute()
    out.mkdir()
    started = time.monotonic()
    result = {'state': 'starting', 'time_limit_seconds': 600, 'model_execution': False,
              'installation': False, 'application_launch': False}
    job = k.CreateJobObjectW(None, None)
    checked(job)
    child = None
    try:
        if memory() < 6 * 1024**3:
            raise RuntimeError('Packaging needs 6 GiB available RAM; Macro retains priority')
        limits = EXTENDED()
        limits.basic.flags = 0x2000 | 0x10
        limits.basic.affinity = 3
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        command = [shutil.which('pwsh'), '-NoProfile', '-File', str(ROOT / 'native/scripts/package-cuda-preview.ps1'),
                   '-InputManifest', str(args.input.absolute()), '-Package', str(args.package.absolute()),
                   '-SmokeEvidence', str(args.smoke.absolute()), '-Bundle']
        if not command[0]:
            raise RuntimeError('Existing PowerShell 7 required')
        result['command'] = command
        with (out / 'output.log').open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, env=os.environ.copy(), stdout=log, stderr=subprocess.STDOUT,
                                     creationflags=0x4 | 0x08000000)
            try:
                checked(k.AssignProcessToJobObject(job, int(child._handle)))
                if n.NtResumeProcess(int(child._handle)) != 0:
                    raise RuntimeError('Could not resume owned packager')
            except BaseException:
                child.kill()
                child.wait(timeout=10)
                raise
            while child.poll() is None:
                if time.monotonic() - started > 600:
                    raise TimeoutError('Installer packaging reached 600 seconds')
                if memory() < 5 * 1024**3:
                    raise RuntimeError('Packaging crossed 5 GiB free RAM stop floor')
                time.sleep(.5)
        result['exit_code'] = child.returncode
        result['owned_processes_before_cleanup'] = active(job)
        result['state'] = 'passed' if child.returncode == 0 and active(job) == 0 else 'failed'
    except BaseException as error:
        result.update(state='failed', error=str(error))
    finally:
        checked(k.TerminateJobObject(job, 126))
        if child:
            child.wait(timeout=10)
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        result['owned_processes_after_cleanup'] = active(job)
        if result['owned_processes_after_cleanup']:
            result['state'] = 'failed'
        checked(k.CloseHandle(job))
        result['elapsed_seconds'] = round(time.monotonic() - started, 3)
        (out / 'supervisor.json').write_text(json.dumps(result, indent=2) + '\n')
        print(json.dumps(result, indent=2))
    return 0 if result['state'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
