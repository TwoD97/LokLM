"""Bounded pinned CUDA SDK test linking. No test/model/device execution.

Run only after the current desktop/Writing validation releases its compiler slot.
Uses existing verified source/native caches, never fetches or updates dependencies.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

from continue_sdk import ADAPTER, PREVIOUS, compiler_busy, identity, load_supervisor, pin_compiler, verify_quant

COMMAND = ['test', '--offline', '--locked', '--no-default-features', '--features', 'cuda',
           '--lib', '--test', 'topology_sdk', '--test', 'contracts', '--test', 'json_feature_compat',
           '--no-run', '-j', '1', '-vv']
LIMIT = 5400
FLOOR = 6 * 1024**3


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir(parents=True)
    state = {'state': 'preflight', 'argv': ['cargo', *COMMAND], 'model_execution': False,
             'test_execution': False, 'limit_seconds': LIMIT, 'memory_floor_bytes': FLOOR}
    owner = job = child = None
    original = None

    def save():
        state['updated_utc'] = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        temporary = output / 'status.tmp'
        temporary.write_text(json.dumps(state, indent=2) + '\n', encoding='utf-8')
        temporary.replace(output / 'status.json')

    try:
        if compiler_busy():
            raise RuntimeError('Another compiler is active; no job launched')
        probe = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command',
            '@(Get-Process loklm-native -ErrorAction SilentlyContinue).Count'],
            capture_output=True, text=True, timeout=15, check=True,
            creationflags=subprocess.CREATE_NO_WINDOW)
        if int(probe.stdout.strip()):
            raise RuntimeError('Native acceptance is active; no job launched')
        state['toolchain'] = pin_compiler()
        owner = load_supervisor()
        original = identity()
        if original['worktree']:
            raise RuntimeError('Link only a clean committed source checkpoint')
        state['source'] = original
        state['before'] = owner.verify()
        state['native_cache'] = owner.verify_partial_target()
        state['quant_cache'] = verify_quant()
        state['initial_free_bytes'] = owner.memory()
        if state['initial_free_bytes'] < 10 * 1024**3:
            raise RuntimeError('Need 10 GiB available memory before link compilation')
        state['initial_disk_free_bytes'] = shutil.disk_usage('C:/').free
        if state['initial_disk_free_bytes'] < 20 * 1024**3:
            raise RuntimeError('Need 20 GiB free disk; no cleanup attempted')
        values = json.loads((PREVIOUS / 'completed-cache-identity.json').read_text())['configuration']
        for key in ('GIT_CONFIG_COUNT', 'NVCC_APPEND_FLAGS', 'NVCC_PREPEND_FLAGS', 'NVCC_CCBIN',
                    'CL', '_CL_', 'CUDA_COMPUTE_CAP', 'MISTRALRS_CUDA_BUILD_ROOT',
                    'MISTRALRS_CUTLASS_COMMIT', 'CUDA_NVCC_FLAGS'):
            if key in os.environ:
                raise RuntimeError('Inherited compiler override requires review: ' + key)
        state['environment_overrides'] = values
        # A reviewed fixed command, not user-provided shell fragments.
        launch = ('@echo off\nsetlocal\ncall "C:\\Program Files (x86)\\Microsoft Visual Studio\\2022'
                  '\\BuildTools\\Common7\\Tools\\VsDevCmd.bat" -no_logo -arch=amd64 -host_arch=amd64\n'
                  'if errorlevel 1 exit /b %errorlevel%\n')
        launch += '\n'.join('set "' + key + '=' + value + '"' for key, value in values.items()) + '\n'
        launch += 'set "RUST_TEST_THREADS=1"\n'
        launch += 'set "PATH=C:\\Program Files\\NVIDIA GPU Computing Toolkit\\CUDA\\v13.3\\bin;%PATH%"\n'
        launch += 'cargo ' + ' '.join(COMMAND) + '\nexit /b %errorlevel%\n'
        (output / 'launch.cmd').write_text(launch, encoding='utf-8')
        mask = owner.C.c_size_t()
        system = owner.C.c_size_t()
        owner.checked(owner.k.GetProcessAffinityMask(owner.k.GetCurrentProcess(), owner.C.byref(mask), owner.C.byref(system)))
        cpus = [1 << i for i in range(64) if mask.value & (1 << i)][:2]
        if len(cpus) != 2:
            raise RuntimeError('Need two allowed logical CPUs')
        job = owner.k.CreateJobObjectW(None, None)
        owner.checked(job)
        limits = owner.EXTENDED()
        limits.basic.flags = 0x2000 | 0x10
        limits.basic.affinity = sum(cpus)
        owner.checked(owner.k.SetInformationJobObject(job, 9, owner.C.byref(limits), owner.C.sizeof(limits)))
        started = time.monotonic()
        minimum_free = state['initial_free_bytes']
        with (output / 'build.log').open('xb') as log:
            child = subprocess.Popen(['cmd.exe', '/d', '/c', str(output / 'launch.cmd')], cwd=ADAPTER,
                stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                creationflags=subprocess.CREATE_NO_WINDOW | 0x4)
            try:
                owner.checked(owner.k.AssignProcessToJobObject(job, int(child._handle)))
                if owner.n.NtResumeProcess(int(child._handle)) != 0:
                    raise RuntimeError('Cannot resume owned compiler')
            except BaseException:
                child.kill()
                child.wait(timeout=15)
                raise
            state.update(state='running', pid=child.pid, affinity_mask=sum(cpus))
            save()
            heartbeat = started
            while child.poll() is None:
                free = owner.memory()
                minimum_free = min(minimum_free, free)
                if time.monotonic() - started > LIMIT:
                    raise TimeoutError('90-minute link compiler limit')
                if free < FLOOR:
                    raise RuntimeError('6 GiB free memory stop floor')
                if (output / 'cancel').exists():
                    raise RuntimeError('Cancellation requested')
                if time.monotonic() - heartbeat >= 5:
                    state.update(elapsed_seconds=round(time.monotonic()-started, 3),
                                 minimum_free_bytes=minimum_free, owned_processes=owner.active(job))
                    save()
                    heartbeat = time.monotonic()
                time.sleep(.5)
            state.update(exit_code=child.returncode, elapsed_seconds=round(time.monotonic()-started, 3),
                         minimum_free_bytes=minimum_free)
            state['state'] = 'linked_tests_not_executed' if child.returncode == 0 else 'failed'
    except BaseException as exc:
        state.update(state='failed', error=type(exc).__name__ + ': ' + str(exc))
    finally:
        if job is not None:
            # Cargo has returned or failed; close only this job. Record helper
            # cleanup explicitly rather than waiting indefinitely for vctip.
            state['owned_processes_before_cleanup'] = owner.active(job)
            owner.checked(owner.k.TerminateJobObject(job, 126))
            if child is not None:
                child.wait(timeout=30)
            deadline = time.monotonic() + 15
            while owner.active(job) and time.monotonic() < deadline:
                time.sleep(.1)
            state['owned_processes_after_cleanup'] = owner.active(job)
            owner.checked(owner.k.CloseHandle(job))
            if state['owned_processes_after_cleanup']:
                state['state'] = 'failed'
        if owner is not None and original is not None:
            try:
                state['after'] = owner.verify()
                state['source_unchanged'] = identity() == original and state['before'] == state['after']
                if not state['source_unchanged']:
                    state['state'] = 'failed'
            except BaseException as exc:
                state.update(state='failed', verification_error=str(exc))
        save()
    return 0 if state['state'] == 'linked_tests_not_executed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
