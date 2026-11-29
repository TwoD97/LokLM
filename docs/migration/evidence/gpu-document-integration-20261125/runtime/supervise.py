"""Future CUDA ui-test desktop acceptance; refuses missing immutable admission."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import threading
import time
import traceback
import uuid

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ARTIFACTS = ROOT / 'native/artifacts'
CUDA_BIN = Path('C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3/bin/x64')
SYSTEM = Path('C:/Windows/System32')
WINDOWS = Path('C:/Windows')
LIMIT = 1800
CLEANUP_SECONDS = 30
RAM_FLOOR = 6 * 1024**3
DISK_FLOOR = 20 * 1024**3
STREAM_LIMIT = 256 * 1024
FIXED_SHA = '91cede348dd44ed382142524414c9ba95ef4656064787be29578b3481ab3e518'
HELPERS = {'job_api.py': '620c298d490ad95486e25cf303fafa33d46e796972d6386702cd401e4df5bcf9',
           'timing_telemetry.py': '25a49843a21bbacae743d211a5f3d5a65ace73c54b16dbff8ca156f4833878d1'}


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def strict_json(raw):
    def invalid(_): raise ValueError('Nonfinite JSON')
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result: raise ValueError('Duplicate JSON key')
            result[key] = value
        return result
    return json.loads(raw.decode('utf-8'), parse_constant=invalid, object_pairs_hook=pairs)


def exact(item):
    assert set(item) == {'path','bytes','sha256'} and type(item['path']) is str
    path = Path(item['path'])
    assert path.is_absolute() and path.is_file()
    assert type(item['bytes']) is int and item['bytes'] > 0
    assert re.fullmatch('[0-9a-f]{64}', item['sha256'])
    for component in (path, *path.parents):
        assert not (getattr(component.lstat(), 'st_file_attributes', 0) & 1024), 'Reparse path refused'
    assert path.stat().st_size == item['bytes'] and sha(path) == item['sha256'], 'Pinned file drift: ' + str(path)
    return path


def load_helper(name):
    path = HERE / name
    assert sha(path) == HELPERS[name]
    spec = importlib.util.spec_from_file_location('gpu_ui_' + path.stem, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def verify(admission, expected_hash):
    path = HERE / 'admission.json'
    assert path.is_file() and sha(path) == expected_hash, 'Root-supplied immutable admission missing/changed'
    assert strict_json(path.read_bytes()) == admission
    assert set(admission) == {'version','ready','node','harness','build_manifest','executable','source_commit',
        'device_registry_index','model_directory','models','dll_review','dll_files','dependency_inputs'}
    assert admission['version'] == 'loklm-gpu-desktop-ui-admission-v1' and admission['ready'] is True
    assert sha(HERE/'fixed-inputs.json') == FIXED_SHA
    fixed = strict_json((HERE/'fixed-inputs.json').read_bytes())
    assert all(admission[key] == value for key, value in fixed.items()), 'Fixed harness/model/device inputs changed'
    assert Path(admission['harness']['path']) == ROOT/'native/scripts/gpu-document-revisions.mjs'
    exact(admission['node']); exact(admission['harness'])
    manifest_path = exact(admission['build_manifest'])
    build = strict_json(manifest_path.read_bytes())
    exe = exact(admission['executable'])
    assert Path(build['executable']) == exe and build['sha256'] == admission['executable']['sha256'] and build['bytes'] == admission['executable']['bytes']
    assert build['normalExecutable'] is False and build['compiledGpuBackend'] == 'cuda'
    assert set(build['features']) in ({'gpu-cuda','ui-test'}, {'gpu-cuda','ui-test','engine-llama'})
    assert re.fullmatch('[0-9a-f]{40}', admission['source_commit']) and build['sourceCommit'] == admission['source_commit']
    assert build['sha256'] != '49757ea7cf303729d92d847aa45b997e4d20ca1871ba6cc20f9d66a7b8d564cc', 'Common normal artifact is not ui-test'
    model_root = Path(admission['model_directory'])
    for model in admission['models']:
        exact({'path':str(model_root/model['file']), 'bytes':model['bytes'], 'sha256':model['sha256']})
    review_path = exact(admission['dll_review'])
    review = strict_json(review_path.read_bytes())
    assert review['reviewed'] is True and review['candidate_sha256'] == build['sha256']
    assert [Path(p) for p in review['search_directories']] == [exe.parent,CUDA_BIN,SYSTEM,WINDOWS]
    assert review['files'] == admission['dll_files'] and 0 < len(review['files']) <= 128
    seen = set()
    for item in review['files']:
        path = Path(item['path'])
        assert path.parent in (exe.parent,CUDA_BIN,SYSTEM,WINDOWS) and path.suffix.lower() == '.dll'
        assert str(path).lower() not in seen; seen.add(str(path).lower()); exact(item)
    # Root supplies resolved installed Playwright/loader dependency evidence, never npm/pnpm install.
    assert 1 <= len(admission['dependency_inputs']) <= 128
    for item in admission['dependency_inputs']: exact(item)
    source_plan_path=exact(build['sourceAdmission'])
    source_plan=strict_json(source_plan_path.read_bytes())
    for item in source_plan['source_files']:
        exact({'path':str(ROOT/item['path']), 'bytes':item['bytes'], 'sha256':item['sha256']})
    return build


class BoundedPipe:
    def __init__(self, pipe):
        self.data = bytearray(); self.overflow = False; self.error = False
        self.thread = threading.Thread(target=self.read, args=(pipe,), daemon=True)
        self.thread.start()
    def read(self, pipe):
        try:
            while chunk := pipe.read(4096):
                room = STREAM_LIMIT-len(self.data); self.data.extend(chunk[:room])
                if len(chunk) > room: self.overflow = True; return
        except BaseException: self.error = True
        finally: pipe.close()


def main():
    began = time.monotonic()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--authorized-gpu-ui', action='store_true')
    parser.add_argument('--admission-sha256', required=True)
    args = parser.parse_args()
    assert __debug__ and os.name == 'nt' and args.authorized_gpu_ui
    assert re.fullmatch('[0-9a-f]{64}', args.admission_sha256)
    admission_path = HERE/'admission.json'
    assert admission_path.is_file(), 'Pending: root must provide exact ui-test build admission'
    assert sha(admission_path) == args.admission_sha256
    admission = strict_json(admission_path.read_bytes())
    build = verify(admission, args.admission_sha256)
    api, timing = load_helper('job_api.py'), load_helper('timing_telemetry.py')
    assert api.memory() >= RAM_FLOOR and shutil.disk_usage(ARTIFACTS).free >= DISK_FLOOR
    assert time.monotonic()-began < LIMIT, 'Operation bound consumed during admission'
    run = HERE/('run-'+uuid.uuid4().hex); run.mkdir(exist_ok=False)
    prior_profiles = {str(p.resolve()) for p in ARTIFACTS.glob('native-ui-gpu-runtime-*') if p.is_dir()}
    state = {'state':'incomplete','admission_sha256':args.admission_sha256,'supervisor_sha256':sha(Path(__file__)),
        'executable':admission['executable'],'harness':admission['harness'],'operation_limit_seconds':LIMIT,
        'cleanup_limit_seconds':CLEANUP_SECONDS,'models':admission['models'],'runtime_module_paths_observed':False,
        'normal_os_picker_or_visual_acceptance':False,'full_offload_proven':False,'owned_active_processes':None}
    telemetry = timing.TimingTelemetry(run/'timing.jsonl'); job=child=None; assigned=False; out=err=None; code=1
    try:
        mask, system = api.C.c_size_t(), api.C.c_size_t()
        api.checked(api.k.GetProcessAffinityMask(api.k.GetCurrentProcess(), api.C.byref(mask), api.C.byref(system)))
        cpus = [1<<i for i in range(64) if mask.value & (1<<i)][:2]; assert len(cpus)==2
        job=api.k.CreateJobObjectW(None,None);api.checked(job)
        limits=api.EXTENDED();limits.basic.flags=0x2000|0x10;limits.basic.affinity=sum(cpus)
        api.checked(api.k.SetInformationJobObject(job,9,api.C.byref(limits),api.C.sizeof(limits)))
        wanted=('SystemRoot','SystemDrive','WINDIR','TEMP','TMP','USERPROFILE','LOCALAPPDATA','APPDATA','ProgramFiles','ProgramFiles(x86)','ProgramW6432','PROGRAMDATA','ALLUSERSPROFILE')
        inherited={key.upper():value for key,value in os.environ.items()}
        env={key:inherited[key.upper()] for key in wanted if key.upper() in inherited}
        assert env.get('SystemRoot','').lower().replace('\\','/')=='c:/windows'
        assert env.get('SystemDrive')=='C:'
        remaining_seconds = int(LIMIT-(time.monotonic()-began))
        assert remaining_seconds >= 120, 'Insufficient admitted operation window before Node launch'
        env.update(PATH=';'.join(map(str,(CUDA_BIN,SYSTEM,WINDOWS))),LOKLM_GPU_UI_SUPERVISED='1',LOKLM_TEST_GENERATION='1',
            LOKLM_NATIVE_BUILD_MANIFEST=admission['build_manifest']['path'],
            LOKLM_TEST_MODELS_DIR=admission['model_directory'],LOKLM_GPU_REGISTRY_INDEX=str(admission['device_registry_index']),
            LOKLM_GPU_UI_SECONDS=str(remaining_seconds),PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD='1',
            GIT_NO_LAZY_FETCH='1',GIT_TERMINAL_PROMPT='0',GIT_CONFIG_COUNT='1',GIT_CONFIG_KEY_0='protocol.allow',GIT_CONFIG_VALUE_0='never')
        command=[admission['node']['path'],admission['harness']['path']]
        assert time.monotonic()-began < LIMIT
        child=subprocess.Popen(command,cwd=ROOT,env=env,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
            creationflags=subprocess.CREATE_NO_WINDOW|0x4)
        api.checked(api.k.AssignProcessToJobObject(job,int(child._handle)));assigned=True
        out,err=BoundedPipe(child.stdout),BoundedPipe(child.stderr)
        state.update(command=command,pid=child.pid,cpu_affinity=sum(cpus),state='running')
        (run/'status.json').write_text(json.dumps(state,indent=2)+'\n')
        print(json.dumps({'pid':child.pid,'run':str(run)}),flush=True)
        timing.safe_capture(telemetry,'before_resume',began,pid=child.pid)
        assert api.n.NtResumeProcess(int(child._handle))==0
        heartbeat=began-5; exited_at=None
        while child.poll() is None or api.active(job):
            now=time.monotonic(); free_ram=api.memory(); free_disk=shutil.disk_usage(ARTIFACTS).free; result=child.poll()
            if result is not None and exited_at is None:exited_at=now
            reason='operation_deadline' if now-began>=LIMIT else 'resource_floor' if free_ram<RAM_FLOOR or free_disk<DISK_FLOOR else 'bounded_output_failure' if out.overflow or err.overflow or out.error or err.error else 'harness_error' if result not in (None,0) else 'retained_descendants_after_child_exit' if exited_at is not None and now-exited_at>=CLEANUP_SECONDS else None
            if reason:
                state['stop_reason']=reason;ok,_,_=timing.terminate_owned_job(job,124,api.k.TerminateJobObject,telemetry,began);api.checked(ok);break
            if now-heartbeat>=5:
                timing.safe_capture(telemetry,'heartbeat',began,active_processes=api.active(job),child_exit=result,free_ram_bytes=free_ram,free_disk_bytes=free_disk);heartbeat=now
            time.sleep(.1)
        out.thread.join(.2);err.thread.join(.2)
        assert not state.get('stop_reason') and not out.overflow and not err.overflow and not out.error and not err.error
        assert not out.thread.is_alive() and not err.thread.is_alive() and child.poll()==0 and api.active(job)==0
        lines=[line for line in bytes(out.data).splitlines() if line.strip()];assert lines
        summary=strict_json(lines[-1]);assert summary['passed'] is True and summary['nativeExited'] is True
        report=Path(summary['report']);assert report.is_absolute() and report.name=='result.json'
        assert report.parent.parent.resolve()==ARTIFACTS.resolve() and report.parent.name.startswith('native-ui-gpu-runtime-')
        assert str(report.parent.resolve()) not in prior_profiles, 'Report belongs to a preexisting snapshot'
        for p in (report,*report.parents):assert not (getattr(p.lstat(),'st_file_attributes',0)&1024), 'Report reparse path'
        assert report.stat().st_size<=8*1024**2
        observed=strict_json(report.read_bytes())
        assert observed['passed'] is True and observed['nativeExited'] is True and observed['forcedClosure'] is False
        assert observed['executableSha256']==build['sha256'] and observed['harnessSha256']==admission['harness']['sha256']
        assert observed['sourceCommit']==build['sourceCommit'] and observed['errors']==[] and observed['external']==[]
        expected_models={m['kind']:{'file':m['file'],'layers':m['layers'],'slot':m['slot'],'sha':m['sha256']} for m in admission['models']}
        assert observed['modelPins']==expected_models and len(observed['phases'])==5 and len(observed['answers'])==3 and observed['fullOriginalParity'] is False
        assert observed['normalExecutableSha256']==build['normalArtifact']['sha256']
        state.update(state='passed',harness_report=str(report),harness_report_sha256=sha(report),phases=observed['phases']);code=0
    except BaseException:
        state['state']='failed'
        with (run/'failure.log').open('x',encoding='utf-8') as f:traceback.print_exc(file=f)
    finally:
        cleanup_started=time.monotonic();end=cleanup_started+CLEANUP_SECONDS
        try:
            if child is not None and not assigned and child.poll() is None:child.kill()
            if job and api.active(job):
                ok,_,_=timing.terminate_owned_job(job,125,api.k.TerminateJobObject,telemetry,began);api.checked(ok);code=1
            if child is not None:child.wait(timeout=max(.01,end-time.monotonic()))
            while job and api.active(job) and time.monotonic()<end:time.sleep(.05)
            state['owned_active_processes']=api.active(job) if job else 0
            if state['owned_active_processes']:code=1
        except BaseException as exc:state['cleanup_error']=repr(exc);code=1
        finally:
            if job and not timing.close_owned_job(job,api.k.CloseHandle,telemetry,began):state['close_failed']=True;code=1
        state['cleanup_seconds']=time.monotonic()-cleanup_started
        for label,pipe in [('stdout',out),('stderr',err)]:
            if pipe is not None:
                pipe.thread.join(.2);(run/('node.'+label)).write_bytes(bytes(pipe.data))
                state[label+'_bytes']=len(pipe.data)
        try:verify(admission,args.admission_sha256);state['admission_unchanged']=True
        except BaseException as exc:state['final_verification_error']=repr(exc);code=1
        if code:state['state']='failed'
        state.update(exit_code=code,elapsed_seconds=time.monotonic()-began,telemetry=telemetry.finish_after_cleanup(.2))
        (run/'result.json').write_text(json.dumps(state,indent=2)+'\n',encoding='utf-8')
        print(json.dumps({'result':str(run/'result.json'),'exit_code':code,'owned_active_processes':state['owned_active_processes']}),flush=True)
    return code


if __name__=='__main__':raise SystemExit(main())
