"""Bounded no-model package smoke in one kill-on-close Windows Job."""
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
    parser.add_argument('--package', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir()  # Exclusive; no deletion of old evidence.
    started = time.monotonic()
    result = {'state': 'starting', 'time_limit_seconds': 180, 'model_execution_authorized': False}
    job = k.CreateJobObjectW(None, None)
    checked(job)
    child = None
    try:
        if memory() < 6 * 1024**3:
            raise RuntimeError('Need at least 6 GiB free RAM; retain Macro training priority')
        limits = EXTENDED()
        limits.basic.flags = 0x2000  # Kill only this Job's processes on close.
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        env = dict(os.environ, LOKLM_PREVIEW_SMOKE_SUPERVISED='1')
        command = [shutil.which('node'), str(ROOT / 'native/scripts/cuda-preview-smoke.mjs'),
                   str(args.package.absolute()), str(output / 'ui')]
        if not command[0]:
            raise RuntimeError('Existing Node executable required')
        result['command'] = command
        with (output / 'output.log').open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                     creationflags=0x4 | 0x08000000)
            try:
                checked(k.AssignProcessToJobObject(job, int(child._handle)))
                if n.NtResumeProcess(int(child._handle)) != 0:
                    raise RuntimeError('Could not resume owned process')
            except BaseException:
                child.kill()
                child.wait(timeout=10)
                raise
            while child.poll() is None:
                if time.monotonic() - started > 180:
                    raise TimeoutError('No-model preview smoke reached 180-second bound')
                if memory() < 5 * 1024**3:
                    raise RuntimeError('Free RAM crossed 5 GiB stop floor')
                time.sleep(.25)
        result['exit_code'] = child.returncode
        # WebView descendants can take a short time to retire after native exit.
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        result['owned_processes_before_cleanup'] = active(job)
        result['state'] = 'passed' if child.returncode == 0 and active(job) == 0 else 'failed'
    except BaseException as error:
        result.update(state='failed', error=str(error))
    finally:
        checked(k.TerminateJobObject(job, 126))
        if child is not None:
            child.wait(timeout=10)
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        result['owned_processes_after_cleanup'] = active(job)
        if result['owned_processes_after_cleanup']:
            result['state'] = 'failed'
        checked(k.CloseHandle(job))
        result['elapsed_seconds'] = round(time.monotonic() - started, 3)
        (output / 'supervisor.json').write_text(json.dumps(result, indent=2) + '\n')
        print(json.dumps(result, indent=2))
    return 0 if result['state'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
