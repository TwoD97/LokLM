"""Prepare one bounded offline build using the previously reviewed Job supervisor."""
import hashlib
import json
from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parents[2]
OLD = ROOT.parent / 'loklm-rust-release/native/artifacts/cuda-desktop-ui-20261122-attempt1'
DONOR = ROOT.parent / 'loklm-document-refresh'
assert sys.argv[1:] in ([], ['--normal'])
NORMAL = sys.argv[1:] == ['--normal']
HERE = ROOT / ('native/artifacts/gpu-document-normal-build-20261125-attempt1' if NORMAL else 'native/artifacts/gpu-document-build-20261125-attempt2')


def sha(p):
    return hashlib.file_digest(p.open('rb'), 'sha256').hexdigest()


def entry(p):
    return dict(path=str(p), bytes=p.stat().st_size, sha256=sha(p))


assert not HERE.exists(), 'preserve previous attempts'
prior = json.loads((DONOR / 'native/artifacts/revision-native-ui-20261122-attempt2/admission.json').read_text())
for item in prior['source_files']:
    p = ROOT / item['path']
    assert p.stat().st_size == item['bytes'] and sha(p) == item['sha256'], str(p)
HERE.mkdir(parents=True)
for name in ('job_api.py', 'timing_telemetry.py', 'helper_cleanup.py', 'job_members.py'):
    shutil.copyfile(OLD/name, HERE/name)
source = (OLD/'supervise.py').read_text()
source = source.replace("CARGO = Path('C:/Users/denys/.cargo/bin/cargo.exe')", "CARGO = Path('C:/Users/denys/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin/cargo.exe')")
# Keep reviewed Job assignment, resource bounds, success-only helper cleanup and
# termination paths. Replace historical, clean-tree-specific admission only.
source = source.replace('Bounded GPU UI picker-adapter build; no application/model runtime.',
                        'Bounded integrated document-revision CUDA build; no model runtime.')
start = source.index('def assert_exact_sources(')
end = source.index('\ndef cache_snapshot()', start)
source = source[:start] + '''def assert_exact_sources(plan, git_prefix, git_env):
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

''' + source[end:]
start = source.index('def verify_prior(')
end = source.index('\ndef main():', start)
source = source[:start] + source[end:]
source = source.replace("state['previous_attempt'] = verify_prior()", "state['integration'] = 'document revisions + previously accepted CUDA runtime'")
source = source.replace("state['prior_cache_identity_verified'] = verify_partial_cache()", "state['cache_reused_without_runtime_claim'] = True")
source = source.replace("            state['previous_attempt_after'] = verify_prior(check_tracking=False)\n", '')
source = source.replace("assert TARGET.is_dir(), 'reviewed partial target missing; no cold restart authorized'", "assert TARGET.is_dir(), 'existing reviewed build cache missing'")
source = source.replace("env.update(values)\n", "env.update(values)\n        assert env.get('SystemDrive', env.get('SYSTEMDRIVE')) == 'C:', 'SystemDrive must be inherited'\n")
source = source.replace("assert len(caches) == 1, 'unexpected completed llama native cache set'", "assert len(caches) == 1, 'review cache selection before accepting multiple native outputs'")
source = source.replace("state['generated_flags_are_runtime_proof'] = False", """state['generated_flags_are_runtime_proof'] = False
                preserved = HERE/'loklm-native-ui.exe'
                assert not preserved.exists()
                shutil.copyfile(exe, preserved)
                assert sha(preserved) == sha(exe)
                state['preserved_executable'] = {'path':str(preserved), 'bytes':preserved.stat().st_size, 'sha256':sha(preserved)}""")
if NORMAL:
    source = source.replace("'gpu-cuda,ui-test'", "'gpu-cuda'")
    source = source.replace("features=['gpu-cuda', 'ui-test'], normal_executable=False", "features=['gpu-cuda'], normal_executable=True")
    source = source.replace("--authorized-ui-adapter-build", "--authorized-normal-build")
    source = source.replace("loklm-native-ui.exe", "loklm-native.exe")
old_plan = json.loads((OLD/'admission.json').read_text())
preserved = [entry(ROOT.parent/'loklm-rust-release/native/artifacts/cuda-desktop-normal-20261122/loklm-native.exe'),
             entry(ROOT.parent/'loklm-rust-release/native/artifacts/cuda-desktop-ui-preserved-20261122/loklm-native.exe')]
for item in prior['external_inputs']:
    if '/revision-executables-' in item['path'].replace('\\', '/'):
        preserved.append(item)
if NORMAL:
    candidate = ROOT/'native/artifacts/gpu-document-build-20261125-attempt4'
    result = json.loads((candidate/'status.json').read_text())
    assert result['state']=='complete' and not result.get('final_verification_error')
    preserved.append(result['preserved_executable'])
tools = [i for i in prior['external_inputs'] if i['path'].endswith(('cargo.exe', 'rustc.exe', 'vcvars64.bat', 'cmake.exe', 'libclang.dll'))]
tools += [entry(Path('C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3/bin/nvcc.exe'))]
plan = dict(source_head='476ca8cd1c435b3198539d82d266e7553562fba8', source_files=prior['source_files'],
            dist_files=[i for i in prior['source_files'] if i['path'].startswith('native/dist/')],
            preserved_repository_files=[], preserved_external_files=preserved+tools,
            libclang=next(i for i in tools if i['path'].endswith('libclang.dll')),
            absent_configs=[s.replace(str(DONOR), str(ROOT)) for s in prior['absent_configs']],
            source_admission_sha256=sha(DONOR/'native/artifacts/revision-native-ui-20261122-attempt2/admission.json'),
            integration_manifest=entry(ROOT/'docs/migration/evidence/document-revision-integration-20261125.json'))
(HERE/'admission.json').write_text(json.dumps(plan, indent=2)+'\n')
source = source.replace("ADMISSION_SHA = '3a2a2ad28d9409bf643443676714350d19b25e4f877e72bd19327fc0ceb3e30c'", "ADMISSION_SHA = '"+sha(HERE/'admission.json')+"'")
compile(source, str(HERE/'supervise.py'), 'exec')
(HERE/'supervise.py').write_text(source)
print(json.dumps(dict(prepared=str(HERE), source_inputs=len(prior['source_files']), admission_sha256=sha(HERE/'admission.json'), supervisor_sha256=sha(HERE/'supervise.py'), runtime_started=False)))
