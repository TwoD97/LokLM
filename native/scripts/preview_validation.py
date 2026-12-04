"""Shared preview planning and owned Windows supervision; import/--plan never runs tools.

Extracted from the accepted Translation wrappers. Limits and command order are
retained; contexts and phase environments are immutable copies, not module knobs.
Only explicit non-plan CLI execution acquires a Job or verifies the compiler.
"""
from dataclasses import dataclass, field
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
from types import MappingProxyType
from typing import Mapping

from pinned_rust import BIN, VERSION, configure as pinned_rust

# Short target root: under the longer 2D-Base profile the old LokLM-build-cache
# path made CMake's MSBuild try-compile exceed the Windows path limit (MSB6003).
TARGET = Path('C:/Users/2D-Base/AppData/Local/lk/c1')
PACKAGE = Path('E:/LokLM-Releases/Windows-CUDA-Preview-20261129')
CUDA = Path('C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3')
VCVARS = Path('C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Auxiliary/Build/vcvars64.bat')
CLANG = Path('C:/Users/2D-Base/AppData/Local/LokLM-build-cache/tools/libclang-18.1.1/libclang-18.1.1.data/platlib/clang/native')
WASM_BINDGEN = 'C:/Users/2D-Base/AppData/Local/trunkrs/trunk/cache/wasm-bindgen-0.2.130'
TSX = 'file:///C:/Users/2D-Base/orca/workspaces/LokLM/loklm-rust-release/node_modules/tsx/dist/loader.mjs'
BUILD_LIMIT = 2400
NATIVE_LIMIT = 180
START_RAM = 6 * 1024**3
STOP_RAM = 5 * 1024**3
FORBIDDEN = ('CL', '_CL_', 'NVCC_APPEND_FLAGS', 'NVCC_PREPEND_FLAGS', 'NVCC_CCBIN',
             'GGML_CUDA_CCCL_VERSION', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS',
             'CARGO_BUILD_TARGET', 'GIT_CONFIG_COUNT', 'CFLAGS', 'CXXFLAGS', 'CPPFLAGS',
             'LDFLAGS', 'CUDAFLAGS', 'CMAKE_TOOLCHAIN_FILE', 'CMAKE_C_FLAGS',
             'CMAKE_CXX_FLAGS', 'CMAKE_C_FLAGS_RELEASE', 'CMAKE_CXX_FLAGS_RELEASE',
             'CMAKE_CUDA_FLAGS_RELEASE', 'TAURI_CONFIG', 'TAURI_ENV_TARGET_TRIPLE')
TRANSLATION_TESTS = ('organizer', 'settings', 'writing', 'language', 'translation',
                     'translation_documents', 'versioned_imports', 'document_revisions', 'scoped_retrieval')
QUIZ_TESTS = TRANSLATION_TESTS + ('quiz', 'quiz_store', 'document_library', 'conversations')
COMMON = ('--offline', '--locked', '--manifest-path', 'native/Cargo.toml',
          '--target', 'x86_64-pc-windows-msvc', '--release', '-j', '1')
NATIVE_ARGS = ('--offline', '--locked', '--manifest-path', 'native/Cargo.toml', '-p',
               'loklm-native', '--no-default-features', '--features', 'gpu-cuda',
               '--target', 'x86_64-pc-windows-msvc', '--release', '-j', '1')
ENGINE_ROOTS = ('-p', 'loklm-native', '-p', 'loklm-inference', '--lib', '--bin',
                'loklm-native', '--no-default-features', '--features', 'loklm-native/gpu-cuda')
STRICT = ('--', '-D', 'warnings')


def frozen(values):
    return MappingProxyType(dict(values))


@dataclass(frozen=True)
class BuildContext:
    root: Path
    cargo: str
    trunk: str | None
    env: Mapping[str, str] = field(repr=False)
    frontend_env: Mapping[str, str] = field(repr=False)
    overrides: Mapping[str, str]
    target: Path = TARGET

    def __post_init__(self):
        for name in ('env', 'frontend_env', 'overrides'):
            object.__setattr__(self, name, frozen(getattr(self, name)))


@dataclass(frozen=True)
class Phase:
    name: str
    argv: tuple
    cwd: Path
    env: Mapping[str, str] = field(repr=False)
    log_name: str | None = None

    def __post_init__(self):
        object.__setattr__(self, 'argv', tuple(self.argv))
        object.__setattr__(self, 'env', frozen(self.env))


def build_context(root, environ, *, trunk):
    """Pure construction: no compiler probe, prerequisites, output or Job access."""
    if any(key in environ for key in FORBIDDEN):
        raise RuntimeError('Unreviewed inherited compiler/network override')
    overrides = {
        'LIBCLANG_PATH': str(CLANG), 'CUDA_PATH': str(CUDA), 'CUDACXX': str(CUDA / 'bin/nvcc.exe'),
        'CMAKE_CUDA_COMPILER': str(CUDA / 'bin/nvcc.exe'),
        'CMAKE_GENERATOR': 'Visual Studio 17 2022', 'CMAKE_GENERATOR_PLATFORM': 'x64',
        'CMAKE_GENERATOR_TOOLSET': 'host=x64', 'CMAKE_CUDA_ARCHITECTURES': '120a-real',
        'CMAKE_CUDA_FLAGS': '--threads=1', 'CMAKE_MSVC_RUNTIME_LIBRARY': 'MultiThreadedDLL',
        'CMAKE_BUILD_PARALLEL_LEVEL': '1', 'CARGO_BUILD_JOBS': '1', 'CARGO_NET_OFFLINE': 'true',
        'CARGO_TARGET_DIR': str(TARGET), 'MSBUILDDISABLENODEREUSE': '1',
        'GIT_TERMINAL_PROMPT': '0', 'GIT_NO_LAZY_FETCH': '1',
        'GIT_CONFIG_COUNT': '1', 'GIT_CONFIG_KEY_0': 'protocol.allow', 'GIT_CONFIG_VALUE_0': 'never',
        'RUSTUP_TOOLCHAIN': VERSION, 'RUSTC': str(BIN / 'rustc.exe'),
        'RUSTDOC': str(BIN / 'rustdoc.exe'), 'RUST_TEST_THREADS': '1', 'NO_COLOR': 'true',
        'PATH': WASM_BINDGEN + ';' + str(BIN) + ';' + environ.get('PATH', ''),
    }
    env = dict(environ, **overrides)
    return BuildContext(Path(root), str(BIN / 'cargo.exe'), trunk, env,
                        dict(env, CARGO_TARGET_DIR=str(Path(root) / 'native/target')), overrides)


def build_phases(context, kind):
    if kind not in ('translation', 'quiz'):
        raise ValueError('Unknown preview kind')
    c = context
    tests = TRANSLATION_TESTS if kind == 'translation' else QUIZ_TESTS
    targets = tuple(arg for test in tests for arg in ('--test', test))
    phases = [
        Phase('core-' + kind + '-storage', (c.cargo, 'test', *COMMON, '-p', 'loklm-core', *targets), c.root, c.env),
        Phase('core-clippy', (c.cargo, 'clippy', *COMMON, '-p', 'loklm-core', *targets, *STRICT), c.root, c.env),
    ]
    if kind == 'quiz':
        phases += [Phase('ui-quiz-order', (c.cargo, 'test', *COMMON, '-p', 'loklm-ui', '--lib',
                                         'quiz_order::tests', '--', '--test-threads=1'), c.root, c.frontend_env)]
    # Keep both package roots: changing host feature unification can rebuild CUDA.
    phases += [
        Phase('inference-desktop-tests', (c.cargo, 'test', *COMMON, *ENGINE_ROOTS), c.root, c.env),
        Phase('inference-desktop-clippy', (c.cargo, 'clippy', *COMMON, *ENGINE_ROOTS, *STRICT), c.root, c.env),
        Phase('ui-clippy', (c.cargo, 'clippy', '--offline', '--locked', '-p', 'loklm-ui', '--all-targets',
                           '--target', 'wasm32-unknown-unknown', '-j', '1', *STRICT), c.root / 'native', c.frontend_env),
        Phase('wasm', (c.trunk, 'build', '--release', '--offline', '--locked'), c.root / 'native', c.frontend_env),
        Phase('desktop-clippy', (c.cargo, 'clippy', *NATIVE_ARGS, *STRICT), c.root, c.env),
        Phase('native', (c.cargo, 'build', *NATIVE_ARGS), c.root, c.env),
    ]
    return tuple(phases)


def build_plan(context, kind, output):
    # Never serialize inherited environment values (which may contain secrets).
    return {'plan_only': True, 'kind': kind, 'output': str(output), 'time_limit_seconds': BUILD_LIMIT,
            'affinity_mask': 3, 'start_ram_bytes': START_RAM, 'stop_ram_bytes': STOP_RAM,
            'model_execution': False, 'compiler_execution': False, 'environment_overrides': dict(context.overrides),
            'phases': [{'name': p.name, 'argv': p.argv, 'cwd': str(p.cwd),
                        'target_dir': p.env['CARGO_TARGET_DIR']} for p in build_phases(context, kind)],
            'fixture_preparation': 'Separate explicitly scheduled ignored test; not part of this build'}


def native_phase(root, kind, build, output, environ, *, node, fixture=None):
    if kind not in ('translation', 'quiz'):
        raise ValueError('Unknown preview kind')
    if kind == 'quiz' and fixture is None:
        raise ValueError('Quiz requires an explicitly prepared synthetic fixture')
    extra = (str(fixture),) if kind == 'quiz' else ()
    argv = (node, '--import', TSX, str(Path(root) / f'native/scripts/normal-{kind}.mjs'),
            str(build), *extra, str(Path(output) / 'ui'))
    env = dict(environ, **{f'LOKLM_{kind.upper()}_SUPERVISED': '1'})
    return Phase('native-acceptance', argv, Path(root), env, 'output.log')


def native_plan(phase, kind, output):
    return {'plan_only': True, 'kind': kind, 'output': str(output), 'command': phase.argv,
            'time_limit_seconds': NATIVE_LIMIT, 'start_ram_bytes': START_RAM, 'stop_ram_bytes': STOP_RAM,
            'environment_overrides': {f'LOKLM_{kind.upper()}_SUPERVISED': '1'},
            'model_execution': False, 'native_execution': False,
            'fixture_preparation': 'Not performed; Quiz uses the supplied seeded fixture'}


def sha(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def job_api(root):
    """Lazy OS binding import; neither wrapper import nor --plan loads it."""
    path = Path(root) / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers/job_api.py'
    spec = importlib.util.spec_from_file_location('preview_owned_job_api', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def thread_execution_state(flags):
    """Lazy Windows binding: no OS call during import or --plan."""
    import ctypes
    call = ctypes.WinDLL('kernel32', use_last_error=True).SetThreadExecutionState
    call.argtypes = [ctypes.c_uint32]
    call.restype = ctypes.c_uint32
    return int(call(flags))


def run_owned(phases, output, api, *, limit, affinity=None, quiescent=False, model_execution=False,
              execution_state=None):
    """One Job for all phases, with suspended admission and unconditional cleanup.

    Injectable low-level API/process/clock calls support synthetic contract tests.
    The caller creates a fresh output directory before entry.
    """
    report = {'state': 'starting', 'phases': [], 'model_execution': model_execution}
    started = time.monotonic()
    job = child = None
    previous_state = None
    change_state = execution_state or getattr(api, 'execution_state', thread_execution_state)
    try:
        previous_state = change_state(0x80000001)  # ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        if not previous_state:
            previous_state = None
            raise RuntimeError('SetThreadExecutionState acquisition failed')
        report['execution_state'] = {'requested_flags': 0x80000001, 'previous_flags': previous_state,
                                     'restored': False, 'prevents_manual_sleep': False}
        job = api.k.CreateJobObjectW(None, None)
        api.checked(job)
        if api.memory() < START_RAM:
            raise RuntimeError('Need 6 GiB free RAM before preview validation')
        limits = api.EXTENDED()
        limits.basic.flags = 0x2000 | (0x10 if affinity is not None else 0)
        if affinity is not None:
            limits.basic.affinity = affinity
        api.checked(api.k.SetInformationJobObject(job, 9, api.C.byref(limits), api.C.sizeof(limits)))
        for phase in phases:
            if (Path(output) / 'cancel').exists():
                raise RuntimeError('Coordinator cancelled this attempt; partial logs/cache retained')
            if not all(isinstance(arg, str) and arg for arg in phase.argv):
                raise RuntimeError('Required existing command missing: ' + phase.name)
            phase_start = time.monotonic()
            row = {'name': phase.name, 'argv': list(phase.argv), 'exit_code': None}
            report['phases'].append(row)
            with (Path(output) / (phase.log_name or phase.name + '.log')).open('wb') as log:
                child = subprocess.Popen(list(phase.argv), cwd=phase.cwd, env=dict(phase.env),
                                         stdout=log, stderr=subprocess.STDOUT, creationflags=0x4 | 0x08000000)
                try:
                    api.checked(api.k.AssignProcessToJobObject(job, int(child._handle)))
                    if api.n.NtResumeProcess(int(child._handle)) != 0:
                        raise RuntimeError('Cannot resume owned preview process')
                except BaseException:
                    child.kill()
                    child.wait(timeout=10)
                    raise
                while child.poll() is None:
                    if (Path(output) / 'cancel').exists():
                        raise RuntimeError('Coordinator cancelled this attempt; partial logs/cache retained')
                    if time.monotonic() - started > limit:
                        raise TimeoutError(f'{limit}-second preview limit reached')
                    if api.memory() < STOP_RAM:
                        raise RuntimeError('5 GiB free RAM stop floor reached')
                    time.sleep(.25)
            row.update(exit_code=child.returncode, elapsed_seconds=round(time.monotonic() - phase_start, 3))
            report['exit_code'] = child.returncode
            if child.returncode:
                raise RuntimeError(phase.name + ' failed; inspect retained log')
        if quiescent:
            deadline = time.monotonic() + 10
            while api.active(job) and time.monotonic() < deadline:
                time.sleep(.1)
            report['owned_processes_before_cleanup'] = api.active(job)
            if report['owned_processes_before_cleanup']:
                raise RuntimeError('Owned application descendants remained after command exit')
        report['state'] = 'passed'
    except BaseException as exc:
        report.update(state='failed', error=str(exc))
    finally:
        cleanup_errors = []
        try:
            if job:
                api.checked(api.k.TerminateJobObject(job, 126))
        except BaseException as exc:
            cleanup_errors.append(str(exc))
        try:
            if child is not None:
                child.wait(timeout=10 if quiescent else 20)
            if job:
                deadline = time.monotonic() + 10
                while api.active(job) and time.monotonic() < deadline:
                    time.sleep(.1)
                report['owned_processes_after_cleanup'] = api.active(job)
        except BaseException as exc:
            cleanup_errors.append(str(exc))
        finally:
            if job:
                try:
                    api.checked(api.k.CloseHandle(job))
                except BaseException as exc:
                    cleanup_errors.append(str(exc))
            if not job:
                report['owned_processes_after_cleanup'] = 0
            # Same supervising thread; restore only after the owned Job is closed.
            if previous_state is not None:
                try:
                    if not change_state(previous_state):
                        raise RuntimeError('SetThreadExecutionState restoration failed')
                    report['execution_state']['restored'] = True
                except BaseException as exc:
                    cleanup_errors.append(str(exc))
        if cleanup_errors:
            report['cleanup_errors'] = cleanup_errors
        if cleanup_errors or report.get('owned_processes_after_cleanup', 1):
            report['state'] = 'failed'
        report['elapsed_seconds'] = round(time.monotonic() - started, 3)
    return report


def validate_build_prerequisites(context):
    # Only explicit execution reaches this compiler identity probe. The old
    # unused stable-cargo prerequisite is replaced by the actually pinned tools.
    for path in (VCVARS, CUDA / 'bin/nvcc.exe', CLANG / 'libclang.dll'):
        if not path.is_file():
            raise RuntimeError('Existing prerequisite missing: ' + str(path))
    checked_env = dict(context.env)
    checked_env['PATH'] = ''  # configure's PATH mutation is local; identity is what is checked.
    toolchain = pinned_rust(checked_env)
    if toolchain['cargo'] != context.cargo:
        raise RuntimeError('Pinned cargo differs from planned command')
    return toolchain


def run_build(context, kind, output):
    output = Path(output)
    output.mkdir()
    report = {'state': 'preflight', 'phases': [], 'model_execution': False,
              'features': ['gpu-cuda'], 'normal_executable': True,
              'cuda_architectures': context.env['CMAKE_CUDA_ARCHITECTURES']}
    before = old_sha = None
    paths = []
    started = time.monotonic()
    try:
        report['toolchain'] = validate_build_prerequisites(context)
        report['source_commit'] = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=context.root, text=True).strip()
        tracked = subprocess.check_output(['git', 'ls-files', 'native'], cwd=context.root, text=True).splitlines()
        paths = [context.root / p for p in tracked if (context.root / p).is_file()]
        paths += sorted((context.root / 'src/renderer/src').rglob('*.css'))
        if kind == 'quiz':
            paths += [context.root / 'docs/migration/evidence' / relative for relative in (
                'quiz-reference-20261201/fixture.json',
                'quiz-ui-reference-20261201/fixture.json',
                'quiz-workspace-reference-20261201-r2/original-quiz.db')]
        before = {str(p.relative_to(context.root)): sha(p) for p in paths}
        report['source_sha256'] = before
        old_sha = sha(PACKAGE / 'loklm-native.exe')
        if (context.root / 'native/dist').exists():
            shutil.copytree(context.root / 'native/dist', output / 'previous-dist')
        report.update(run_owned(build_phases(context, kind), output, job_api(context.root),
                                limit=BUILD_LIMIT, affinity=3))
        if report['state'] == 'passed':
            built = context.target / 'x86_64-pc-windows-msvc/release/loklm-native.exe'
            shutil.copyfile(built, output / 'loklm-native.exe')
            report['executable'] = {'path': str(output / 'loklm-native.exe'), 'sha256': sha(built), 'bytes': built.stat().st_size}
            report['dist_sha256'] = {p.name: sha(p) for p in (context.root / 'native/dist').iterdir() if p.is_file()}
    except BaseException as exc:
        report.update(state='failed', error=str(exc))
    finally:
        try:
            if before is not None:
                report['source_unchanged'] = before == {str(p.relative_to(context.root)): sha(p) for p in paths}
            if old_sha is not None:
                report['previous_preview_unchanged'] = old_sha == sha(PACKAGE / 'loklm-native.exe')
            if report.get('source_unchanged') is not True or report.get('previous_preview_unchanged') is not True:
                report['state'] = 'failed'
        except BaseException as exc:
            report.update(state='failed', final_verification_error=str(exc))
        report['elapsed_seconds'] = round(time.monotonic() - started, 3)
        (output / 'result.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
        print(json.dumps(report, indent=2))
    return 0 if report['state'] == 'passed' else 1


def stage_runtime_dlls(build):
    manifest = json.loads((PACKAGE / 'package-report.json').read_text())
    for row in manifest['files']:
        if not row['path'].lower().endswith('.dll'):
            continue
        source, target = PACKAGE / row['path'], Path(build) / row['path']
        if sha(source) != row['sha256']:
            raise RuntimeError('Historical runtime DLL changed')
        if not target.exists():
            with source.open('rb') as src, target.open('xb') as dst:
                shutil.copyfileobj(src, dst)
        if sha(target) != row['sha256']:
            raise RuntimeError('Runtime DLL does not match accepted preview')


def run_native(phase, build, output, *, model_execution=False, limit=NATIVE_LIMIT, source_pins=None):
    output = Path(output)
    output.mkdir()
    report = {'state': 'starting', 'model_execution': model_execution, 'command': list(phase.argv)}
    source_pins = dict(source_pins or {})
    if source_pins:
        report['harness_source_sha256'] = source_pins
    try:
        if any(sha(phase.cwd / path) != digest for path, digest in source_pins.items()):
            raise RuntimeError('Harness source changed before native admission')
        stage_runtime_dlls(build)
        report.update(run_owned((phase,), output, job_api(phase.cwd), limit=limit,
                                quiescent=True, model_execution=model_execution))
    except BaseException as exc:
        report.update(state='failed', error=str(exc))
    if source_pins:
        try:
            after = {path: sha(phase.cwd / path) for path in source_pins}
            report.update(harness_source_sha256_after=after, harness_source_unchanged=after == source_pins)
            if after != source_pins:
                report.update(state='failed', source_error='Harness source changed during native acceptance')
        except BaseException as exc:
            report.update(state='failed', harness_source_unchanged=False, source_error=str(exc))
    (output / 'supervisor.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(report, indent=2))
    return 0 if report['state'] == 'passed' else 1
