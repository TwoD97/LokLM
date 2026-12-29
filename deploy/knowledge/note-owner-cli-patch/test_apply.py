"""Pure source test using the explicitly supplied, already downloaded pinned files."""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("owner_patch", Path(__file__).with_name("apply.py"))
patch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(patch)


class PinnedHookTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="loklm-owner-patch-synthetic-")
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        source = Path(os.environ["LOKLM_NOTE_OWNER_SOURCE_CACHE"])
        for relative in patch.PINNED:
            target = self.root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((source / target.name).read_bytes())

    def test_exact_sources_plan_hook_after_daemon_settings_and_no_other_branch(self):
        result = patch.planned(self.root)
        self.assertEqual(len(result), 3)
        command = result["src/apps/cli/commands/runCommand.ts"].decode()
        self.assertEqual(command.count("await startNoteOwnerAfterInitialSync(core);"), 1)
        self.assertLess(command.rfind("await restoreSyncSettings();"), command.index("await startNoteOwnerAfterInitialSync(core);"))
        self.assertLess(command.index("await startNoteOwnerAfterInitialSync(core);"), command.index('if (options.command === "sync")'))
        self.assertFalse((self.root / "src/apps/cli/NoteOwner.ts").exists())

    def test_changed_source_is_rejected_before_any_write(self):
        target = self.root / next(iter(patch.PINNED))
        target.write_bytes(target.read_bytes() + b"\n")
        with self.assertRaises(ValueError):
            patch.planned(self.root)
        self.assertFalse((self.root / "src/apps/cli/NoteOwner.ts").exists())

    def test_existing_shim_is_never_overwritten(self):
        target = self.root / "src/apps/cli/NoteOwner.ts"
        target.write_bytes(b"synthetic existing owner")
        with self.assertRaises(ValueError):
            patch.planned(self.root)
        self.assertEqual(target.read_bytes(), b"synthetic existing owner")


if __name__ == "__main__":
    unittest.main()
