import importlib.util
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location('bundle_integrity', Path(__file__).with_name('tauri-bundle-integrity.py'))
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


class BundleIntegrityTests(unittest.TestCase):
    def test_exact_marker_only(self):
        original = b'MZ-padding' + module.OLD + b'-trailer'
        changed = module.nsis_bytes(original)
        self.assertEqual(changed, b'MZ-padding' + module.NEW + b'-trailer')
        self.assertEqual(sum(a != b for a, b in zip(original, changed)), 3)

    def test_missing_duplicate_or_already_patched_marker_rejected(self):
        for original in (b'MZ', module.OLD * 2, module.NEW):
            with self.assertRaises(ValueError):
                module.nsis_bytes(original)

    def test_exact_known_manifest_normalization_restores_original_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            before, current = Path(temp) / 'before', Path(temp) / 'Cargo.toml'
            original = b'tauri-build = "2"\r\ntauri = "2"\r\n'
            before.write_bytes(original)
            normalized = b'tauri-build = { version = "2", features = [] }\ntauri = { version = "2", features = [] }\n'
            current.write_bytes(normalized)
            module.restore_manifest(before, current)
            self.assertEqual(current.read_bytes(), original)
            self.assertEqual((Path(temp) / 'Cargo.toml.tauri-normalized').read_bytes(), normalized)

    def test_unrelated_edit_preserved_and_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            before, current = Path(temp) / 'before', Path(temp) / 'Cargo.toml'
            before.write_text('tauri = "2"\n')
            current.write_text('tauri = { version = "2", features = ["danger"] }\n')
            changed = current.read_bytes()
            with self.assertRaises(ValueError):
                module.restore_manifest(before, current)
            self.assertEqual(current.read_bytes(), changed)


if __name__ == '__main__':
    unittest.main()
