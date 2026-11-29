"""Copy only verified revision inputs into a clean same-base integration tree."""
from pathlib import Path
import hashlib,json,shutil,subprocess

ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT.parent/'loklm-document-refresh'
BASE='476ca8cd1c435b3198539d82d266e7553562fba8'
RECORD=ROOT/'docs/migration/evidence/document-revision-integration-20261125.json'
ADMISSION=SOURCE/'native/artifacts/revision-native-ui-20261122-attempt2/admission.json'
ALLOWED={
 'native/crates/core/src/store.rs','native/crates/core/tests/document_revisions.rs',
 'native/crates/ui/src/main.rs','native/crates/ui/src/reader.rs','native/crates/ui/src/views.rs',
 'native/desktop/src/main.rs','native/desktop/src/document_revisions.rs',
 'native/scripts/native-document-revisions.mjs',
}
DOCS=['DOCUMENT_REVISION_CALLER.md','DOCUMENT_REVISION_STORAGE.md',
      'DOCUMENT_REVISION_UI_PLAN.md','DOCUMENT_REVISION_VALIDATION.md',
      'evidence/document-revisions-20261122.json']
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def head(p):return subprocess.check_output(['git','-C',str(p),'rev-parse','HEAD'],text=True).strip()
assert not RECORD.exists()
assert head(ROOT)==head(SOURCE)==BASE
admission=json.loads(ADMISSION.read_text())
pending=[]
for row in admission['source_files']:
    rel=Path(row['path']);src=SOURCE/rel;dst=ROOT/rel
    assert src.resolve().is_relative_to(SOURCE.resolve()) and dst.resolve().is_relative_to(ROOT.resolve())
    assert src.is_file() and sha(src)==row['sha256'], 'Accepted source drift: '+str(rel)
    if dst.is_file() and sha(dst)==row['sha256']:continue
    name=rel.as_posix()
    assert name in ALLOWED or name.startswith(('native/dist/','native/desktop/gen/schemas/')), 'Unexpected input delta: '+name
    pending.append((src,dst,row['sha256']))
for src,dst,expected in pending:
    dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src,dst);assert sha(dst)==expected
for name in DOCS:
    src=SOURCE/'docs/migration'/name;dst=ROOT/'docs/migration'/name
    assert not dst.exists();dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src,dst)
assert all(sha(ROOT/row['path'])==row['sha256'] for row in admission['source_files'])
RECORD.parent.mkdir(parents=True,exist_ok=True)
RECORD.write_text(json.dumps({'base':BASE,'source_tree':str(SOURCE),
    'accepted_admission_sha256':sha(ADMISSION),'inputs_verified':len(admission['source_files']),
    'copied':[{'path':str(dst.relative_to(ROOT)),'sha256':expected} for _,dst,expected in pending],
    'docs':[{'path':'docs/migration/'+name,'sha256':sha(ROOT/'docs/migration'/name)} for name in DOCS],
    'frontend':'exact previously compiled and accepted dist copied without changes',
    'gpu_revision_runtime':'not_run','dependencies_changed':False},indent=2)+'\n')
print(json.dumps({'copied':len(pending),'inputs_verified':len(admission['source_files']),'record':str(RECORD)}))
