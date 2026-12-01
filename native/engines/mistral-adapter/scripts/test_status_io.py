import ctypes
import json
import os
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import patch

from status_io import write_status


def locked_error():
    error = PermissionError('synthetic Windows reader lock')
    error.winerror = 32
    return error


class StatusTests(unittest.TestCase):
    def test_transient_replace_retains_old_json_until_atomic_success(self):
        with tempfile.TemporaryDirectory() as root:
            target = Path(root) / 'status.json'
            target.write_text('{"state":"old"}', encoding='utf-8')
            replace = Path.replace
            attempts = []

            def transient(source, destination):
                attempts.append(1)
                self.assertEqual(json.loads(target.read_text())['state'], 'old')
                if len(attempts) < 3:
                    raise locked_error()
                return replace(source, destination)

            with patch.object(Path, 'replace', transient), patch('status_io.time.sleep') as sleep:
                write_status(target, {'state': 'new'})
            self.assertEqual(len(attempts), 3)
            self.assertEqual(sleep.call_count, 2)
            self.assertEqual(json.loads(target.read_text())['state'], 'new')
            self.assertFalse(target.with_suffix('.tmp').exists())

    def test_permanent_lock_is_bounded_and_preserves_old_status(self):
        with tempfile.TemporaryDirectory() as root:
            target = Path(root) / 'status.json'
            target.write_text('{"state":"old"}', encoding='utf-8')
            with patch.object(Path, 'replace', side_effect=locked_error()) as replace, patch('status_io.time.sleep') as sleep:
                with self.assertRaises(PermissionError):
                    write_status(target, {'state': 'new'})
            self.assertEqual(replace.call_count, 101)
            self.assertEqual(sleep.call_count, 100)
            self.assertEqual(json.loads(target.read_text())['state'], 'old')

    def test_other_errors_and_invalid_json_fail_without_retry(self):
        with tempfile.TemporaryDirectory() as root:
            target = Path(root) / 'status.json'
            with patch.object(Path, 'replace', side_effect=OSError('disk error')), patch('status_io.time.sleep') as sleep:
                with self.assertRaises(OSError):
                    write_status(target, {'state': 'new'})
                sleep.assert_not_called()
            with self.assertRaises(ValueError):
                write_status(target, {'invalid': float('nan')})

    @unittest.skipUnless(os.name == 'nt', 'actual Windows file sharing')
    def test_real_windows_reader_denies_replace_then_releases(self):
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        kernel.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32,
                                      ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p]
        kernel.CreateFileW.restype = ctypes.c_void_p
        kernel.CloseHandle.argtypes = [ctypes.c_void_p]
        kernel.CloseHandle.restype = ctypes.c_int
        with tempfile.TemporaryDirectory() as root:
            target = Path(root) / 'status.json'
            target.write_text('{"state":"old"}', encoding='utf-8')
            handle = kernel.CreateFileW(str(target), 0x80000000, 1, None, 3, 0x80, None)
            self.assertNotEqual(handle, ctypes.c_void_p(-1).value)
            self.assertIsNotNone(handle)
            try:
                target.with_suffix('.probe').write_text('{}', encoding='utf-8')
                with self.assertRaises(PermissionError):
                    target.with_suffix('.probe').replace(target)
            except BaseException:
                kernel.CloseHandle(handle)
                raise
            closed = []
            timer = threading.Timer(.2, lambda: closed.append(kernel.CloseHandle(handle)))
            timer.start()
            try:
                write_status(target, {'state': 'new'})
            finally:
                timer.join()
            self.assertEqual(closed, [1])
            self.assertEqual(json.loads(target.read_text())['state'], 'new')


if __name__ == '__main__':
    unittest.main()
