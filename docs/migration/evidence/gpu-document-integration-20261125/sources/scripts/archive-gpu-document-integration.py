"""Archive exact accepted synthetic evidence without vaults, models or user data."""
import hashlib
import json
from pathlib import Path
import shutil

ROOT=Path(__file__).resolve().parents[2]
OUT=ROOT/'docs/migration/evidence/gpu-document-integration-20261125'
BUILD=ROOT/'native/artifacts/gpu-document-build-20261125-attempt4'
NORMAL=ROOT/'native/artifacts/gpu-document-normal-build-20261125-attempt1'
RUNTIME=ROOT/'native/artifacts/gpu-document-runtime-20261125-attempt1'
RUN=RUNTIME/'run-9c1e4ee42f4548d781b468a1accd0db5'
REPORT=ROOT/'native/artifacts/native-ui-gpu-runtime-H9Vwz1/result.json'

def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def read(p):return json.loads(p.read_text())

assert not OUT.exists()
for p in (BUILD,NORMAL):
    s=read(p/'status.json')
    assert s['state']=='complete' and s['exit_code']==0 and s['owned_active_processes']==0
    assert all(s[k] for k in ('source_unchanged','dist_unchanged','historical_artifacts_unchanged','generated_configuration_checked'))
    assert not any(s.get(k) for k in ('error','cleanup_error','final_verification_error'))
    e=s['preserved_executable'];assert sha(Path(e['path']))==e['sha256']
state=read(RUN/'result.json'); report=read(REPORT)
assert state['state']=='passed' and state['exit_code']==0 and state['owned_active_processes']==0
assert state['admission_unchanged'] and report['passed'] and report['nativeExited'] and not report['forcedClosure']
assert len(report['phases'])==5 and len(report['answers'])==3 and len(report['loads'])==6
assert report['errors']==[] and report['external']==[]
admission=read(BUILD/'admission.json')
for item in admission['source_files']:
    p=ROOT/item['path'];assert p.stat().st_size==item['bytes'] and sha(p)==item['sha256'],item['path']
for item in admission['preserved_external_files']:
    p=Path(item['path']);assert p.stat().st_size==item['bytes'] and sha(p)==item['sha256']
files=[]
def copy(src, rel):
    assert src.is_file() and src.stat().st_size<=32*1024**2
    dest=OUT/rel;assert dest.resolve().is_relative_to(OUT.resolve())
    dest.parent.mkdir(parents=True,exist_ok=True);assert not dest.exists()
    shutil.copyfile(src,dest);assert sha(src)==sha(dest)
    files.append(dict(path=dest.relative_to(OUT).as_posix(),source=str(src),bytes=dest.stat().st_size,sha256=sha(dest)))
for label,p in [('adapter-build',BUILD),('normal-build',NORMAL)]:
    for name in ('status.json','admission.json','build.log','supervise.py','timing-events.jsonl'):
        copy(p/name, label+'/'+name)
for number in (1,2,3):
    p=ROOT/f'native/artifacts/gpu-document-build-20261125-attempt{number}'
    for name in ('status.json','supervise.py','build.log'):
        if (p/name).is_file():copy(p/name,f'prior-attempt-{number}/'+name)
for name in ('admission.json','manifest.json','fixed-inputs.json','gpu-preflight.json','supervise.py'):
    copy(RUNTIME/name,'runtime/'+name)
for name in ('result.json','node.stdout','node.stderr','timing.jsonl'):
    copy(RUN/name,'runtime/run/'+name)
copy(REPORT,'runtime/harness-result.json')
copy(BUILD/'dll-review.json','runtime/dll-review.json')
for name in ('job_api.py','timing_telemetry.py','helper_cleanup.py','job_members.py'):
    copy(BUILD/name,'supervisor-helpers/'+name)
for name in ('gpu-document-revisions.mjs','prepare-gpu-revision-build.py','continue-gpu-revision-build.py','prepare-gpu-revision-harness.py','prepare-gpu-revision-runtime.py','archive-gpu-document-integration.py','integrate-reviewed-revisions.py'):
    copy(ROOT/'native/scripts'/name,'sources/scripts/'+name)
for rel in ('native/crates/core/src/store.rs','native/crates/core/tests/document_revisions.rs','native/crates/ui/src/main.rs','native/crates/ui/src/reader.rs','native/crates/ui/src/views.rs','native/desktop/src/main.rs','native/desktop/src/document_revisions.rs'):
    copy(ROOT/rel,'sources/'+rel)
copy(ROOT/'docs/migration/GPU_DOCUMENT_INTEGRATION.md','scope-and-manual-testing.md')
copy(ROOT/'docs/migration/evidence/document-revision-integration-20261125.json','source-integration.json')
manifest=dict(schema=1,accepted=True,source_base=report['sourceCommit'],source_identity='Exact admitted files; uncommitted integration over 476ca8cd',
              phase_count=5,actual_answers=3,model_loads=6,owned_processes=0,
              normal=read(NORMAL/'status.json')['preserved_executable'],adapter=read(BUILD/'status.json')['preserved_executable'],
              source_files_reverified=len(admission['source_files']),files=files,
              limits=['Synthetic data and picker adapters for GPU phases','Normal executable reopen/read tested; normal physical picker/model selection remains manual','No full original parity, installer, performance or broad model-quality claim','No training'])
(OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
print(json.dumps(dict(archive=str(OUT/'manifest.json'),sha256=sha(OUT/'manifest.json'),files=len(files),source_files_verified=len(admission['source_files']))))
