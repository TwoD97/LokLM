"""Explicit, separately scheduled build/run of one synthetic production Quiz call.

--plan only constructs arguments. No subprocess, OS Job, compiler, model, fixture
DB unlock, or output-directory creation occurs on the plan path.
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
from preview_validation import (COMMON, Phase, build_context, job_api, run_owned,
                                sha, stage_runtime_dlls, validate_build_prerequisites)

ROOT = Path(__file__).resolve().parents[2]
MODEL_SHA = '00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4'
FIXTURE = 'docs/migration/evidence/quiz-diagnostic-r4-fixture/source-en.json'
FIXTURE_SHA = 'ca279508adefbac2ce3aa99fab6d8e8f7a28e23f9e2c7ae62899743875f96315'
OWN_SOURCES = (
    'native/crates/inference/examples/quiz_diagnostic.rs',
    'native/scripts/validate-quiz-diagnostic.py', 'native/scripts/preview_validation.py',
    'native/scripts/pinned_rust.py', FIXTURE,
    'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers/job_api.py',
)


def approved_manifest(directory, expected):
    path = directory / 'result.json'
    if sha(path) != expected:
        raise RuntimeError('Receipt differs from coordinator-approved immutable manifest')
    value = json.loads(path.read_text(encoding='utf-8'))
    if (value.get('state') != 'passed' or value.get('owned_processes_after_cleanup') != 0
            or value.get('source_unchanged') is not True):
        raise RuntimeError('Require passed, unchanged, fully released build')
    return value


def check_sources(pins):
    for path, digest in pins.items():
        candidate = (ROOT / path).resolve()
        if not candidate.is_relative_to(ROOT.resolve()) or sha(candidate) != digest:
            raise RuntimeError('Reviewed source changed: ' + path)


def reviewed_sources(commit):
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT, text=True, timeout=30,
                                       creationflags=subprocess.CREATE_NO_WINDOW).strip()
    if git('rev-parse', 'HEAD') != commit:
        raise RuntimeError('HEAD differs from explicitly reviewed new source commit')
    # The historic normal build only establishes the package configuration.
    # New inference changes require their own explicit reviewed commit and pins.
    git('diff', '--exit-code', commit, '--', 'native', FIXTURE, '.gitattributes')
    if git('ls-files', '--others', '--exclude-standard', '--', 'native', FIXTURE):
        raise RuntimeError('Untracked native inputs cannot be silently included in a reviewed build')
    paths = git('ls-tree', '-r', '--name-only', commit, '--', 'native').splitlines()
    pins = {path: sha(ROOT / path) for path in paths if (ROOT / path).is_file()}
    if 'native/crates/inference/src/llama.rs' not in pins:
        raise RuntimeError('Reviewed commit lacks inference source identity')
    pins.update({path: sha(ROOT / path) for path in OWN_SOURCES})
    return pins


def phases(context):
    # Keep the normal package root in resolution: inference-only roots can
    # change native dependencies/features and invalidate GPU parity evidence.
    args = (*COMMON, '-p', 'loklm-native', '-p', 'loklm-inference',
            '--no-default-features', '--features', 'loklm-native/gpu-cuda',
            '--bin', 'loklm-native', '--example', 'quiz_diagnostic')
    env = dict(context.env, RUSTUP_AUTO_INSTALL='0', RUSTUP_NO_UPDATE_CHECK='1')
    return (
        Phase('clippy', (context.cargo, 'clippy', *args, '--', '-D', 'warnings'), ROOT, env),
        Phase('build', (context.cargo, 'build', *args), ROOT, env),
    )


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=('build', 'run'))
    parser.add_argument('--build', type=Path, required=True,
                        help='Accepted normal build (build mode), diagnostic build (run mode)')
    parser.add_argument('--build-manifest-sha256', required=True)
    parser.add_argument('--source-commit', help='Explicit newly reviewed full commit; required for build mode')
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--model', type=Path)
    parser.add_argument('--registry-index', type=int)
    parser.add_argument('--layers', type=int, choices=(33,))
    parser.add_argument('--execute-model', action='store_true')
    parser.add_argument('--exclusive-gpu-slot', action='store_true',
                        help='Coordinator has scheduled the model slot; not an automated exclusivity proof')
    parser.add_argument('--plan', action='store_true')
    args = parser.parse_args(argv)
    if not re.fullmatch('[0-9a-f]{64}', args.build_manifest_sha256):
        raise ValueError('Explicit approved build receipt SHA256 required')
    build, output = args.build.absolute(), args.output.absolute()
    context = build_context(ROOT, os.environ, trunk=None)
    if args.mode == 'build':
        if not args.source_commit or not re.fullmatch('[0-9a-f]{40}', args.source_commit):
            raise ValueError('Build requires the newly reviewed full source commit')
        if args.execute_model or args.model is not None or args.registry_index is not None or args.layers is not None:
            raise ValueError('Build mode does not accept model enrollment/options')
        planned = phases(context)
        limit = 1800
    else:
        if (not args.execute_model or not args.exclusive_gpu_slot or args.model is None
                or not args.model.is_absolute() or args.model.name != 'Qwen3.5-4B-Q4_K_M.gguf'
                or args.registry_index is None or args.registry_index < 0 or args.layers != 33):
            raise ValueError('Explicit model enrollment, scheduled GPU slot, absolute pinned model, device and 33 layers required')
        env = dict(os.environ, LOKLM_QUIZ_DIAGNOSTIC_SUPERVISED='1')
        planned = (Phase('runtime', (str(output / 'quiz_diagnostic.exe'), str(args.model),
                                     str(args.registry_index), '33'), output, env),)
        limit = 600
    if args.plan:
        print(json.dumps(dict(plan_only=True, model_execution=False, compiler_execution=False,
                              requested_model_execution=args.mode == 'run',
                              phases=[dict(name=p.name, argv=p.argv, cwd=str(p.cwd)) for p in planned],
                              timeout_seconds=limit, affinity=3 if args.mode == 'build' else None,
                              build_manifest_sha256=args.build_manifest_sha256,
                              source_commit=args.source_commit,
                              model_sha256=MODEL_SHA, fixture_sha256=FIXTURE_SHA,
                              source_files=OWN_SOURCES,
                              environment_overrides=dict(context.overrides) if args.mode == 'build'
                              else {'LOKLM_QUIZ_DIAGNOSTIC_SUPERVISED': '1'}), indent=2))
        return 0

    output.mkdir()  # Fresh output only; never overwrite accepted/failed evidence.
    report = dict(state='preflight', mode=args.mode, model_execution=False,
                  diagnostic_capture_only=True, quiz_acceptance=False,
                  build_manifest_sha256=args.build_manifest_sha256, phases=[])
    pins = None
    try:
        parent = approved_manifest(build, args.build_manifest_sha256)
        if args.mode == 'build':
            if parent.get('normal_executable') is not True or parent.get('features') != ['gpu-cuda']:
                raise RuntimeError('Diagnostic must derive from approved normal CUDA build')
            pins = reviewed_sources(args.source_commit)
            report.update(source_sha256=pins, parent_source_commit=parent.get('source_commit'),
                          source_commit=args.source_commit, features=['gpu-cuda'], normal_package_root=True,
                          parent_provenance='normal package configuration only; new sources separately reviewed and pinned')
            if sha(ROOT / FIXTURE) != FIXTURE_SHA:
                raise RuntimeError('Retained r4 synthetic fixture changed')
            report['toolchain'] = validate_build_prerequisites(context)
            report.update(run_owned(planned, output, job_api(ROOT), limit=limit, affinity=3))
            if report['state'] == 'passed':
                executable = output / 'quiz_diagnostic.exe'
                shutil.copyfile(context.target / 'x86_64-pc-windows-msvc/release/examples/quiz_diagnostic.exe', executable)
                report['executable'] = dict(path=str(executable), sha256=sha(executable), bytes=executable.stat().st_size)
        else:
            if (parent.get('mode') != 'build' or parent.get('normal_package_root') is not True
                    or parent.get('features') != ['gpu-cuda']):
                raise RuntimeError('Require approved diagnostic build, not a normal app receipt')
            pins = dict(parent['source_sha256'])
            check_sources(pins)
            report['source_sha256'] = pins
            if sha(args.model) != MODEL_SHA or sha(ROOT / FIXTURE) != FIXTURE_SHA:
                raise RuntimeError('Model/fixture pin mismatch')
            executable = build / 'quiz_diagnostic.exe'
            if sha(executable) != parent['executable']['sha256']:
                raise RuntimeError('Diagnostic executable changed after approved build')
            shutil.copyfile(executable, output / executable.name)
            stage_runtime_dlls(output)
            report.update(executable=parent['executable'], model_sha256=MODEL_SHA,
                          model=str(args.model), registry_index=args.registry_index, layers=33,
                          gpu_slot='explicit coordinator enrollment; no independent exclusivity/performance claim',
                          runtime_dll_sha256={p.name: sha(p) for p in output.glob('*.dll')})
            report.update(run_owned(planned, output, job_api(ROOT), limit=limit,
                                    quiescent=True, model_execution=True))
            log = output / 'runtime.log'
            records = [json.loads(line) for line in log.read_text(encoding='utf-8', errors='replace').splitlines()
                       if line.startswith('{')] if log.exists() else []
            report['runtime_records'] = records
            if report['state'] == 'passed':
                if ([row.get('phase') for row in records] != ['input', 'loaded', 'diagnostic', 'complete']
                        or records[-1].get('calls') != 1):
                    raise RuntimeError('Missing complete single-call diagnostic')
                report['state'] = 'diagnostic_captured'
    except BaseException as error:
        report.update(state='failed', error=str(error))
    finally:
        if pins is not None:
            try:
                check_sources(pins)
                report['source_unchanged'] = True
            except BaseException as error:
                report.update(state='failed', source_unchanged=False, final_verification_error=str(error))
        (output / 'result.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
        print(json.dumps({k: v for k, v in report.items() if k not in ('runtime_records', 'source_sha256')}, indent=2))
    return 0 if report['state'] in ('passed', 'diagnostic_captured') else 1


if __name__ == '__main__':
    raise SystemExit(main())
