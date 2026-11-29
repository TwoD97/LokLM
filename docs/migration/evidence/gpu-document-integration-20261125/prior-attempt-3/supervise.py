"""Bounded integrated document-revision CUDA build; no model runtime."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import traceback
from job_api import C, EXTENDED, active, checked, k, memory, n
from timing_telemetry import TimingTelemetry, safe_capture, terminate_owned_job, close_owned_job
from helper_cleanup import cleanup as cleanup_exact_helpers

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / 'cuda-desktop-20261121-continuation1-plan'
PRIOR_STATE_SHA = 'f828067f2f1d42fcd22bcf2dd72b62a0b1a5c3457003c89fa9f1ec54bdb9e01f'
ROOT = HERE.parents[2]
TARGET = Path('C:/Users/denys/AppData/Local/LokLM-build-cache/loklm-c1')
LIMIT = 1200
RAM_FLOOR = 6 * 1024**3
DISK_FLOOR = 20 * 1024**3
ADMISSION_SHA = 'ac20b52e252a26473b33e6ecc6fd5b0203e8e49e0933c531ea78d4801609feb5'
CARGO = Path('C:/Users/denys/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin/cargo.exe')
VCVARS = Path('C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Auxiliary/Build/vcvars64.bat')
CUDA = Path('C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3')
ARGV = [str(CARGO), 'build', '--offline', '--locked', '--manifest-path', 'native/Cargo.toml',
        '-p', 'loklm-native', '--no-default-features', '--features', 'gpu-cuda,ui-test',
        '--target', 'x86_64-pc-windows-msvc', '--release', '-j', '2']


def sha(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for data in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(data)
    return digest.hexdigest()


def regular(path):
    resolved = path.resolve(strict=True)
    assert resolved.is_relative_to(ROOT.resolve()) or resolved.is_relative_to(TARGET.resolve()), 'path escaped owned repository/target'
    for parent in (path, *path.parents):
        assert not (getattr(parent.lstat(), 'st_file_attributes', 0) & 1024), 'reparse path: ' + str(parent)
        if parent == ROOT:
            break
    assert path.is_file(), str(path)


def check_entries(entries):
    result = {}
    for item in entries:
        path = ROOT / item['path']
        regular(path)
        digest = sha(path)
        assert path.stat().st_size == item['bytes'] and digest == item['sha256'], 'admission drift: ' + item['path']
        result[item['path']] = digest
    return result


def check_external(item):
    path = Path(item['path'])
    assert path.is_absolute() and path.is_file(), 'preserved prerequisite/artifact missing'
    for component in (path, *path.parents):
        assert not (getattr(component.lstat(), 'st_file_attributes', 0) & 1024), 'external reparse path'
    digest = sha(path)
    assert path.stat().st_size == item['bytes'] and digest == item['sha256'], 'external artifact changed: ' + str(path)
    return digest


def check_preserved(plan):
    result = check_entries(plan['preserved_repository_files'])
    for item in plan['preserved_external_files']:
        result[item['path']] = check_external(item)
    return result


def check_dist(plan):
    expected = sorted(item['path'] for item in plan['dist_files'])
    actual = sorted(path.relative_to(ROOT).as_posix() for path in (ROOT/'native/dist').rglob('*') if path.is_file())
    assert actual == expected and len(expected) == 9, 'embedded dist file set changed'
    return check_entries(plan['dist_files'])


def assert_exact_sources(plan, git_prefix, git_env):
    for name in plan['absent_configs']:
        assert not Path(name).exists(), 'unexpected inherited configuration: ' + name
    expected = {item['path'] for item in plan['source_files']}
    selected = set()
    for directory in ('native/crates', 'native/desktop/src', 'native/dist'):
        for path in (ROOT/directory).rglob('*'):
            if path.is_file() and '__pycache__' not in path.parts:
                selected.add(path.relative_to(ROOT).as_posix())
    # Donor admission includes all files in the actual compiled crate trees.
    assert selected <= expected, 'unadmitted source: ' + repr(sorted(selected-expected))


def cache_snapshot():
    result = []
    for path in sorted(TARGET.rglob('*')):
        if path.is_file() and (path.name == 'CMakeCache.txt' or path.suffix in ('.vcxproj', '.tlog', '.obj', '.lib') or path.name in ('output', 'stderr')):
            regular(path)
            result.append({'path': path.relative_to(TARGET).as_posix(), 'bytes': path.stat().st_size, 'sha256': sha(path)})
    return result


def configuration():
    clang = Path('C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native')
    for path in (CARGO, VCVARS, CUDA / 'bin/nvcc.exe', clang / 'libclang.dll'):
        assert path.is_file(), 'existing prerequisite missing: ' + str(path)
    assert not any(key in os.environ for key in ('CL', '_CL_', 'NVCC_APPEND_FLAGS', 'NVCC_PREPEND_FLAGS', 'NVCC_CCBIN', 'GGML_CUDA_CCCL_VERSION', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_TARGET', 'GIT_CONFIG_COUNT', 'CFLAGS', 'CXXFLAGS', 'CPPFLAGS', 'LDFLAGS', 'CUDAFLAGS', 'CMAKE_TOOLCHAIN_FILE', 'CMAKE_C_FLAGS', 'CMAKE_CXX_FLAGS', 'CMAKE_C_FLAGS_RELEASE', 'CMAKE_CXX_FLAGS_RELEASE', 'CMAKE_CUDA_FLAGS_RELEASE', 'TAURI_CONFIG', 'TAURI_ENV_TARGET_TRIPLE')), 'unreviewed inherited compiler/network override'
    return {
        'LIBCLANG_PATH': str(clang), 'CUDA_PATH': str(CUDA), 'CUDACXX': str(CUDA / 'bin/nvcc.exe'),
        'CMAKE_CUDA_COMPILER': str(CUDA / 'bin/nvcc.exe'),
        'CMAKE_GENERATOR': 'Visual Studio 17 2022', 'CMAKE_GENERATOR_PLATFORM': 'x64',
        'CMAKE_GENERATOR_TOOLSET': 'host=x64', 'CMAKE_CUDA_ARCHITECTURES': '120a-real',
        'CMAKE_CUDA_FLAGS': '--threads=1', 'CMAKE_MSVC_RUNTIME_LIBRARY': 'MultiThreadedDLL',
        'CMAKE_BUILD_PARALLEL_LEVEL': '2', 'CARGO_BUILD_JOBS': '2', 'CARGO_NET_OFFLINE': 'true',
        'CARGO_TARGET_DIR': str(TARGET), 'MSBUILDDISABLENODEREUSE': '1',
        'GIT_TERMINAL_PROMPT': '0', 'GIT_NO_LAZY_FETCH': '1',
        'GIT_CONFIG_COUNT': '1', 'GIT_CONFIG_KEY_0': 'protocol.allow', 'GIT_CONFIG_VALUE_0': 'never',
    }




def main():
    invocation_started = time.monotonic()
    assert sys.argv[1:] == ['--authorized-ui-adapter-build'], 'separate explicit coordinator grant required'
    assert not (HERE / 'build.log').exists() and not (HERE / 'status.json').exists(), 'attempt already used; preserve it'
    state = {'state': 'preflight', 'time_limit_seconds': LIMIT, 'ram_floor_bytes': RAM_FLOOR,
             'disk_floor_bytes': DISK_FLOOR, 'argv': ARGV, 'runtime_executed': False, 'target': str(TARGET)}
    job = child = telemetry = None
    cleanup_started = None
    started = None
    plan = None
    try:
        assert __debug__ and os.name == 'nt', 'Windows and enabled admission assertions required'
        assert sha(HERE/'job_api.py') == '620c298d490ad95486e25cf303fafa33d46e796972d6386702cd401e4df5bcf9', 'Job helper changed'
        assert sha(HERE/'timing_telemetry.py') == '25a49843a21bbacae743d211a5f3d5a65ace73c54b16dbff8ca156f4833878d1', 'telemetry helper changed'
        assert sha(HERE/'helper_cleanup.py') == '51803f82aff2d7486cd36e86d7636597b30144e81f8f60e49325f0a3be3f6644', 'helper cleanup policy changed'
        assert sha(HERE/'job_members.py') == 'aa25b23cdbeb710d0036c1e7d4c55791d9a0fe16b6e58be3a7af990c1ec11304', 'owned Job query changed'
        assert sha(HERE / 'admission.json') == ADMISSION_SHA, 'admission manifest changed'
        plan = json.loads((HERE / 'admission.json').read_text())
        git_env = os.environ.copy()
        git_env.update(GIT_NO_LAZY_FETCH='1', GIT_TERMINAL_PROMPT='0')
        git_prefix = ['git', '--no-optional-locks', '-c', 'protocol.allow=never', '-c', 'core.fsmonitor=false', '-c', 'submodule.recurse=false']
        head = subprocess.check_output(git_prefix + ['rev-parse', 'HEAD'], cwd=ROOT, env=git_env, text=True, timeout=15).strip()
        assert head == plan['source_head'], 'release source HEAD differs from admitted476ca8cd'
        assert TARGET.is_dir(), 'existing reviewed build cache missing'
        no_exe = TARGET/'x86_64-pc-windows-msvc/release/loklm-native.exe'
        assert no_exe.is_file(), 'completed normal executable must exist and be verified before replacement'
        state['integration'] = 'document revisions + previously accepted CUDA runtime'
        assert TARGET.parent.is_dir(), 'task cache parent missing'
        for component in (TARGET.parent, *TARGET.parent.parents):
            assert not (getattr(component.lstat(), 'st_file_attributes', 0) & 1024), 'target ancestor reparse path'
        state.update(source_head=head, admission_sha256=ADMISSION_SHA, fresh_target=False, continuation=False, features=['gpu-cuda', 'ui-test'], normal_executable=False)
        state['source_before'] = check_entries(plan['source_files'])
        state['dist_before'] = check_dist(plan)
        state['preserved_before'] = check_preserved(plan)
        assert_exact_sources(plan, git_prefix, git_env)
        check_external(plan['libclang'])
        values = configuration()
        env = os.environ.copy()
        env.update(values)
        assert env.get('SystemDrive', env.get('SYSTEMDRIVE')) == 'C:', 'SystemDrive must be inherited'
        env['PATH'] = str(CUDA / 'bin') + ';C:/Program Files/CMake/bin;' + env['PATH']
        state['environment_overrides'] = values
        state['initial_free_ram_bytes'] = memory()
        state['initial_disk_free_bytes'] = shutil.disk_usage(TARGET.parent).free
        assert state['initial_free_ram_bytes'] >= RAM_FLOOR and state['initial_disk_free_bytes'] >= DISK_FLOOR, 'resource admission floor'
        assert TARGET.is_dir(), 'partial target disappeared'
        state['cache_reused_without_runtime_claim'] = True
        previous=HERE.parent/'gpu-document-build-20261125-attempt2'
        assert sha(previous/'status.json')=='cb0c5ed01cebe1f70020ba0bb48aa742e50d61c4bc25b474917c71fb394984b2', 'previous terminal report changed'
        assert sha(previous/'cache-after.json')=='96bc29e38d0f41615bec42f3f1ab7a5981e9459192a403ff6c9b1f6cc372b340', 'previous cache evidence changed'
        assert cache_snapshot()==json.loads((previous/'cache-after.json').read_text()), 'partial cache drift; do not restart blindly'
        state['continuation_of']=str(previous/'status.json')
        state['prior_cache_identity_verified']=True
        launcher = '@echo off\nsetlocal\ncall "' + str(VCVARS) + '" >nul\nif errorlevel 1 exit /b %errorlevel%\n' + subprocess.list2cmdline(ARGV) + '\nexit /b %errorlevel%\n'
        (HERE / 'launch.cmd').write_text(launcher)
        telemetry = TimingTelemetry(HERE / 'timing-events.jsonl')
        mask = C.c_size_t(); system = C.c_size_t()
        checked(k.GetProcessAffinityMask(k.GetCurrentProcess(), C.byref(mask), C.byref(system)))
        cpus = [1 << i for i in range(64) if mask.value & (1 << i)][:2]
        assert len(cpus) == 2, 'two available CPUs required'
        job = k.CreateJobObjectW(None, None); checked(job)
        limits = EXTENDED(); limits.basic.flags = 0x2000 | 0x10; limits.basic.affinity = sum(cpus)
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        state['affinity_mask'] = sum(cpus)
        assert time.monotonic() - invocation_started < LIMIT, 'deadline consumed by preflight'
        with (HERE / 'build.log').open('xb') as log:
            child = subprocess.Popen(['cmd.exe', '/d', '/c', str(HERE / 'launch.cmd')], cwd=ROOT, env=env,
                stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                creationflags=subprocess.CREATE_NO_WINDOW | 0x4)
            checked(k.AssignProcessToJobObject(job, int(child._handle)))
            state.update(state='suspended_assigned', pid=child.pid)
            (HERE / 'status.json').write_text(json.dumps(state, indent=2))
            print(json.dumps({'pid':child.pid, 'status':str(HERE/'status.json'), 'log':str(HERE/'build.log')}), flush=True)
            started = invocation_started
            safe_capture(telemetry, 'before_resume', started, pid=child.pid, deadline_monotonic=started+LIMIT)
            assert n.NtResumeProcess(int(child._handle)) == 0, 'resume failed'
            safe_capture(telemetry, 'after_resume', started, pid=child.pid)
            lowest_ram = state['initial_free_ram_bytes']; lowest_disk = state['initial_disk_free_bytes']
            heartbeat = started - 5
            while True:
                count = active(job)
                if count == 0:
                    break
                elapsed = time.monotonic() - started
                free_ram = memory(); free_disk = shutil.disk_usage(TARGET.parent).free
                lowest_ram = min(lowest_ram, free_ram); lowest_disk = min(lowest_disk, free_disk)
                code = child.poll()
                reason = 'deadline_1200_seconds' if elapsed >= LIMIT else 'free_ram_below_6_gib' if free_ram < RAM_FLOOR else 'free_disk_below_20_gib' if free_disk < DISK_FLOOR else 'compiler_error' if code is not None and code != 0 else None
                if reason:
                    state['stop_reason'] = reason
                    ok, before, after = terminate_owned_job(job, 124, k.TerminateJobObject, telemetry, started)
                    state.update(terminate_before=before, terminate_after=after); checked(ok)
                    break
                if code == 0 and count:
                    if 'verified_helper_cleanup' not in state:
                        output = (HERE/'build.log').read_text(encoding='utf-8', errors='replace')
                        assert 'Finished `release` profile' in output and no_exe.is_file() and no_exe.stat().st_size > 0, 'compiler output not accepted'
                        state['retained_descendants_after_compiler_success'] = {'elapsed_seconds': elapsed, 'count': count,
                            'action': 'verify exact installed vctip/mspdbsrv identities in this owned Job only'}
                        state['helper_quiescence_started'] = time.monotonic()
                        state['verified_helper_cleanup'] = {}
                        cleanup_exact_helpers(job, command_exit=code, output_accepted=True,
                            deadline=min(started + LIMIT, state['helper_quiescence_started'] + 5), evidence=state['verified_helper_cleanup'])
                    assert time.monotonic() - state['helper_quiescence_started'] < 5, 'owned helpers did not quiesce'
                if time.monotonic() - heartbeat >= 5:
                    safe_capture(telemetry, 'heartbeat', started, active_processes=count, free_ram_bytes=free_ram, free_disk_bytes=free_disk, child_exit=code)
                    heartbeat = time.monotonic()
                time.sleep(.5)
            cleanup_started = time.monotonic()
            child.wait(timeout=max(.1, 30 - (time.monotonic() - cleanup_started)))
            end = cleanup_started + 30
            while active(job) and time.monotonic() < end:
                time.sleep(.1)
            state.update(exit_code=child.returncode, owned_active_processes=active(job), elapsed_seconds=time.monotonic()-started,
                         minimum_free_ram_bytes=lowest_ram, minimum_disk_free_bytes=lowest_disk)
            assert state['owned_active_processes'] == 0, 'job did not quiesce'
            state['state'] = 'complete' if child.returncode == 0 and not state.get('stop_reason') else 'failed_or_stopped'
    except BaseException as exc:
        state.update(state='failed', error=repr(exc), traceback=traceback.format_exc())
    finally:
        if cleanup_started is None:
            cleanup_started = time.monotonic()
        try:
            if job:
                ok, before, after = terminate_owned_job(job, 126, k.TerminateJobObject, telemetry, started)
                state.update(cleanup_terminate_before=before, cleanup_terminate_after=after)
                checked(ok)
            if child:
                if child.poll() is None and not job:
                    child.kill()
                # A failed Assign leaves a suspended child outside the Job.
                if child.poll() is None and job and active(job) == 0:
                    child.kill()
                child.wait(timeout=max(.1, 30 - (time.monotonic() - cleanup_started)))
            if job:
                end = cleanup_started + 30
                while active(job) and time.monotonic() < end:
                    time.sleep(.1)
                state['owned_active_processes'] = active(job)
        except BaseException as exc:
            state['cleanup_error'] = repr(exc)
        finally:
            if job:
                close_owned_job(job, k.CloseHandle, telemetry, started)
        state['cleanup_seconds'] = time.monotonic() - cleanup_started
        if telemetry:
            state['telemetry'] = telemetry.finish_after_cleanup(.2)
        try:
            if plan:
                state['source_after'] = check_entries(plan['source_files'])
                state['source_unchanged'] = state['source_before'] == state['source_after']
                state['dist_after'] = check_dist(plan)
                state['dist_unchanged'] = state['dist_before'] == state['dist_after']
                state['preserved_after'] = check_preserved(plan)
                state['historical_artifacts_unchanged'] = state['preserved_before'] == state['preserved_after']
                assert_exact_sources(plan, git_prefix, git_env)
                assert state['source_unchanged'] and state['dist_unchanged'] and state['historical_artifacts_unchanged'], 'input/history drift'
            after = cache_snapshot()
            (HERE/'cache-after.json').write_text(json.dumps(after, indent=2))
            state['cache_after_sha256'] = sha(HERE/'cache-after.json')
            state['cache_after_files'] = len(after)
            exe = TARGET/'x86_64-pc-windows-msvc/release/loklm-native.exe'
            if exe.is_file():state['desktop_executable'] = {'path':str(exe),'bytes':exe.stat().st_size,'sha256':sha(exe)}
            if state.get('state') == 'complete':assert exe.is_file(), 'successful desktop executable missing'
            state['configuration_command_evidence'] = [item for item in after if item['path'].endswith(('CMakeCache.txt','.vcxproj','.tlog','output','stderr'))]
            if state.get('state') == 'complete':
                caches = [path for path in TARGET.rglob('CMakeCache.txt') if 'llama-cpp-sys-' in str(path)]
                assert len(caches) == 1, 'review cache selection before accepting multiple native outputs'
                text = caches[0].read_text()
                required = ('CMAKE_CUDA_ARCHITECTURES:UNINITIALIZED=120a-real', 'CMAKE_GENERATOR_TOOLSET:UNINITIALIZED=host=x64', 'CMAKE_CUDA_FLAGS:STRING=--threads=1', 'CMAKE_MSVC_RUNTIME_LIBRARY:UNINITIALIZED=MultiThreadedDLL', 'GGML_CUDA:BOOL=ON', 'GGML_VULKAN:BOOL=OFF', 'GGML_OPENMP:BOOL=OFF', 'GGML_CUDA_NCCL:BOOL=OFF')
                assert all(fragment in text for fragment in required), 'completed CUDA configuration mismatch'
                assert 'GGML_CUDA_CCCL_VERSION:STRING=' in text.splitlines(), 'CCCL source expansion'
                for key in ('CMAKE_C_FLAGS:STRING=', 'CMAKE_CXX_FLAGS:STRING='):
                    value = next(line for line in text.splitlines() if line.startswith(key))
                    assert 'model_file_crt.h' in value and '-MD' in value, 'completed native C/C++ CRT guard missing'
                state['generated_configuration_checked'] = True
                state['generated_flags_are_runtime_proof'] = False
                preserved = HERE/'loklm-native-ui.exe'
                assert not preserved.exists()
                shutil.copyfile(exe, preserved)
                assert sha(preserved) == sha(exe)
                state['preserved_executable'] = {'path':str(preserved), 'bytes':preserved.stat().st_size, 'sha256':sha(preserved)}

        except BaseException as exc:
            state['final_verification_error'] = repr(exc)
        state['elapsed_including_final_verification'] = time.monotonic() - invocation_started
        (HERE/'status.json').write_text(json.dumps(state, indent=2)+'\n')
        print(json.dumps({key:state.get(key) for key in ('state','pid','exit_code','stop_reason','elapsed_seconds','owned_active_processes','error','cleanup_error','final_verification_error')}), flush=True)
    return 0 if state.get('state') == 'complete' and state.get('owned_active_processes') == 0 and not state.get('cleanup_error') and not state.get('final_verification_error') else 1

if __name__ == '__main__':
    raise SystemExit(main())
