"""Bounded pinned-model Translation smoke. Explicit arguments; no download or training."""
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
sys.path.insert(0, str(ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'))
from job_api import C, EXTENDED, active, checked, k, memory, n


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--model', type=Path, required=True)
    parser.add_argument('--registry-index', type=int, required=True)
    parser.add_argument('--after-build', type=Path, required=True)
    args = parser.parse_args()
    if not args.model.is_absolute() or args.registry_index < 0:
        raise ValueError('Explicit absolute model and nonnegative registry index required')
    parent = json.loads((args.after_build / 'result.json').read_text())
    if parent['state'] != 'passed' or parent['owned_processes_after_cleanup'] != 0:
        raise RuntimeError('Translation build must pass and release all owned processes first')
    for path, digest in parent['source_sha256'].items():
        if sha(ROOT / path) != digest:
            raise RuntimeError('Source changed after normal build: ' + path)
    model_sha = sha(args.model)
    if model_sha != '00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4':
        raise RuntimeError('Model does not match the existing local Qwen4B pin')
    output = args.output.absolute()
    output.mkdir()
    spec = importlib.util.spec_from_file_location('previous_native_build',
        ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/normal-build/supervise.py')
    previous = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(previous)
    env = dict(os.environ)
    env.update(previous.configuration())
    tools = pinned_rust(env)
    env.update(CARGO_BUILD_JOBS='1', RUST_TEST_THREADS='1', CMAKE_BUILD_PARALLEL_LEVEL='1',
               LOKLM_TRANSLATION_GPU_SUPERVISED='1')
    sources = {**parent['source_sha256'],
               'native/crates/inference/Cargo.toml': sha(ROOT / 'native/crates/inference/Cargo.toml'),
               'native/crates/inference/examples/translation.rs': sha(ROOT / 'native/crates/inference/examples/translation.rs')}
    report = dict(state='preflight', model_execution=False, phases=[], source_sha256=sources,
                  model_sha256=model_sha, registry_index=args.registry_index, layers=33,
                  model=str(args.model), toolchain=tools)
    job = k.CreateJobObjectW(None, None)
    checked(job)
    child = None
    started = time.monotonic()
    try:
        if memory() < 8 * 1024**3:
            raise RuntimeError('Need 8 GiB free host RAM')
        limits = EXTENDED()
        limits.basic.flags = 0x2000 | 0x10
        limits.basic.affinity = 3
        checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
        common = ['--offline', '--locked', '--manifest-path', 'native/Cargo.toml',
                  '-p', 'loklm-native', '-p', 'loklm-inference', '--no-default-features',
                  '--features', 'loklm-native/gpu-cuda', '--bin', 'loklm-native',
                  '--target', 'x86_64-pc-windows-msvc', '--release', '--example', 'translation', '-j', '1']
        commands = [('clippy', [tools['cargo'], 'clippy', *common, '--', '-D', 'warnings']),
                    ('build', [tools['cargo'], 'build', *common])]
        for phase in ['clippy', 'build', 'runtime']:
            if phase == 'runtime':
                # WDDM reports ordinary desktop applications as C+G with N/A
                # per-process memory. Preserve that inventory, but do not equate
                # every desktop process with a training/inference workload.
                check = subprocess.run(['C:/Windows/System32/nvidia-smi.exe',
                    '--query-compute-apps=pid,used_memory', '--format=csv,noheader,nounits'],
                    capture_output=True, text=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW)
                report['gpu_process_preflight'] = dict(exit_code=check.returncode, output=check.stdout.strip())
                if check.returncode:
                    raise RuntimeError('GPU process inventory failed')
                capacity = subprocess.run(['C:/Windows/System32/nvidia-smi.exe',
                    '--query-gpu=index,name,memory.free,utilization.gpu', '--format=csv,noheader,nounits'],
                    capture_output=True, text=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW)
                report['gpu_capacity_preflight'] = dict(exit_code=capacity.returncode, output=capacity.stdout.strip())
                rows = [line.split(',') for line in capacity.stdout.splitlines() if line.strip()]
                # Current supervised fixture supports the single installed GPU.
                # Registry identity/admission is separately validated by the loader.
                if capacity.returncode or len(rows) != 1 or len(rows[0]) != 4 or int(rows[0][2]) < 12288:
                    raise RuntimeError('Need one inventoried GPU with at least 12 GiB free VRAM')
                workload = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command',
                    "@(Get-CimInstance Win32_Process | Where-Object { "
                    "$_.Name -match '^(ollama|llama-server|vllm|loklm-native|writing|translation)\\.exe$' -or "
                    "($_.Name -match '^python(w)?\\.exe$' -and $_.CommandLine -match "
                    "'train_lora|recover_deltanet|hf_runner|vllm') }).Count"],
                    capture_output=True, text=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW)
                if workload.returncode or workload.stdout.strip() != '0':
                    raise RuntimeError('Another known model workload exists or process check failed')
                report['known_windows_model_workloads'] = 0
                report['exclusive_gpu_performance_measurement'] = False
                wsl = subprocess.run(['wsl.exe', '-e', 'pgrep', '-af',
                    'training[.]train_lora|training[.]macro_v3[.]recover_deltanet|training[.]eval[.]hf_runner'],
                    capture_output=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW)
                if wsl.returncode != 1:
                    raise RuntimeError('Training/evaluator is still running or WSL process check failed')
                built = previous.TARGET / 'x86_64-pc-windows-msvc/release/examples/translation.exe'
                executable = output / 'translation.exe'
                shutil.copyfile(built, executable)
                package = Path('E:/LokLM-Releases/Windows-CUDA-Preview-20261129')
                dlls = []
                for row in json.loads((package / 'package-report.json').read_text())['files']:
                    if row['path'].lower().endswith('.dll'):
                        source = package / row['path']
                        if sha(source) != row['sha256']:
                            raise RuntimeError('Historical runtime DLL changed')
                        shutil.copyfile(source, output / row['path'])
                        dlls.append(row)
                report.update(executable=dict(path=str(executable), sha256=sha(executable), bytes=executable.stat().st_size), dlls=dlls)
                command = [str(executable), str(args.model), str(args.registry_index), '33']
                report['model_execution'] = True
            else:
                command = next(command for name, command in commands if name == phase)
            phase_start = time.monotonic()
            with (output / (phase + '.log')).open('xb') as log:
                child = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                         creationflags=0x4 | 0x08000000)
                try:
                    checked(k.AssignProcessToJobObject(job, int(child._handle)))
                    if n.NtResumeProcess(int(child._handle)) != 0:
                        raise RuntimeError('Cannot resume owned process')
                except BaseException:
                    child.kill(); child.wait(timeout=10)
                    raise
                while child.poll() is None:
                    if time.monotonic() - started > 1800 or (phase == 'runtime' and time.monotonic() - phase_start > 600):
                        raise TimeoutError('30-minute build / 10-minute runtime bound')
                    if memory() < 5 * 1024**3:
                        raise RuntimeError('Host free memory below 5 GiB')
                    time.sleep(.25)
            report['phases'].append(dict(name=phase, argv=command, exit_code=child.returncode,
                                        elapsed_seconds=round(time.monotonic() - phase_start, 3)))
            if child.returncode:
                raise RuntimeError(phase + ' failed; preserve exact log, no retry')
        records = [json.loads(line) for line in (output / 'runtime.log').read_text().splitlines() if line.startswith('{')]
        if not records or records[-1].get('phase') != 'complete' or records[-1]['translations'] != 5:
            raise RuntimeError('Missing complete five-case runtime report')
        report['runtime_records'] = records
        report.update(state='smoke_passed_quality_review_pending', full_parity=False)
    except BaseException as error:
        report.update(state='failed', error=str(error))
    finally:
        report['owned_processes_before_cleanup'] = active(job)
        checked(k.TerminateJobObject(job, 126))
        if child is not None:
            child.wait(timeout=20)
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        report['owned_processes_after_cleanup'] = active(job)
        checked(k.CloseHandle(job))
        report['source_unchanged'] = all(sha(ROOT / path) == digest for path, digest in sources.items())
        if report['owned_processes_after_cleanup'] or not report['source_unchanged']:
            report['state'] = 'failed'
        report['elapsed_seconds'] = round(time.monotonic() - started, 3)
        (output / 'result.json').write_text(json.dumps(report, indent=2) + '\n')
        print(json.dumps({key: value for key, value in report.items() if key not in ('runtime_records', 'source_sha256', 'dlls')}, indent=2))
    return 0 if report['state'] == 'smoke_passed_quality_review_pending' else 1


if __name__ == '__main__':
    raise SystemExit(main())
