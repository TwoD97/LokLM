"""Synthetic compiler-release admission; no compiler or application launch."""
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('tasks_queue', Path(__file__).with_name('queue-tasks-validation.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class ReleaseTests(unittest.TestCase):
    def test_terminal_state_and_quiescence_are_both_required(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            self.assertFalse(module.compiler_released(path))
            (path / 'queue.json').write_text(json.dumps({'state': 'compiler_running'}))
            self.assertFalse(module.compiler_released(path))
            (path / 'queue.json').write_text(json.dumps({'state': 'compiler_failed'}))
            (path / 'status.json').write_text(json.dumps({'state': 'finished', 'owned_active_processes': 1}))
            self.assertFalse(module.compiler_released(path))
            (path / 'status.json').write_text(json.dumps({'state': 'finished', 'owned_active_processes': 0}))
            with patch.object(module.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, '1\n')):
                self.assertFalse(module.compiler_released(path))
            with patch.object(module.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, '0\n')):
                self.assertTrue(module.compiler_released(path))
            with patch.object(module.subprocess, 'run', side_effect=subprocess.TimeoutExpired([], 15)):
                with self.assertRaises(subprocess.TimeoutExpired):
                    module.compiler_released(path)


if __name__ == '__main__':
    unittest.main()
