"""Offline checks for upstream-manifest evidence; no download or Cargo process."""
import importlib.util
from pathlib import Path
import sys
import unittest

sys.dont_write_bytecode = True
SPEC = importlib.util.spec_from_file_location(
    'notice_audit', Path(__file__).with_name('audit-upstream-notices.py'))
audit = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(audit)


class ManifestEvidenceTests(unittest.TestCase):
    package = {'name': 'sample', 'version': '1.2.3', 'license': 'MIT'}
    manifest = b'[package]\nname="sample"\nversion="1.2.3"\nlicense="MIT"\n'

    def test_exact_clean_manifest_and_declaration(self):
        result = audit.compare_manifest(self.package, self.manifest, self.manifest, {}, False)
        self.assertTrue(result['cleanManifestEvidence'])

    def test_dirty_publication_cannot_become_clean(self):
        result = audit.compare_manifest(self.package, self.manifest, self.manifest, {}, True)
        self.assertTrue(result['manifestAndDeclarationMatch'])
        self.assertFalse(result['cleanManifestEvidence'])

    def test_changed_manifest_keeps_review_open(self):
        result = audit.compare_manifest(self.package, self.manifest + b'# published change\n',
                                        self.manifest, {}, False)
        self.assertFalse(result['originalManifestByteIdentical'])
        self.assertFalse(result['cleanManifestEvidence'])

    def test_wrong_name_version_or_license_keeps_review_open(self):
        for key in ('name', 'version', 'license'):
            with self.subTest(key=key):
                package = {**self.package, key: 'different'}
                result = audit.compare_manifest(package, self.manifest, self.manifest, {}, False)
                self.assertFalse(result['cleanManifestEvidence'])

    def test_workspace_declaration_requires_actual_workspace_value(self):
        manifest = b'[package]\nname="sample"\nversion.workspace=true\nlicense.workspace=true\n'
        self.assertFalse(audit.compare_manifest(self.package, manifest, manifest, {}, False)['cleanManifestEvidence'])
        workspace = {'workspace': {'package': {'version': '1.2.3', 'license': 'MIT'}}}
        self.assertTrue(audit.compare_manifest(self.package, manifest, manifest, workspace, False)['cleanManifestEvidence'])

    def test_repository_requires_exact_revision_and_safe_path(self):
        revision = 'a' * 40
        self.assertEqual(audit.repository_coordinates('https://github.com/team/repo.git', revision, 'crates/pkg'),
                         'https://raw.githubusercontent.com/team/repo/' + revision + '/')
        self.assertEqual(audit.repository_coordinates('https://github.com/team/repo/tree/master/crates/pkg', revision, 'crates/pkg'),
                         'https://raw.githubusercontent.com/team/repo/' + revision + '/')
        for repository, rev, path in [
            ('https://example.invalid/team/repo', revision, ''),
            ('https://github.com/team/repo', 'main', ''),
            ('https://github.com/team/repo', revision, '../pkg'),
            ('https://github.com/team/repo', revision, '/pkg'),
            ('https://github.com/team/repo', revision, 'C:/pkg'),
            ('https://github.com/team/repo', revision, 'a\\pkg'),
            ('https://github.com/team/repo/tree/master/wrong', revision, 'crates/pkg'),
        ]:
            with self.subTest(repository=repository, rev=rev, path=path), self.assertRaises(ValueError):
                audit.repository_coordinates(repository, rev, path)


if __name__ == '__main__':
    unittest.main()
