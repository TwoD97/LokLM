"""Record passed build and static DLL inputs; prepare (do not run) bounded GPU test."""
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
RELEASE = ROOT.parent/'loklm-rust-release'
BUILD = ROOT/'native/artifacts/gpu-document-build-20261125-attempt4'
HERE = ROOT/'native/artifacts/gpu-document-runtime-20261125-attempt1'
OLD = RELEASE/'native/artifacts/gpu-desktop-ui-20261122-r2'


def sha(p):
    with p.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def entry(p):
    p = p.resolve(strict=True)
    return dict(path=str(p), bytes=p.stat().st_size, sha256=sha(p))


def write(p, v):
    assert not p.exists(), str(p)
    p.write_text(json.dumps(v, indent=2)+'\n')


state = json.loads((BUILD/'status.json').read_text())
assert state['state']=='complete' and state['exit_code']==0 and state['owned_active_processes']==0
assert not any(state.get(k) for k in ('error','cleanup_error','final_verification_error'))
assert all(state[k] for k in ('source_unchanged','dist_unchanged','historical_artifacts_unchanged','generated_configuration_checked'))
normal_state=json.loads((ROOT/'native/artifacts/gpu-document-normal-build-20261125-attempt1/status.json').read_text())
assert normal_state['state']=='complete' and normal_state['exit_code']==0 and normal_state['owned_active_processes']==0
assert not any(normal_state.get(k) for k in ('error','cleanup_error','final_verification_error'))
assert normal_state['features']==['gpu-cuda'] and normal_state['normal_executable'] is True
normal=normal_state['preserved_executable']
assert entry(Path(normal['path']))==normal
assert not HERE.exists()
HERE.mkdir()
exe = Path(state['preserved_executable']['path'])
assert entry(exe)==state['preserved_executable']
manifest = dict(schema=1, executable=str(exe), bytes=exe.stat().st_size, sha256=sha(exe),
                sourceCommit=state['source_head'], sourceState='uncommitted reviewed document-revision integration; exact build admission controls source',
                features=['gpu-cuda','ui-test'], compiledGpuBackend='cuda', normalExecutable=False,
                runtimeExecuted=False, fullOriginalParity=False, normalArtifact=normal, sourceAdmission=entry(BUILD/'admission.json'),
                buildEvidence=[entry(BUILD/n) for n in ('status.json','build.log','supervise.py')])
write(HERE/'manifest.json', manifest)
# Reuse only the reviewed static PE inspection implementation, not its old build
# selection/admission. This loads Python helpers, never the target EXE/CUDA DLL.
prep=(RELEASE/'native/artifacts/cuda-desktop-ui-20261122-attempt1/prepare_runtime.py').read_text()
block=prep[prep.index('    # Inspect PE imports'):prep.index('    # Existing installed packages')]
block='\n'.join(line[4:] if line.startswith('    ') else line for line in block.splitlines())
assert not list(Path(normal['path']).parent.glob('*.dll')), 'Review normal executable local DLL overrides before runtime'
block=block.replace("queue = [exe, CUDA/", "queue = [exe, Path(normal['path']), CUDA/")
import re
import subprocess
CUDA=Path('C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3/bin/x64')
SYSTEM=Path('C:/Windows/System32'); WINDOWS=Path('C:/Windows')
DUMPBIN=Path('C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/MSVC/14.44.35207/bin/Hostx64/x64/dumpbin.exe')
DEST=exe.parent; artifact=entry(exe)
exec(compile(block, 'reviewed-static-PE-inspection', 'exec'))
prior=json.loads((OLD/'admission.json').read_text())
for item in prior['dependency_inputs']:
    assert entry(Path(item['path']))==item
fixed=json.loads((OLD/'fixed-inputs.json').read_text())
fixed['harness']=entry(ROOT/'native/scripts/gpu-document-revisions.mjs')
fixed['models']=[p for p in fixed['models'] if p['kind']!='qwen_embedding']
write(HERE/'fixed-inputs.json', fixed)
admission=dict(version='loklm-gpu-desktop-ui-admission-v1',ready=True,**fixed,
               build_manifest=entry(HERE/'manifest.json'),executable=entry(exe),source_commit=state['source_head'],
               dll_review=entry(DEST/'dll-review.json'),dll_files=review['files'],dependency_inputs=prior['dependency_inputs']+[normal])
write(HERE/'admission.json', admission)
for name in ('job_api.py','timing_telemetry.py'):
    shutil.copyfile(OLD/name,HERE/name)
supervisor=(OLD/'supervise.py').read_text()
supervisor=supervisor.replace("FIXED_SHA = 'f8f495e8e099dab9b3de764eeba143c03e21df50a3099f8caeb284e0a0f0195b'", "FIXED_SHA = '"+sha(HERE/'fixed-inputs.json')+"'")
supervisor=supervisor.replace("ROOT/'native/scripts/gpu-runtime-ui.mjs'", "ROOT/'native/scripts/gpu-document-revisions.mjs'")
# Preserve explicit Windows environment names with case-independent lookup.
begin=supervisor.index('        env={key:os.environ[key]')
end=supervisor.index('        remaining_seconds =',begin)
supervisor=supervisor[:begin]+'''        wanted=('SystemRoot','SystemDrive','WINDIR','TEMP','TMP','USERPROFILE','LOCALAPPDATA','APPDATA','ProgramFiles','ProgramFiles(x86)','ProgramW6432','PROGRAMDATA','ALLUSERSPROFILE')
        inherited={key.upper():value for key,value in os.environ.items()}
        env={key:inherited[key.upper()] for key in wanted if key.upper() in inherited}
        assert env.get('SystemRoot','').lower().replace('\\\\','/')=='c:/windows'
        assert env.get('SystemDrive')=='C:'
''' + supervisor[end:]
supervisor=supervisor.replace('    return build\n', '''    source_plan_path=exact(build['sourceAdmission'])
    source_plan=strict_json(source_plan_path.read_bytes())
    for item in source_plan['source_files']:
        exact({'path':str(ROOT/item['path']), 'bytes':item['bytes'], 'sha256':item['sha256']})
    return build
''')
supervisor=supervisor.replace("assert observed['modelPins']==expected_models and observed['phases'] and observed['fullOriginalParity'] is False", "assert observed['modelPins']==expected_models and len(observed['phases'])==5 and len(observed['answers'])==3 and observed['fullOriginalParity'] is False\n        assert observed['normalExecutableSha256']==build['normalArtifact']['sha256']")
compile(supervisor,str(HERE/'supervise.py'),'exec')
(HERE/'supervise.py').write_text(supervisor)
print(json.dumps(dict(manifest=str(HERE/'manifest.json'),admission_sha256=sha(HERE/'admission.json'),runtime_started=False)))
