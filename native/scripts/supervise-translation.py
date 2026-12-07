"""Run the synthetic Translation native acceptance in a bounded Windows Job."""
import argparse
import hashlib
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


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def stage_preview_runtime(build):
    profile = json.loads((build / 'result.json').read_text(encoding='utf-8'))
    if (profile.get('features') == ['engine-llama']
            and 'gpu_backend' in profile and profile['gpu_backend'] is None):
        return
    package = Path('E:/LokLM-Releases/Windows-CUDA-Preview-20261129')
    manifest = json.loads((package / 'package-report.json').read_text())
    for row in manifest['files']:
        if not row['path'].lower().endswith('.dll'):
            continue
        source, target = package / row['path'], build / row['path']
        if sha(source) != row['sha256']:
            raise RuntimeError('Historical runtime DLL changed')
        if not target.exists():
            with source.open('rb') as src, target.open('xb') as dst:
                shutil.copyfileobj(src, dst)
        if sha(target) != row['sha256']:
            raise RuntimeError('Runtime DLL does not match accepted preview')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    build, output = args.build.absolute(), args.output.absolute()
    output.mkdir()
    stage_preview_runtime(build)
    result = {'state': 'starting', 'model_execution': False}
    started = time.monotonic()
    job = k.CreateJobObjectW(None, None)
    checked(job)
    child = None
    try:
        if memory() < 6 * 1024**3:
            raise RuntimeError('Need 6 GiB free host RAM')
        limits = EXTENDED()
        limits.basic.flags = 0x2000
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        command = [shutil.which('node'), '--import',
                   'file:///C:/Users/2D-Base/orca/workspaces/LokLM/loklm-rust-release/node_modules/tsx/dist/loader.mjs',
                   str(ROOT / 'native/scripts/normal-translation.mjs'), str(build), str(output / 'ui')]
        result['command'] = command
        with (output / 'output.log').open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, env=dict(os.environ, LOKLM_TRANSLATION_SUPERVISED='1'),
                                     stdout=log, stderr=subprocess.STDOUT, creationflags=0x4 | 0x08000000)
            try:
                checked(k.AssignProcessToJobObject(job, int(child._handle)))
                if n.NtResumeProcess(int(child._handle)) != 0:
                    raise RuntimeError('Could not resume owned test')
            except BaseException:
                child.kill()
                child.wait(timeout=10)
                raise
            while child.poll() is None:
                if time.monotonic() - started > 180:
                    raise TimeoutError('180-second acceptance bound reached')
                if memory() < 5 * 1024**3:
                    raise RuntimeError('5 GiB RAM stop floor reached')
                time.sleep(.25)
        result['exit_code'] = child.returncode
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        result['owned_processes_before_cleanup'] = active(job)
        result['state'] = 'passed' if child.returncode == 0 and active(job) == 0 else 'failed'
    except BaseException as exc:
        result.update(state='failed', error=str(exc))
    finally:
        checked(k.TerminateJobObject(job, 126))
        if child is not None:
            child.wait(timeout=10)
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        result['owned_processes_after_cleanup'] = active(job)
        checked(k.CloseHandle(job))
        if result['owned_processes_after_cleanup']:
            result['state'] = 'failed'
        result['elapsed_seconds'] = round(time.monotonic() - started, 3)
        (output / 'supervisor.json').write_text(json.dumps(result, indent=2) + '\n')
        print(json.dumps(result, indent=2))
    return 0 if result['state'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
