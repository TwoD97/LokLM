"""Synthetic only: no Win32 calls, subprocess, compiler, model, UI or Argon2."""
import contextlib
import ctypes
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import preview_validation as p
import quiz_model_picker as picker
from test_preview_validation import FakeApi, FakeChild


def dialog(**changes):
    return dict(dict(hwnd=10,pid=42,title=picker.TITLE,**{'class':'#32770'},
                     visible=True,owners=[42]),**changes)


def controls():
    return [dict(hwnd=20,pid=42,id=1148,**{'class':'ComboBoxEx32'},visible=True,enabled=True,parents=[10]),
            dict(hwnd=21,pid=42,id=1001,**{'class':'Edit'},visible=True,enabled=True,parents=[20,10]),
            dict(hwnd=22,pid=42,id=1,**{'class':'Button'},visible=True,enabled=True,parents=[10])]


def observed_r3_controls():
    # Exact retained metadata subset; no file-list text or new OS call.
    return [dict(hwnd=526492,pid=46352,id=1148,**{'class':'ComboBoxEx32'},visible=True,enabled=True,parents=[723082]),
            dict(hwnd=657566,pid=46352,id=1148,**{'class':'ComboBox'},visible=True,enabled=True,parents=[526492,723082]),
            dict(hwnd=526498,pid=46352,id=1148,**{'class':'Edit'},visible=True,enabled=True,parents=[657566,526492,723082]),
            dict(hwnd=3016900,pid=46352,id=1,**{'class':'Button'},visible=True,enabled=True,parents=[723082])]


class PickerTests(unittest.TestCase):
    def test_class_read_uses_bounded_buffer_and_surfaces_failure(self):
        class Api:
            def GetClassNameW(self, hwnd, buf, size):
                self.size = size
                buf.value = 'Static'
                return 6
        api = Api()
        holder = type('Holder', (), {'u': api})()
        with patch.object(ctypes, 'set_last_error', create=True), patch.object(ctypes, 'get_last_error', return_value=0, create=True):
            self.assertEqual(picker.Win32.text(holder, 1, 'GetClassNameW'), 'Static')
            self.assertEqual(api.size, 512)
            with patch.object(api, 'GetClassNameW', return_value=0):
                with self.assertRaisesRegex(RuntimeError, 'GetClassNameW failed'):
                    picker.Win32.text(holder, 1, 'GetClassNameW')

    def test_win32_enumeration_checks_pid_before_reading_any_foreign_title(self):
        api=object.__new__(picker.Win32);api.owned_pid=42;api.callback=lambda callback:callback
        api.pid=lambda hwnd:42 if hwnd==2 else 99
        seen=[]
        def text(hwnd,method='GetWindowTextW'):
            self.assertEqual(hwnd,2);seen.append((hwnd,method))
            return picker.TITLE if method=='GetWindowTextW' else '#32770'
        api.text=text;api.chain=lambda *args:[42]
        api.u=SimpleNamespace(EnumWindows=lambda callback,_:[callback(hwnd,0) for hwnd in (1,2)],
                              IsWindowVisible=lambda _:1,IsWindowEnabled=lambda _:1,GetDlgCtrlID=lambda _:0)
        rows=api.rows();self.assertEqual(len(rows),1);self.assertEqual(rows[0]['pid'],42)
        self.assertEqual(len(seen),2)

    def test_timeout_snapshot_excludes_foreign_titles_and_all_child_text(self):
        class Windows:
            def rows(self,parent=None):
                if parent is None:return [dialog(title='Owned different dialog'),dialog(pid=99,title='PRIVATE FOREIGN TITLE')]
                return [dict(row,title='PRIVATE FILE LIST') for row in controls()] + [dict(controls()[0],pid=99,title='FOREIGN FILE')]
        snapshot=picker.owned_snapshot(Windows(),42)
        encoded=json.dumps(snapshot)
        self.assertIn('Owned different dialog',encoded)
        self.assertNotIn('PRIVATE',encoded);self.assertNotIn('FOREIGN',encoded)
        self.assertEqual(len(snapshot['windows']),1)
        self.assertEqual(len(snapshot['windows'][0]['controls']),3)

    def test_snapshot_metadata_is_bounded(self):
        class Windows:
            def rows(self,parent=None):
                return [dialog(hwnd=n,title='x'*1000) for n in range(20)] if parent is None else controls()*50
        snapshot=picker.owned_snapshot(Windows(),42)
        self.assertEqual(len(snapshot['windows']),16);self.assertTrue(snapshot['truncated'])
        for row in snapshot['windows']:
            self.assertEqual(len(row['title']),256);self.assertEqual(len(row['controls']),128)
            self.assertTrue(row['controls_truncated'])

    def test_exact_owned_dialog_only_and_ambiguity_fails(self):
        self.assertEqual(picker.choose_dialog([dialog(),dialog(pid=99)],42),10)
        self.assertIsNone(picker.choose_dialog([dialog(pid=99),dialog(title='Other')],42))
        self.assertEqual(picker.choose_dialog([dialog(owners=[])],42),10)
        for rows in ([dialog(),dialog(hwnd=11)], [dialog(owners=[]),dialog(hwnd=11,owners=[])],
                     [dialog(owners=[99])], [dialog(owners=[42,99])]):
            with self.assertRaises(RuntimeError):picker.choose_dialog(rows,42)

    def test_exact_r3_ownerless_dialog_and_1148_hierarchy_are_admitted(self):
        captured=dialog(hwnd=723082,pid=46352,owners=[])
        self.assertEqual(picker.choose_dialog([captured],46352),723082)
        self.assertEqual(picker.choose_controls(observed_r3_controls()),(526498,3016900))
        for changes in ({'pid':99},{'title':'Open'},{'class':'Other'},{'visible':False}):
            self.assertIsNone(picker.choose_dialog([dict(captured,**changes)],46352))

    def test_edit_1148_requires_observed_parent_roles_ids_scope_and_visibility(self):
        changes=[(2,{'parents':[723082]}),(2,{'parents':[526492,657566,723082]}),
                 (1,{'class':'DirectUIHWND'}),(1,{'id':41477}),(1,{'pid':99}),
                 (0,{'visible':False}),(0,{'enabled':False}),(0,{'parents':[12345]}),
                 (2,{'enabled':False}),(2,{'id':41477})]
        for index,change in changes:
            rows=observed_r3_controls();rows[index].update(change)
            with self.subTest(change=change),self.assertRaises(RuntimeError):picker.choose_controls(rows)
        rows=observed_r3_controls();rows.append(dict(rows[2],hwnd=123456))
        with self.assertRaises(RuntimeError):picker.choose_controls(rows)

    def test_only_known_filename_and_open_roles_are_admitted(self):
        self.assertEqual(picker.choose_controls(controls()),(21,22))
        for change in ({'id':999},{'class':'DirectUIHWND'},{'parents':[10]},{'enabled':False}):
            rows=controls();rows[1].update(change)
            with self.assertRaises(RuntimeError):picker.choose_controls(rows)
        rows=controls();rows.append(dict(rows[1],hwnd=23))
        with self.assertRaises(RuntimeError):picker.choose_controls(rows)
        rows=controls();rows[2]['class']='Edit'
        with self.assertRaises(RuntimeError):picker.choose_controls(rows)

    def test_exact_path_precedes_open_and_recheck_rejects_foreign_change(self):
        class FakePicker:
            def __init__(self,foreign=False):self.events=[];self.foreign=foreign
            def rows(self,parent=None):
                rows=controls() if parent else [dialog()]
                if parent and self.foreign and self.events:rows[1]['pid']=99
                return rows
            def set_text(self,hwnd,path):self.events.append(('verified-text',hwnd,path))
            def message(self,*args):self.events.append(('message',*args))
        api=FakePicker();path='C:/known/Qwen3.5-4B-Q4_K_M.gguf'
        picker.drive(api,42,path,clock=lambda:0)
        self.assertEqual(api.events,[('verified-text',21,path),('message',22,0xF5)])
        api=FakePicker(True)
        with self.assertRaises(RuntimeError):picker.drive(api,42,path,clock=lambda:0)
        self.assertEqual(len(api.events),1)

    def test_missing_dialog_has_finite_deadline_and_no_control_writes(self):
        class Missing:
            def rows(self):return []
        ticks=iter([0,0,1,2])
        with self.assertRaises(TimeoutError):
            picker.drive(Missing(),42,'exact',seconds=2,clock=lambda:next(ticks),sleep=lambda _:None)

    def test_readback_mismatch_never_reaches_open(self):
        class Reject:
            def rows(self,parent=None):return controls() if parent else [dialog()]
            def set_text(self,*args):raise RuntimeError('readback mismatch')
            def message(self,*args):raise AssertionError('must not click')
        with self.assertRaisesRegex(RuntimeError,'readback'):
            picker.drive(Reject(),42,'exact',clock=lambda:0)

    def test_win32_filename_message_reads_back_exact_value_without_os_calls(self):
        class Messages:
            def __init__(self,returned):self.returned=returned;self.written=None
            def message(self,hwnd,message,wparam=0,lparam=0):
                if message==0xC:self.written=ctypes.wstring_at(lparam);return 1
                if message==0xD:
                    value=ctypes.create_unicode_buffer(self.returned)
                    ctypes.memmove(lparam,ctypes.addressof(value),ctypes.sizeof(value))
                    return len(self.returned)
                raise AssertionError('Unexpected message')
        exact='C:/known/Qwen3.5-4B-Q4_K_M.gguf';api=Messages(exact)
        picker.Win32.set_text(api,21,exact);self.assertEqual(api.written,exact)
        with self.assertRaisesRegex(RuntimeError,'read-back'):
            picker.Win32.set_text(Messages('other.gguf'),21,exact)


class SupervisorTests(unittest.TestCase):
    def wrapper(self):
        spec=importlib.util.spec_from_file_location('quiz_gpu_supervisor',Path(__file__).with_name('supervise-quiz-gpu.py'))
        module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module

    def test_plan_never_probes_hashes_writes_or_launches_and_reports_requested_model(self):
        module=self.wrapper()
        with patch.object(module,'sha',side_effect=AssertionError('hash')), \
             patch.object(module,'run_native',side_effect=AssertionError('runtime')), \
             patch.object(Path,'read_text',side_effect=AssertionError('read')), \
             patch.object(Path,'read_bytes',side_effect=AssertionError('read')), \
             patch.object(Path,'mkdir',side_effect=AssertionError('write')), \
             patch.object(module.shutil,'which',return_value='NODE'), contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(module.main(['--build','C:/build','--fixture','C:/fixture','--output','C:/fresh',
                '--model','C:/models/Qwen3.5-4B-Q4_K_M.gguf','--registry-index','0',
                '--source-commit','a'*40,'--build-manifest-sha256','b'*64,'--plan']),0)
        plan=json.loads(out.getvalue());self.assertFalse(plan['model_execution']);self.assertTrue(plan['requested_model_execution'])
        self.assertEqual(plan['timeout_seconds'],1245)
        self.assertNotIn('--import',plan['argv'])
        self.assertEqual(plan['approved_build_manifest_sha256'],'b'*64)

    def test_build_approval_binds_actual_dirty_source_map_not_only_head(self):
        module=self.wrapper()
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/'result.json'
            receipt={'source_commit':'a'*40,'source_unchanged':True,'source_sha256':{'source.rs':'original'}}
            raw=json.dumps(receipt).encode();path.write_bytes(raw)
            approved=hashlib.sha256(raw).hexdigest()
            self.assertEqual(module.approved_build(Path(directory),approved),receipt)
            receipt['source_sha256']['source.rs']='dirty-but-unchanged-during-build'
            path.write_text(json.dumps(receipt))
            with self.assertRaisesRegex(RuntimeError,'approved SHA256'):
                module.approved_build(Path(directory),approved)

    def test_source_pins_reject_pre_admission_and_post_cleanup_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);source=root/'harness.py';source.write_text('reviewed')
            pins={'harness.py':p.sha(source)};phase=p.Phase('model',('FAKE',),root,{})
            source.write_text('changed before admission')
            with patch.object(p,'run_owned',side_effect=AssertionError('must not launch')), \
                 patch.object(p,'stage_runtime_dlls',side_effect=AssertionError('must not stage')), \
                 contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(p.run_native(phase,root,root/'pre',model_execution=True,source_pins=pins),1)
            source.write_text('reviewed')
            def runtime(*args,**kwargs):
                source.write_text('changed during run')
                return {'state':'passed','model_execution':True,'owned_processes_after_cleanup':0}
            with patch.object(p,'run_owned',side_effect=runtime),patch.object(p,'stage_runtime_dlls'), \
                 patch.object(p,'job_api',return_value='mock'),contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(p.run_native(phase,root,root/'post',model_execution=True,source_pins=pins),1)
            result=json.loads((root/'post/supervisor.json').read_text())
            self.assertFalse(result['harness_source_unchanged'])
            self.assertEqual(result['harness_source_sha256'],pins)
            self.assertEqual(result['harness_source_sha256_after'],{'harness.py':p.sha(source)})

    def test_model_flag_and_longer_bound_preserve_owned_cleanup(self):
        api=FakeApi();child=FakeChild(api)
        with tempfile.TemporaryDirectory() as directory, patch.object(p.subprocess,'Popen',return_value=child),patch.object(p.time,'sleep'):
            result=p.run_owned((p.Phase('model',('FAKE',),Path(directory),{}),),directory,api,
                               limit=1245,quiescent=True,model_execution=True)
        self.assertTrue(result['model_execution']);self.assertEqual(result['state'],'passed')
        self.assertEqual(result['owned_processes_after_cleanup'],0)
        self.assertEqual(api.events[-1],'close');self.assertIn('terminate',api.events)

    def test_native_runner_passes_explicit_flag_and_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            output=Path(directory)/'out';phase=p.Phase('model',('FAKE',),Path(directory),{})
            with patch.object(p,'stage_runtime_dlls'),patch.object(p,'job_api',return_value='api'), \
                 patch.object(p,'run_owned',return_value={'state':'passed','model_execution':True}) as run, \
                 contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(p.run_native(phase,Path(directory),output,model_execution=True,limit=1245),0)
            self.assertEqual(run.call_args.kwargs,dict(limit=1245,quiescent=True,model_execution=True))
            self.assertTrue(json.loads((output/'supervisor.json').read_text())['model_execution'])


if __name__ == '__main__':
    unittest.main()
