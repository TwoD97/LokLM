"""Offline provenance regressions; no Cargo, downloads or application launch."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
import hashlib
from unittest.mock import patch


SPEC = importlib.util.spec_from_file_location(
    'collect_licenses', Path(__file__).with_name('collect-licenses.py'))
collector = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(collector)


class NoticeProvenanceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.repo = Path(self.temp.name)
        self.native = self.repo / 'native'
        self.native.mkdir()
        (self.repo / 'LICENSE').write_text('First-party notice', encoding='utf-8')
        (self.native / 'Cargo.lock').write_text('synthetic lock', encoding='utf-8')
        self.enterContext(patch.object(collector, 'REPO', self.repo))
        self.enterContext(patch.object(collector, 'NATIVE', self.native))

    def package(self, name, *, member=False, source=None, license_file=None):
        folder = self.native / ('crates' if member else 'vendor') / name
        folder.mkdir(parents=True)
        manifest = folder / 'Cargo.toml'
        manifest.write_text('[package]\n', encoding='utf-8')
        return {'name': name, 'version': '1.0.0', 'manifest_path': str(manifest),
                '_workspaceMember': member, 'source': source,
                'license_file': license_file, 'license': 'MIT'}

    def test_vendored_notice_is_its_own_not_project_license(self):
        package = self.package('third-party')
        own = Path(package['manifest_path']).parent / 'LICENSE-MIT'
        own.write_text('Third-party copyright and terms', encoding='utf-8')
        provenance, paths = collector.notice_files(package)
        self.assertEqual(provenance, 'third-party-path')
        self.assertEqual(paths, [(own, Path('LICENSE-MIT'))])
        self.assertNotIn(self.repo / 'LICENSE', [p for p, _ in paths])

    def test_path_package_without_text_remains_missing(self):
        package = self.package('missing-third-party')
        self.assertEqual(collector.notice_files(package), ('third-party-path', []))

    def test_actual_member_can_use_project_notice(self):
        package = self.package('loklm-example', member=True)
        self.assertEqual(collector.notice_files(package),
                         ('workspace-member', [(self.repo / 'LICENSE', Path('LICENSE'))]))

    def test_registry_notice_retains_package_scope(self):
        package = self.package('registry-example', source='registry+synthetic')
        own = Path(package['manifest_path']).parent / 'COPYING'
        own.write_text('Registry notice', encoding='utf-8')
        self.assertEqual(collector.notice_files(package), ('registry', [(own, Path('COPYING'))]))

    def test_external_license_file_is_rejected(self):
        package = self.package('unsafe', license_file='../../outside-LICENSE')
        with self.assertRaisesRegex(ValueError, 'External license path'):
            collector.notice_files(package)

    def test_full_inventory_does_not_cover_missing_vendor_with_project_license(self):
        member = self.package('loklm-example', member=True)
        vendor = self.package('third-party')
        missing = self.package('missing-third-party')
        vendor_notice = Path(vendor['manifest_path']).parent / 'LICENSE'
        vendor_notice.write_text('Vendor notice', encoding='utf-8')
        packages = {p['name']: p for p in [member, vendor, missing]}
        output = self.native / 'artifacts' / 'test-inventory'
        with patch.object(collector, 'graph', return_value=packages), contextlib.redirect_stdout(io.StringIO()):
            code = collector.collect(output)
        report = json.loads((output / 'manifest.json').read_text(encoding='utf-8'))
        self.assertEqual(code, 2)
        self.assertEqual([p['name'] for p in report['missingText']], ['missing-third-party'])
        rows = {p['name']: p for p in report['packages']}
        self.assertEqual(rows['third-party']['source'], 'third-party-path')
        self.assertEqual(rows['third-party']['noticeProvenance'], 'third-party-path')
        self.assertEqual((output / rows['third-party']['texts'][0]['path']).read_text(), 'Vendor notice')
        self.assertEqual(rows['missing-third-party']['texts'], [])

    def test_graph_uses_workspace_members_not_source_null(self):
        member = self.package('loklm-example', member=True)
        vendor = self.package('third-party')
        for package in [member, vendor]:
            package.pop('_workspaceMember')
            package['id'] = package['name']
        metadata = {'packages': [member, vendor], 'workspace_members': ['loklm-example'],
                    'resolve': {'nodes': [
                        {'id': 'loklm-example', 'deps': [{'pkg': 'third-party', 'dep_kinds': [{'kind': None}]}]},
                        {'id': 'third-party', 'deps': []}]}}
        with patch.object(collector.subprocess, 'run') as run:
            run.return_value.stdout = json.dumps(metadata)
            result = collector.graph('synthetic-target', 'loklm-example')
        self.assertTrue(result['loklm-example']['_workspaceMember'])
        self.assertFalse(result['third-party']['_workspaceMember'])

    def test_cuda_inventory_records_feature_and_only_enables_it_for_desktop(self):
        output = self.native / 'artifacts' / 'cuda-inventory'
        with patch.object(collector, 'graph', return_value={}) as graph, contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(collector.collect(output, cuda=True), 0)
        self.assertEqual(graph.call_args_list[0].args,
                         ('x86_64-pc-windows-msvc', 'loklm-native', ('loklm-native/gpu-cuda',)))
        self.assertEqual(graph.call_args_list[1].args, ('wasm32-unknown-unknown', 'loklm-ui', ()))
        report = json.loads((output / 'manifest.json').read_text())
        self.assertEqual(report['desktopFeatures'], ['gpu-cuda'])
        self.assertFalse(report['nativeRuntimeLibrariesIncluded'])

    def test_embedded_eld_is_collected_and_changed_data_rejected(self):
        root = self.native / 'crates/core/vendor/eld-original'
        root.mkdir(parents=True)
        generated = {}
        for name in ['LICENSE', 'metadata.json', 'ngrams.bin', 'unicode-flags.bin']:
            data = ('Synthetic ' + name).encode()
            (root / name).write_bytes(data)
            generated[name] = {'sha256': hashlib.sha256(data).hexdigest(), 'bytes': len(data)}
        (root / 'PROVENANCE.json').write_text(json.dumps({
            'source': 'Synthetic original ELD', 'generated': generated,
            'sourceHashes': {'LICENSE': generated['LICENSE']['sha256']}}))
        output = self.native / 'artifacts/embedded'
        with patch.object(collector, 'graph', return_value={}), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(collector.collect(output), 0)
        report = json.loads((output / 'manifest.json').read_text())
        self.assertEqual(report['embeddedAssets'][0]['name'], 'eld')
        self.assertEqual((output / 'eld-2.0.3/LICENSE').read_bytes(), (root / 'LICENSE').read_bytes())
        self.assertTrue((output / 'eld-2.0.3/LOKLM-CHANGES.txt').exists())
        (root / 'ngrams.bin').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'differs from recorded provenance'):
            collector.embedded_notices(self.native / 'artifacts/rejected')

    def test_embedded_detector_without_notice_fails(self):
        source = self.native / 'crates/core/src/language.rs'
        source.parent.mkdir(parents=True)
        source.write_text('// detector')
        with self.assertRaisesRegex(ValueError, 'notice/provenance is missing'):
            collector.embedded_notices(self.native / 'artifacts/rejected')


if __name__ == '__main__':
    unittest.main()
