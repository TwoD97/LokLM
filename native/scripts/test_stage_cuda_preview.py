"""Synthetic packaging admission tests; no compiler, application, or GPU."""
import copy
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location('cuda_preview', Path(__file__).with_name('stage-cuda-preview.py'))
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


class PreviewTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.count = 0
        lock = self.file('native/Cargo.lock', b'lock')
        admission = self.record('admission.json', {'source_files': [lock], 'dist_files': []})
        exe = self.file('normal.exe', b'accepted synthetic binary')
        build = {'state': 'complete', 'exit_code': 0, 'owned_active_processes': 0,
                 'normal_executable': True, 'features': ['gpu-cuda'], 'source_unchanged': True,
                 'dist_unchanged': True, 'historical_artifacts_unchanged': True,
                 'admission_sha256': admission['sha256'], 'preserved_executable': exe,
                 'environment_overrides': {'CMAKE_CUDA_ARCHITECTURES': '120a-real'}}
        inventory = {'cargoLockSha256': lock['sha256'], 'desktopFeatures': ['gpu-cuda'],
                     'packages': [], 'missingText': [{'name': 'deliberately-unresolved'}]}
        payload = [{**exe, 'destination': 'loklm-native.exe'}]
        for name in sorted(module.DLLS):
            payload.append({**self.file(name, name.encode()), 'destination': name})
        for name in ('licenses/NVIDIA-EULA.txt', 'licenses/NVIDIA-LICENSE.txt',
                     'licenses/LOKLM-LICENSE.txt', 'README.txt'):
            payload.append({**self.file(name, b'synthetic notice'), 'destination': name})
        self.manifest = {'schema': 1, 'purpose': 'local-cuda-preview', 'cuda_architectures': '120a-real',
                         'build': self.record('build.json', build), 'admission': admission,
                         'acceptance': self.record('accepted.json', {'accepted': True, 'normal': exe}),
                         'inventory': self.record('inventory/manifest.json', inventory), 'payload': payload}
        self.manifest['pe_review'] = self.record('pe.json', {'files': [
            {'file': r, 'imports': ['KERNEL32.dll']} for r in payload[:6]]})
        self.output = self.root / 'new-preview'

    def file(self, name, data):
        p = self.root / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
        # Source admission paths are relative; the actual EXE may be absolute.
        return {'path': name, 'bytes': len(data), 'sha256': module.sha(p)}

    def record(self, name, data):
        return self.file(name, json.dumps(data).encode())

    def write_manifest(self):
        p = self.root / 'package-input.json'
        p.write_text(json.dumps(self.manifest))
        return p

    def change_record(self, key, edit):
        row = self.manifest[key]
        data = json.loads((self.root / row['path']).read_text())
        edit(data)
        self.manifest[key] = self.record(row['path'], data)

    def test_stage_exact_files_and_preserve_unresolved_notices(self):
        result = module.stage(self.write_manifest(), self.output, root=self.root)
        self.assertEqual(result['state'], 'staged')
        self.assertEqual(result['missing_notice_count'], 1)
        self.assertFalse(result['public_distribution_ready'])
        self.assertFalse(result['runtime_tested_from_package'])
        for row in result['files']:
            module.verify(row, self.output)

    def test_validation_writes_no_stage(self):
        module.stage(self.write_manifest(), self.output, validate_only=True, root=self.root)
        self.assertFalse(self.output.exists())

    def test_embedded_eld_notices_are_required_and_copied(self):
        self.file('native/crates/core/vendor/eld-original/PROVENANCE.json', b'{}')
        with self.assertRaisesRegex(ValueError, 'ELD notices'):
            module.plan(self.manifest, self.root)
        texts = []
        for name in ('LICENSE', 'PROVENANCE.json', 'LOKLM-CHANGES.txt'):
            row = self.file('inventory/eld-2.0.3/' + name, b'original notice ' + name.encode())
            texts.append({**row, 'path': 'eld-2.0.3/' + name})
        self.change_record('inventory', lambda d: d.update(embeddedAssets=[
            {'name': 'eld', 'version': '2.0.3', 'texts': texts}]))
        manifest = self.write_manifest()
        module.stage(manifest, self.output, root=self.root)
        for row in texts:
            self.assertEqual((self.output / 'licenses/dependencies' / row['path']).read_bytes(),
                             (self.root / 'inventory' / row['path']).read_bytes())
        module.verify_package(manifest, self.output, root=self.root)
        (self.output / 'licenses/dependencies/eld-2.0.3/LICENSE').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'differs'):
            module.verify_package(manifest, self.output, root=self.root)

    def test_verify_package_rejects_extra_dll_and_changed_notice(self):
        manifest = self.write_manifest()
        module.stage(manifest, self.output, root=self.root)
        module.verify_package(manifest, self.output, root=self.root)
        extra = self.output / 'unexpected.dll'
        extra.write_bytes(b'not admitted')
        with self.assertRaisesRegex(ValueError, 'unexpected'):
            module.verify_package(manifest, self.output, root=self.root)
        extra.unlink()
        (self.output / 'README.txt').write_text('changed')
        with self.assertRaisesRegex(ValueError, 'differs'):
            module.verify_package(manifest, self.output, root=self.root)

    def test_cannot_replace_existing_folder(self):
        self.output.mkdir()
        sentinel = self.output / 'keep'
        sentinel.write_text('keep')
        with self.assertRaisesRegex(ValueError, 'Destination exists'):
            module.stage(self.write_manifest(), self.output, root=self.root)
        self.assertEqual(sentinel.read_text(), 'keep')

    def test_reject_changed_source_or_binary(self):
        for name in ('native/Cargo.lock', 'normal.exe'):
            original = (self.root / name).read_bytes()
            (self.root / name).write_bytes(original + b'changed')
            with self.assertRaises(ValueError):
                module.plan(self.manifest, self.root)
            (self.root / name).write_bytes(original)

    def test_reject_ui_adapter_or_wrong_architecture_or_failed_build(self):
        original = copy.deepcopy(self.manifest)
        for key, value in [('normal_executable', False), ('features', ['gpu-cuda', 'ui-test']),
                           ('exit_code', 124), ('owned_active_processes', 1)]:
            self.change_record('build', lambda d: d.update({key: value}))
            with self.assertRaises(ValueError):
                module.plan(self.manifest, self.root)
            self.manifest = copy.deepcopy(original)
            # Restore the record bytes as well as the manifest hash.
            self.setUp_record_restore(original)
        self.manifest['cuda_architectures'] = 'all'
        with self.assertRaisesRegex(ValueError, 'architecture'):
            module.plan(self.manifest, self.root)

    def setUp_record_restore(self, original):
        # Restore only fields mutated in the preceding admission-negative test.
        p = self.root / original['build']['path']
        data = json.loads(p.read_text())
        data.update(normal_executable=True, features=['gpu-cuda'], exit_code=0, owned_active_processes=0)
        restored = self.record(original['build']['path'], data)
        self.assertEqual(restored, original['build'])

    def test_reject_common_notice_inventory(self):
        self.change_record('inventory', lambda d: d.update(desktopFeatures=[]))
        with self.assertRaisesRegex(ValueError, 'notice graph'):
            module.plan(self.manifest, self.root)

    def test_reject_path_escapes_ads_reserved_and_case_collision(self):
        for name in ('../escape', '/absolute', 'C:/absolute', 'foo:stream', 'foo\\bar',
                     'nul.txt', 'foo/../bar', 'foo./bar', 'foo//bar'):
            with self.subTest(name=name), self.assertRaises(ValueError):
                module.destination(name)
        self.manifest['payload'].append({**self.manifest['payload'][0], 'destination': 'LOKLM-NATIVE.EXE'})
        with self.assertRaisesRegex(ValueError, 'Duplicate'):
            module.plan(self.manifest, self.root)

    def test_reject_driver_dll_payload(self):
        self.manifest['payload'].append({**self.file('nvcuda.dll', b'not redistributed'), 'destination': 'nvcuda.dll'})
        with self.assertRaisesRegex(ValueError, 'DLL set'):
            module.plan(self.manifest, self.root)

    def test_runtime_dll_must_match_pe_review(self):
        self.manifest['payload'][1] = {**self.file('different.dll', b'different runtime'),
                                       'destination': self.manifest['payload'][1]['destination']}
        with self.assertRaisesRegex(ValueError, 'PE review'):
            module.plan(self.manifest, self.root)

    def test_copy_mismatch_does_not_create_success_report(self):
        with patch.object(module.shutil, 'copyfileobj', side_effect=lambda src, dst, size: dst.write(b'wrong')):
            with self.assertRaises(ValueError):
                module.stage(self.write_manifest(), self.output, root=self.root)
        self.assertFalse((self.output / 'package-report.json').exists())


if __name__ == '__main__':
    unittest.main()
