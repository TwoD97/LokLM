"""Prepare one exact-cache continuation after the bounded first build times out."""
import hashlib
import json
from pathlib import Path
import shutil
import sys

root=Path(__file__).resolve().parents[2]
assert sys.argv[1:] in ([], ['--from-attempt3'])
previous_number=3 if sys.argv[1:] else 2
old=root/f'native/artifacts/gpu-document-build-20261125-attempt{previous_number}'
dest=root/f'native/artifacts/gpu-document-build-20261125-attempt{previous_number+1}'
state=json.loads((old/'status.json').read_text())
assert state['state']=='failed_or_stopped' and state['stop_reason']=='deadline_1200_seconds'
assert state['exit_code']==124 and state['owned_active_processes']==0
assert not any(state.get(k) for k in ('error','cleanup_error','final_verification_error'))
assert all(state[k] for k in ('source_unchanged','dist_unchanged','historical_artifacts_unchanged'))
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
assert sha(old/'cache-after.json')==state['cache_after_sha256']
assert not dest.exists()
dest.mkdir()
for name in ('admission.json','job_api.py','timing_telemetry.py','helper_cleanup.py','job_members.py'):
    shutil.copyfile(old/name,dest/name)
# Start from the original admitted supervisor so the second continuation does
# not try to compare the newer cache against the first continuation's input.
source=(root/'native/artifacts/gpu-document-build-20261125-attempt2/supervise.py').read_text()
marker="state['cache_reused_without_runtime_claim'] = True"
assert source.count(marker)==1
source=source.replace(marker,"""state['cache_reused_without_runtime_claim'] = True
        previous=HERE.parent/%r
        assert sha(previous/'status.json')==%r, 'previous terminal report changed'
        assert sha(previous/'cache-after.json')==%r, 'previous cache evidence changed'
        assert cache_snapshot()==json.loads((previous/'cache-after.json').read_text()), 'partial cache drift; do not restart blindly'
        state['continuation_of']=str(previous/'status.json')
        state['prior_cache_identity_verified']=True""" % (old.name,sha(old/'status.json'),sha(old/'cache-after.json')))
compile(source,str(dest/'supervise.py'),'exec')
(dest/'supervise.py').write_text(source)
print(json.dumps(dict(prepared=str(dest),prior_elapsed=state['elapsed_seconds'],prior_owned=0,compiler_started=False)))
