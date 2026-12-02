"""Explicit real-model normal Quiz acceptance; --plan performs no runtime work."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import sys

sys.dont_write_bytecode = True
from preview_validation import Phase, run_native, sha

ROOT = Path(__file__).resolve().parents[2]
MODEL_SHA = '00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4'
HARNESS_SOURCES = (
    'native/scripts/supervise-quiz-gpu.py', 'native/scripts/normal-quiz-gpu.mjs',
    'native/scripts/quiz-gpu-assertions.mjs', 'native/scripts/quiz_model_picker.py',
    'native/scripts/preview_validation.py', 'native/scripts/pinned_rust.py',
    'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers/job_api.py',
)


def approved_build(build, manifest_sha256):
    # HEAD and source_unchanged alone do not prove a clean build. The coordinator
    # approves this immutable receipt, including its actual source_sha256 map.
    raw = (build / 'result.json').read_bytes()
    if hashlib.sha256(raw).hexdigest() != manifest_sha256:
        raise RuntimeError('Build manifest differs from explicitly approved SHA256')
    return json.loads(raw.decode('utf-8'))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('build', 'fixture', 'output', 'model'):
        parser.add_argument('--' + name, required=True, type=Path)
    parser.add_argument('--registry-index', required=True, type=int)
    parser.add_argument('--source-commit', required=True)
    parser.add_argument('--build-manifest-sha256', required=True)
    parser.add_argument('--seconds', default=1200, type=int)
    parser.add_argument('--plan', action='store_true')
    args = parser.parse_args(argv)
    if not args.model.is_absolute() or args.model.name != 'Qwen3.5-4B-Q4_K_M.gguf':
        raise ValueError('Absolute existing Qwen4B path required; no search/download')
    if args.registry_index < 0 or not 120 <= args.seconds <= 1800:
        raise ValueError('Explicit nonnegative device and 120..1800 second bound required')
    if not re.fullmatch('[0-9a-f]{40}', args.source_commit):
        raise ValueError('Explicit full reviewed build source commit required')
    if not re.fullmatch('[0-9a-f]{64}', args.build_manifest_sha256):
        raise ValueError('Explicit approved build-manifest SHA256 required')
    build, fixture, output = (getattr(args, key).absolute() for key in ('build', 'fixture', 'output'))
    overrides = dict(LOKLM_QUIZ_GPU_SUPERVISED='1', LOKLM_QUIZ_GPU_SECONDS=str(args.seconds),
                     LOKLM_QUIZ_PICKER_PYTHON=sys.executable, LOKLM_QUIZ_GPU_SOURCE_COMMIT=args.source_commit,
                     LOKLM_QUIZ_GPU_BUILD_MANIFEST_SHA256=args.build_manifest_sha256)
    phase = Phase('quiz-real-model', (shutil.which('node'), str(ROOT / 'native/scripts/normal-quiz-gpu.mjs'),
                  str(build), str(fixture), str(output / 'ui'), str(args.model), str(args.registry_index)),
                  ROOT, dict(os.environ, **overrides), 'output.log')
    if args.plan:
        print(json.dumps(dict(plan_only=True, model_execution=False, requested_model_execution=True,
                              native_execution=False, compiler_execution=False, argv=phase.argv,
                              model_sha256=MODEL_SHA, registry_index=args.registry_index,
                              approved_build_manifest_sha256=args.build_manifest_sha256, harness_sources=HARNESS_SOURCES,
                              timeout_seconds=args.seconds + 45, environment_overrides=overrides), indent=2))
        return 0
    # No Rust probe/build or model runtime until all artifact checks pass.
    report = approved_build(build, args.build_manifest_sha256)
    if (report.get('state') != 'passed' or report.get('owned_processes_after_cleanup') != 0
            or report.get('normal_executable') is not True or report.get('features') != ['gpu-cuda']
            or report.get('source_commit') != args.source_commit or report.get('source_unchanged') is not True):
        raise RuntimeError('Require passed, released normal CUDA build')
    if sha(build / 'loklm-native.exe') != report['executable']['sha256'] or sha(args.model) != MODEL_SHA:
        raise RuntimeError('Executable or pinned Qwen4B hash mismatch')
    for forbidden in ('LOKLM_NATIVE_TEST_MODELS_DIR', 'LOKLM_NATIVE_TEST_PICK_FILE', 'LOKLM_TEST_GENERATION'):
        if forbidden in os.environ:
            raise RuntimeError('Picker/generation adapter environment forbidden: ' + forbidden)
    source_pins = {path: sha(ROOT / path) for path in HARNESS_SOURCES}
    return run_native(phase, build, output, model_execution=True, limit=args.seconds + 45, source_pins=source_pins)


if __name__ == '__main__':
    raise SystemExit(main())
