"""Pure plan and mocked Job contracts; never invokes compiler, app, or Argon2."""
import contextlib
from dataclasses import FrozenInstanceError
import importlib.util
import io
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import preview_validation as p

# Frozen static evaluation of only the original local phases expression.
# Original wrapper SHA256: 58483ae2dd64d38bf7346d6988d79def68e28f2e184ca760b054c8e3fa02ddfc.
# No original wrapper/import/process executed during capture.
REFERENCE_PHASES = [{'name': 'core-translation-storage',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'test',
           '--offline',
           '--locked',
           '--manifest-path',
           'native/Cargo.toml',
           '--target',
           'x86_64-pc-windows-msvc',
           '--release',
           '-j',
           '1',
           '-p',
           'loklm-core',
           '--test',
           'organizer',
           '--test',
           'settings',
           '--test',
           'writing',
           '--test',
           'language',
           '--test',
           'translation',
           '--test',
           'translation_documents',
           '--test',
           'versioned_imports',
           '--test',
           'document_revisions',
           '--test',
           'scoped_retrieval'],
  'cwd': 'C:\\reference',
  'environment': 'host'},
 {'name': 'core-clippy',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'clippy',
           '--offline',
           '--locked',
           '--manifest-path',
           'native/Cargo.toml',
           '--target',
           'x86_64-pc-windows-msvc',
           '--release',
           '-j',
           '1',
           '-p',
           'loklm-core',
           '--test',
           'organizer',
           '--test',
           'settings',
           '--test',
           'writing',
           '--test',
           'language',
           '--test',
           'translation',
           '--test',
           'translation_documents',
           '--test',
           'versioned_imports',
           '--test',
           'document_revisions',
           '--test',
           'scoped_retrieval',
           '--',
           '-D',
           'warnings'],
  'cwd': 'C:\\reference',
  'environment': 'host'},
 {'name': 'inference-desktop-tests',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'test',
           '--offline',
           '--locked',
           '--manifest-path',
           'native/Cargo.toml',
           '--target',
           'x86_64-pc-windows-msvc',
           '--release',
           '-j',
           '1',
           '-p',
           'loklm-native',
           '-p',
           'loklm-inference',
           '--lib',
           '--bin',
           'loklm-native',
           '--no-default-features',
           '--features',
           'loklm-native/gpu-cuda'],
  'cwd': 'C:\\reference',
  'environment': 'host'},
 {'name': 'inference-desktop-clippy',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'clippy',
           '--offline',
           '--locked',
           '--manifest-path',
           'native/Cargo.toml',
           '--target',
           'x86_64-pc-windows-msvc',
           '--release',
           '-j',
           '1',
           '-p',
           'loklm-native',
           '-p',
           'loklm-inference',
           '--lib',
           '--bin',
           'loklm-native',
           '--no-default-features',
           '--features',
           'loklm-native/gpu-cuda',
           '--',
           '-D',
           'warnings'],
  'cwd': 'C:\\reference',
  'environment': 'host'},
 {'name': 'ui-clippy',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'clippy',
           '--offline',
           '--locked',
           '-p',
           'loklm-ui',
           '--all-targets',
           '--target',
           'wasm32-unknown-unknown',
           '-j',
           '1',
           '--',
           '-D',
           'warnings'],
  'cwd': 'C:\\reference\\native',
  'environment': 'frontend'},
 {'name': 'wasm',
  'argv': ['TRUNK', 'build', '--release', '--offline', '--locked'],
  'cwd': 'C:\\reference\\native',
  'environment': 'frontend'},
 {'name': 'desktop-clippy',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'clippy',
           '--offline',
           '--locked',
           '--manifest-path',
           'native/Cargo.toml',
           '-p',
           'loklm-native',
           '--no-default-features',
           '--features',
           'gpu-cuda',
           '--target',
           'x86_64-pc-windows-msvc',
           '--release',
           '-j',
           '1',
           '--',
           '-D',
           'warnings'],
  'cwd': 'C:\\reference',
  'environment': 'host'},
 {'name': 'native',
  'argv': ['C:\\Users\\denys\\.rustup\\toolchains\\1.95.0-x86_64-pc-windows-msvc\\bin\\cargo.exe',
           'build',
           '--offline',
           '--locked',
           '--manifest-path',
           'native/Cargo.toml',
           '-p',
           'loklm-native',
           '--no-default-features',
           '--features',
           'gpu-cuda',
           '--target',
           'x86_64-pc-windows-msvc',
           '--release',
           '-j',
           '1'],
  'cwd': 'C:\\reference',
  'environment': 'host'}]



def context():
    return p.build_context(Path('C:/reference'), {'PATH':'INHERITED','KEEP':'unchanged'}, trunk='TRUNK')


def wrapper(name):
    spec=importlib.util.spec_from_file_location(name.replace('-','_'),Path(__file__).with_name(name+'.py'))
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module


class PlanningTests(unittest.TestCase):
    def test_translation_exact_original_phase_argv_environment_and_order(self):
        self.assertEqual(str(p.BIN).replace('\\','/'),'C:/Users/denys/.rustup/toolchains/1.95.0-x86_64-pc-windows-msvc/bin')
        self.assertEqual(str(p.TARGET).replace('\\','/'),'C:/Users/denys/AppData/Local/LokLM-build-cache/loklm-c1')
        self.assertEqual(str(p.CLANG).replace('\\','/'),'C:/Users/denys/orca/workspaces/LokLM/loklm-tauri-rust/native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native')
        self.assertEqual(str(p.CUDA).replace('\\','/'),'C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.3')
        self.assertEqual(p.WASM_BINDGEN,'C:/Users/denys/AppData/Local/trunkrs/trunk/cache/wasm-bindgen-0.2.130')
        self.assertEqual((p.BUILD_LIMIT,p.NATIVE_LIMIT,p.START_RAM,p.STOP_RAM),(2400,180,6*1024**3,5*1024**3))
        c=context();actual=[{'name':phase.name,'argv':list(phase.argv),'cwd':str(phase.cwd),
                            'environment':'frontend' if phase.env['CARGO_TARGET_DIR']==str(c.root/'native/target') else 'host'}
                           for phase in p.build_phases(c,'translation')]
        self.assertEqual(actual,REFERENCE_PHASES)
        expected={
            'PATH':p.WASM_BINDGEN+';'+str(p.BIN)+';INHERITED','KEEP':'unchanged',
            'LIBCLANG_PATH':str(p.CLANG),'CUDA_PATH':str(p.CUDA),'CUDACXX':str(p.CUDA/'bin/nvcc.exe'),
            'CMAKE_CUDA_COMPILER':str(p.CUDA/'bin/nvcc.exe'),'CMAKE_GENERATOR':'Visual Studio 17 2022',
            'CMAKE_GENERATOR_PLATFORM':'x64','CMAKE_GENERATOR_TOOLSET':'host=x64','CMAKE_CUDA_ARCHITECTURES':'120a-real',
            'CMAKE_CUDA_FLAGS':'--threads=1','CMAKE_MSVC_RUNTIME_LIBRARY':'MultiThreadedDLL',
            'CMAKE_BUILD_PARALLEL_LEVEL':'1','CARGO_BUILD_JOBS':'1','CARGO_NET_OFFLINE':'true',
            'CARGO_TARGET_DIR':str(p.TARGET),'MSBUILDDISABLENODEREUSE':'1','GIT_TERMINAL_PROMPT':'0',
            'GIT_NO_LAZY_FETCH':'1','GIT_CONFIG_COUNT':'1','GIT_CONFIG_KEY_0':'protocol.allow',
            'GIT_CONFIG_VALUE_0':'never','RUSTUP_TOOLCHAIN':'1.95.0-x86_64-pc-windows-msvc',
            'RUSTC':str(p.BIN/'rustc.exe'),'RUSTDOC':str(p.BIN/'rustdoc.exe'),'RUST_TEST_THREADS':'1','NO_COLOR':'true',
        }
        self.assertEqual(dict(c.env),expected)
        self.assertEqual(dict(c.frontend_env),dict(expected,CARGO_TARGET_DIR=str(c.root/'native/target')))
        for phase in p.build_phases(c,'translation'):
            self.assertEqual(dict(phase.env),dict(c.frontend_env if phase.cwd==c.root/'native' else c.env))

    def test_context_and_phase_cannot_mutate_each_other_or_inputs(self):
        inherited={'PATH':'original'};c=p.build_context(Path('C:/reference'),inherited,trunk='TRUNK')
        inherited['PATH']='changed';self.assertTrue(c.env['PATH'].endswith(';original'))
        with self.assertRaises(TypeError):c.env['PATH']='no'
        with self.assertRaises(TypeError):c.frontend_env['CARGO_TARGET_DIR']='no'
        with self.assertRaises(TypeError):c.overrides['PATH']='no'
        with self.assertRaises(FrozenInstanceError):c.cargo='no'
        phase=p.build_phases(c,'quiz')[0]
        with self.assertRaises(TypeError):phase.env['PATH']='no'
        with self.assertRaises(FrozenInstanceError):phase.argv=('no',)

    def test_quiz_adds_tests_without_changing_shared_cuda_build_phases(self):
        c=context();translation=p.build_phases(c,'translation');quiz=p.build_phases(c,'quiz')
        self.assertEqual([x.name for x in quiz],['core-quiz-storage','core-clippy','ui-quiz-order',
            'inference-desktop-tests','inference-desktop-clippy','ui-clippy','wasm','desktop-clippy','native'])
        self.assertEqual(quiz[3:],translation[2:])
        for name in ('quiz','quiz_store','document_library','conversations','translation','translation_documents'):
            index=quiz[0].argv.index(name);self.assertEqual(quiz[0].argv[index-1],'--test')
        self.assertIn('quiz_order::tests',quiz[2].argv)
        self.assertEqual(quiz[2].argv[-2:],('--','--test-threads=1'))
        self.assertEqual(quiz[2].env['CARGO_TARGET_DIR'],str(c.root/'native/target'))
        self.assertNotIn('--ignored',str([x.argv for x in quiz]))
        self.assertNotIn('ui-test',str([x.argv for x in quiz]))

    def test_translation_native_arguments_and_quiz_fixture_are_exact(self):
        root=Path('C:/reference');build=Path('C:/build');output=Path('C:/output')
        inherited={'PATH':'original'}
        translation=p.native_phase(root,'translation',build,output,inherited,node='NODE')
        self.assertEqual(translation.argv,('NODE','--import',p.TSX,str(root/'native/scripts/normal-translation.mjs'),str(build),str(output/'ui')))
        self.assertEqual(dict(translation.env),dict(inherited,LOKLM_TRANSLATION_SUPERVISED='1'))
        quiz=p.native_phase(root,'quiz',build,output,inherited,node='NODE',fixture=Path('C:/fixture'))
        self.assertEqual(quiz.argv,('NODE','--import',p.TSX,str(root/'native/scripts/normal-quiz.mjs'),str(build),str(Path('C:/fixture')),str(output/'ui')))
        self.assertEqual(dict(quiz.env),dict(inherited,LOKLM_QUIZ_SUPERVISED='1'))
        self.assertEqual(inherited,{'PATH':'original'})
        with self.assertRaises(ValueError):p.native_phase(root,'quiz',build,output,inherited,node='NODE')

    def test_all_plan_entrypoints_do_not_probe_write_spawn_or_load_job_api(self):
        modules=[wrapper(n) for n in ('build-translation-preview','build-quiz-preview','supervise-translation','supervise-quiz')]
        with tempfile.TemporaryDirectory() as directory:
            output=Path(directory)/'never-created'
            with contextlib.ExitStack() as stack:
                for name in ('Popen','check_output','run'):
                    stack.enter_context(patch.object(p.subprocess,name,side_effect=AssertionError('No subprocess in plan')))
                for name in ('job_api','pinned_rust','run_build','run_native','stage_runtime_dlls','thread_execution_state'):
                    stack.enter_context(patch.object(p,name,side_effect=AssertionError('No execution in plan')))
                for name in ('mkdir','write_text','write_bytes','open'):
                    stack.enter_context(patch.object(Path,name,side_effect=AssertionError('No filesystem mutation/open in plan')))
                stack.enter_context(patch.object(p.shutil,'which',side_effect=lambda name:name.upper()))
                for m in modules:
                    for name in ('run_build','run_native'):
                        if hasattr(m,name):stack.enter_context(patch.object(m,name,side_effect=AssertionError('No runner in plan')))
                for i,m in enumerate(modules):
                    args=['--output',str(output),'--plan']
                    if i>=2:args+=['--build','C:/build']
                    if i==3:args+=['--fixture','C:/fixture']
                    with contextlib.redirect_stdout(io.StringIO()) as capture:
                        self.assertEqual(m.main(args),0)
                    plan=json.loads(capture.getvalue());self.assertTrue(plan['plan_only'])
                    self.assertFalse(plan['model_execution'])
            self.assertFalse(output.exists())

    def test_plan_does_not_disclose_inherited_secrets_or_accept_overrides(self):
        c=p.build_context(Path('C:/reference'),{'PATH':'original','SECRET_TEST_ONLY':'never-print'},trunk='TRUNK')
        self.assertNotIn('never-print',json.dumps(p.build_plan(c,'quiz',Path('C:/output'))))
        self.assertNotIn('never-print',repr(c))
        with self.assertRaises(RuntimeError):p.build_context(Path('.'),{'RUSTFLAGS':'unreviewed'},trunk='TRUNK')


class FakeApi:
    def __init__(self, *, assign=True, remaining=0, terminate_error=False):
        self.events=[];self.remaining=remaining;self.assign=assign;self.terminate_error=terminate_error
        self.k=SimpleNamespace(CreateJobObjectW=self.create,SetInformationJobObject=self.limits,
            AssignProcessToJobObject=self.assign_process,TerminateJobObject=self.terminate,CloseHandle=self.close)
        self.n=SimpleNamespace(NtResumeProcess=self.resume)
        self.C=SimpleNamespace(byref=lambda value:value,sizeof=lambda value:1)
        self.EXTENDED=lambda:SimpleNamespace(basic=SimpleNamespace(flags=0,affinity=0))
    def checked(self,value):
        if not value:raise RuntimeError('mock API failure')
    def execution_state(self,flags):return 0x80000000
    def memory(self):return 10*1024**3
    def active(self,job):return self.remaining
    def create(self,*args):self.events.append('create');return 7
    def limits(self,job,kind,limits,size):self.events.append(('limits',limits.basic.flags,limits.basic.affinity));return True
    def assign_process(self,*args):self.events.append('assign');return self.assign
    def resume(self,*args):self.events.append('resume');return 0
    def terminate(self,*args):
        self.events.append('terminate');self.remaining=0
        if self.terminate_error:raise RuntimeError('mock terminate failure')
        return True
    def close(self,*args):self.events.append('close');return True


class FakeChild:
    _handle=99
    def __init__(self,api,code=0,running=False):self.api=api;self.returncode=code;self.running=running
    def poll(self):return None if self.running else self.returncode
    def kill(self):self.api.events.append('kill');self.running=False
    def wait(self,timeout):self.api.events.append(('wait',timeout));return self.returncode


class OwnedJobTests(unittest.TestCase):
    def execute(self,api,children,**kwargs):
        with tempfile.TemporaryDirectory() as directory:
            phases=(p.Phase('first',('FAKE',),Path(directory),{}),p.Phase('second',('FAKE2',),Path(directory),{}))
            with patch.object(p.subprocess,'Popen',side_effect=children) as launch, patch.object(p.time,'sleep'):
                result=p.run_owned(phases,directory,api,limit=2400,affinity=3,**kwargs)
            return result,launch

    def test_success_assigns_suspended_hidden_children_before_resume_and_closes(self):
        api=FakeApi();result,launch=self.execute(api,[FakeChild(api),FakeChild(api)])
        self.assertEqual(result['state'],'passed');self.assertEqual(result['owned_processes_after_cleanup'],0)
        self.assertEqual([r['name'] for r in result['phases']],['first','second'])
        self.assertEqual(api.events[:4],['create',('limits',0x2010,3),'assign','resume'])
        self.assertEqual(api.events[-3:],['terminate',('wait',20),'close'])
        for call in launch.call_args_list:self.assertEqual(call.kwargs['creationflags'],0x08000004)

    def test_execution_state_restored_after_cleanup_success_failure_and_deadline(self):
        for mode in ('success','child-failure','deadline','cleanup-failure'):
            api=FakeApi(terminate_error=mode=='cleanup-failure');calls=[]
            def state(flags):
                calls.append((flags,list(api.events)))
                return 0x80000002  # Preserve an existing caller requirement exactly.
            child=FakeChild(api,code=7 if mode=='child-failure' else 0,running=mode=='deadline')
            with contextlib.ExitStack() as stack:
                if mode=='deadline':
                    ticks=iter([0,0,2401]);stack.enter_context(patch.object(p.time,'monotonic',side_effect=lambda:next(ticks,2401)))
                result,_=self.execute(api,[child,FakeChild(api)],execution_state=state)
            self.assertEqual([row[0] for row in calls],[0x80000001,0x80000002])
            self.assertEqual(calls[-1][1][-1],'close')
            self.assertTrue(result['execution_state']['restored'])
            self.assertEqual(result['state'],'passed' if mode=='success' else 'failed')

    def test_execution_state_acquire_or_restore_failure_cannot_pass(self):
        for values in ([0],[0x80000000,0]):
            api=FakeApi();answers=iter(values)
            result,launch=self.execute(api,[FakeChild(api),FakeChild(api)],execution_state=lambda _:next(answers))
            self.assertEqual(result['state'],'failed')
            self.assertEqual(result['owned_processes_after_cleanup'],0)
            if len(values)==1:self.assertEqual(launch.call_count,0)
            else:self.assertFalse(result['execution_state']['restored'])

    def test_failed_phase_stops_next_phase_and_retains_failure(self):
        api=FakeApi();result,launch=self.execute(api,[FakeChild(api,code=42)])
        self.assertEqual(launch.call_count,1);self.assertEqual(result['state'],'failed')
        self.assertEqual(result['phases'][0]['exit_code'],42)
        self.assertIn('terminate',api.events);self.assertEqual(api.events[-1],'close')

    def test_assign_failure_kills_suspended_child_outside_job_and_still_closes(self):
        api=FakeApi(assign=False);result,launch=self.execute(api,[FakeChild(api,running=True)])
        self.assertEqual(launch.call_count,1);self.assertEqual(result['state'],'failed')
        self.assertIn('kill',api.events);self.assertNotIn('resume',api.events)
        self.assertEqual(api.events[-1],'close')

    def test_timeout_and_low_ram_stop_owned_tree_without_another_dispatch(self):
        for mode in ('deadline','ram'):
            api=FakeApi();times=iter([0,0,2401,2401,2401,2401,2401,2401])
            with contextlib.ExitStack() as stack:
                if mode=='deadline':stack.enter_context(patch.object(p.time,'monotonic',side_effect=lambda:next(times,2401)))
                else:stack.enter_context(patch.object(api,'memory',side_effect=[p.START_RAM,p.STOP_RAM-1]))
                result,launch=self.execute(api,[FakeChild(api,running=True)])
            self.assertEqual(launch.call_count,1);self.assertEqual(result['state'],'failed')
            self.assertIn('terminate',api.events);self.assertEqual(api.events[-1],'close')

    def test_cleanup_error_cannot_skip_close_or_report_success(self):
        api=FakeApi(terminate_error=True);result,_=self.execute(api,[FakeChild(api),FakeChild(api)])
        self.assertEqual(result['state'],'failed');self.assertIn('cleanup_errors',result)
        self.assertEqual(api.events[-1],'close')

    def test_native_leftover_descendants_fail_even_after_forced_cleanup(self):
        api=FakeApi(remaining=1)
        with patch.object(p.time,'monotonic',side_effect=iter([0,0,0,0,0,0,20,20,20,20,20,20])):
            result,_=self.execute(api,[FakeChild(api),FakeChild(api)],quiescent=True)
        self.assertEqual(result['state'],'failed');self.assertEqual(result['owned_processes_before_cleanup'],1)
        self.assertEqual(result['owned_processes_after_cleanup'],0)

    def test_native_job_retains_unrestricted_affinity_and_short_cleanup_wait(self):
        api=FakeApi()
        with tempfile.TemporaryDirectory() as directory:
            with patch.object(p.subprocess,'Popen',return_value=FakeChild(api)):
                result=p.run_owned((p.Phase('acceptance',('FAKE',),Path(directory),{}),),directory,api,limit=180,quiescent=True)
        self.assertEqual(result['state'],'passed')
        self.assertEqual(api.events[1],('limits',0x2000,0))
        self.assertIn(('wait',10),api.events)
        self.assertEqual(result['owned_processes_before_cleanup'],0)

    def test_cancel_before_dispatch_never_launches_child(self):
        api=FakeApi()
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory)/'cancel').write_text('stop')
            with patch.object(p.subprocess,'Popen',side_effect=AssertionError('No dispatch after cancellation')):
                result=p.run_owned((p.Phase('first',('FAKE',),Path(directory),{}),),directory,api,limit=2400)
        self.assertEqual(result['state'],'failed');self.assertEqual(api.events[-1],'close')



class ArtifactContractTests(unittest.TestCase):
    def test_build_writes_harness_compatible_result_and_preserves_input_artifacts(self):
        with tempfile.TemporaryDirectory() as directory:
            base=Path(directory);root=base/'root';target=base/'target';package=base/'package';output=base/'output'
            (root/'native/dist').mkdir(parents=True);(root/'native/dist/index.html').write_bytes(b'wasm-dist')
            (root/'native/input.rs').write_bytes(b'source');package.mkdir();(package/'loklm-native.exe').write_bytes(b'previous')
            built=target/'x86_64-pc-windows-msvc/release/loklm-native.exe';built.parent.mkdir(parents=True);built.write_bytes(b'new-executable')
            c=p.BuildContext(root,'PINNED','TRUNK',{'CMAKE_CUDA_ARCHITECTURES':'120a-real'}, {}, {}, target)
            with contextlib.ExitStack() as stack:
                stack.enter_context(patch.object(p,'PACKAGE',package))
                stack.enter_context(patch.object(p,'validate_build_prerequisites',return_value={'cargo':'PINNED'}))
                stack.enter_context(patch.object(p.subprocess,'check_output',side_effect=['commit\n','native/input.rs\n']))
                stack.enter_context(patch.object(p,'job_api',return_value=object()))
                run=stack.enter_context(patch.object(p,'run_owned',return_value={'state':'passed','phases':[], 'owned_processes_after_cleanup':0}))
                stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
                self.assertEqual(p.run_build(c,'translation',output),0)
            result=json.loads((output/'result.json').read_text())
            self.assertEqual(result['state'],'passed');self.assertEqual(result['executable']['sha256'],p.sha(built))
            self.assertEqual((output/'loklm-native.exe').read_bytes(),b'new-executable')
            self.assertEqual((output/'previous-dist/index.html').read_bytes(),b'wasm-dist')
            self.assertTrue(result['source_unchanged']);self.assertTrue(result['previous_preview_unchanged'])
            self.assertEqual(run.call_args.kwargs,{'limit':2400,'affinity':3})

    def test_failed_preflight_records_result_without_launch_or_executable(self):
        with tempfile.TemporaryDirectory() as directory:
            output=Path(directory)/'output'
            with patch.object(p,'validate_build_prerequisites',side_effect=RuntimeError('synthetic preflight failure')), \
                 patch.object(p.subprocess,'Popen',side_effect=AssertionError('No dispatch')), \
                 contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(p.run_build(context(),'translation',output),1)
            result=json.loads((output/'result.json').read_text())
            self.assertEqual(result['state'],'failed');self.assertIn('synthetic preflight failure',result['error'])
            self.assertFalse((output/'loklm-native.exe').exists())

    def test_runtime_dll_existing_mismatch_is_never_overwritten(self):
        with tempfile.TemporaryDirectory() as directory:
            package=Path(directory)/'package';build=Path(directory)/'build';package.mkdir();build.mkdir()
            (package/'runtime.dll').write_bytes(b'accepted');digest=p.sha(package/'runtime.dll')
            (package/'package-report.json').write_text(json.dumps({'files':[{'path':'runtime.dll','sha256':digest}]}))
            with patch.object(p,'PACKAGE',package):
                p.stage_runtime_dlls(build);self.assertEqual((build/'runtime.dll').read_bytes(),b'accepted')
                (build/'runtime.dll').write_bytes(b'existing-mismatch')
                with self.assertRaises(RuntimeError):p.stage_runtime_dlls(build)
                self.assertEqual((build/'runtime.dll').read_bytes(),b'existing-mismatch')
            self.assertEqual((package/'runtime.dll').read_bytes(),b'accepted')


if __name__=='__main__':
    unittest.main()
