"""Harness-only classic Win32 picker driver. No focus, keyboard, clipboard or app bypass.

Unsupported modern/DirectUI layouts fail closed. Import is pure on every platform.
"""
import argparse
import ctypes
from ctypes import wintypes as W
import json
from pathlib import Path
import time

TITLE = 'Select Qwen3.5-4B-Q4_K_M.gguf'


def choose_dialog(rows, pid):
    matches = [r for r in rows if r['pid'] == pid and r['class'] == '#32770'
               and r['title'] == TITLE and r['visible']]
    if len(matches) > 1:
        raise RuntimeError('Ambiguous owned model dialogs')
    if not matches:
        return None
    row = matches[0]
    # Actual r3 normal-app picker is ownerless. Its unique exact title/class and
    # freshly spawned process PID remain mandatory; any foreign owner rejects.
    if any(owner_pid != pid for owner_pid in row['owners']):
        raise RuntimeError('Dialog owner chain does not belong exclusively to spawned app')
    return row['hwnd']


def choose_controls(rows):
    # Explorer classic filename ComboBoxEx32/ComboBox ID 1148, or legacy Edit 1152.
    combos = {r['hwnd'] for r in rows if r['id'] == 1148
              and r['class'] in ('ComboBoxEx32', 'ComboBox')}
    by_handle = {r['hwnd']: r for r in rows}

    def observed_edit_1148(row):
        # Actual r3: Edit1148 -> ComboBox1148 -> ComboBoxEx32 1148 -> dialog.
        # Do not admit a bare Edit1148 or an address/search field by ID alone.
        parents = row.get('parents', [])
        if row['id'] != 1148 or len(parents) != 3:
            return False
        for index, role in enumerate(('ComboBox', 'ComboBoxEx32')):
            parent = by_handle.get(parents[index], {})
            if not (parent.get('class') == role and parent.get('id') == 1148
                    and parent.get('pid') == row['pid'] and parent.get('visible')
                    and parent.get('enabled') and parent.get('parents') == parents[index + 1:]):
                return False
        return True

    edits = [r for r in rows if r['class'] == 'Edit' and r['visible'] and r['enabled']
             and ((r['id'] == 1152) or (r['id'] == 1001 and combos.intersection(r['parents']))
                  or observed_edit_1148(r))]
    buttons = [r for r in rows if r['id'] == 1 and r['class'] == 'Button'
               and r['visible'] and r['enabled']]
    if len(edits) != 1 or len(buttons) != 1:
        raise RuntimeError('Unsupported or ambiguous filename Edit / Open ID 1 controls')
    return edits[0]['hwnd'], buttons[0]['hwnd']


class Win32:
    def __init__(self, pid):
        self.owned_pid = pid
        self.u = ctypes.WinDLL('user32', use_last_error=True)
        self.callback = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
        self.u.EnumWindows.argtypes = [self.callback, W.LPARAM]
        self.u.EnumChildWindows.argtypes = [W.HWND, self.callback, W.LPARAM]
        self.u.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
        self.u.GetWindow.argtypes = [W.HWND, W.UINT]; self.u.GetWindow.restype = W.HWND
        self.u.GetParent.argtypes = [W.HWND]; self.u.GetParent.restype = W.HWND
        self.u.GetDlgCtrlID.argtypes = [W.HWND]
        for name in ('IsWindowVisible', 'IsWindowEnabled'):
            getattr(self.u, name).argtypes = [W.HWND]
        for name in ('GetWindowTextW', 'GetClassNameW'):
            getattr(self.u, name).argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
        self.u.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM,
                                              W.UINT, W.UINT, ctypes.POINTER(ctypes.c_size_t)]
        self.u.SendMessageTimeoutW.restype = W.LPARAM

    def pid(self, hwnd):
        value = W.DWORD(); self.u.GetWindowThreadProcessId(hwnd, ctypes.byref(value))
        return value.value

    def text(self, hwnd, method='GetWindowTextW'):
        # GetClassNameW rejects a 32768-character buffer (ERROR_INSUFFICIENT_BUFFER).
        # A failed class read must not silently look like an absent dialog.
        buf = ctypes.create_unicode_buffer(512 if method == 'GetClassNameW' else 32768)
        ctypes.set_last_error(0)
        count = getattr(self.u, method)(hwnd, buf, len(buf))
        error = ctypes.get_last_error()
        if (not count and (error or method == 'GetClassNameW')) or count >= len(buf) - 1:
            raise RuntimeError(f'{method} failed or truncated (error {error})')
        return buf.value

    def chain(self, hwnd, owner=False):
        result = []; seen = {hwnd}
        for _ in range(32):
            hwnd = self.u.GetWindow(hwnd, 4) if owner else self.u.GetParent(hwnd)
            if not hwnd:
                return result
            if hwnd in seen:
                break
            seen.add(hwnd); result.append(self.pid(hwnd) if owner else hwnd)
        raise RuntimeError('Cyclic or excessive window chain')

    def rows(self, parent=None):
        rows, errors = [], []
        def append(hwnd, _):
            try:
                pid = self.pid(hwnd)
                if pid != self.owned_pid:
                    if parent is not None:
                        raise RuntimeError('Foreign child control')
                    return True  # Never read another process's window title.
                if len(rows) >= 512:
                    raise RuntimeError('Owned window/control enumeration exceeds bound')
                # Child text can contain filenames. Admission needs only class/ID.
                title = self.text(hwnd) if parent is None else ''
                rows.append(dict(hwnd=hwnd, pid=pid, title=title,
                                 **{'class': self.text(hwnd, 'GetClassNameW')},
                                 visible=bool(self.u.IsWindowVisible(hwnd)),
                                 enabled=bool(self.u.IsWindowEnabled(hwnd)),
                                 id=self.u.GetDlgCtrlID(hwnd),
                                 owners=self.chain(hwnd, True) if parent is None and title == TITLE else [],
                                 parents=self.chain(hwnd) if parent is not None else []))
            except BaseException as error:
                errors.append(error)
                return False
            return True
        callback = self.callback(append)
        if parent is None:
            self.u.EnumWindows(callback, 0)
        else:
            self.u.EnumChildWindows(parent, callback, 0)
        if errors:
            raise errors[0]
        return rows

    def message(self, hwnd, message, wparam=0, lparam=0):
        result = ctypes.c_size_t()
        if not self.u.SendMessageTimeoutW(hwnd, message, wparam, lparam, 2, 2000, ctypes.byref(result)):
            raise RuntimeError('Picker control message timed out or failed')
        return result.value

    def set_text(self, hwnd, text):
        buf = ctypes.create_unicode_buffer(text)
        if not self.message(hwnd, 0x000C, 0, ctypes.addressof(buf)):
            raise RuntimeError('Filename rejected')
        value = ctypes.create_unicode_buffer(32768)
        self.message(hwnd, 0x000D, len(value), ctypes.addressof(value))
        if value.value != text:
            raise RuntimeError('Filename read-back differs from exact pinned path')


def choose_save_controls(rows, dialog):
    """Observed Windows Save dialog hierarchy for transcript export."""
    by_handle = {row['hwnd']: row for row in rows}
    classes = ('ComboBox', 'FloatNotifySink', 'DirectUIHWND', 'DUIViewWndClassName')
    edits = []
    for row in rows:
        parents = row['parents']
        if (row['class'], row['id']) != ('Edit', 1001) or not row['visible'] or not row['enabled']:
            continue
        if len(parents) == 5 and parents[-1] == dialog and all(
            by_handle.get(parent, {}).get('class') == kind
            for parent, kind in zip(parents, classes)
        ):
            edits.append(row)
    buttons = [row for row in rows if row['class'] == 'Button' and row['id'] == 1
               and row['parents'] == [dialog] and row['visible'] and row['enabled']]
    if len(edits) != 1 or len(buttons) != 1:
        raise RuntimeError('Unsupported or ambiguous transcript Save dialog')
    return edits[0]['hwnd'], buttons[0]['hwnd']


def drive(api, pid, path, *, seconds=30, clock=time.monotonic, sleep=time.sleep, saving=False):
    if pid <= 0 or not 1 <= seconds <= 60:
        raise ValueError('Explicit app PID and 1..60 second bound required')
    deadline = clock() + seconds
    while clock() < deadline:
        dialog = choose_dialog(api.rows(), pid)
        if dialog is not None:
            rows = api.rows(dialog)
            if any(row['pid'] != pid for row in rows):
                raise RuntimeError('Foreign child control')
            controls = (lambda values: choose_save_controls(values, dialog)) if saving else choose_controls
            edit, button = controls(rows)
            api.set_text(edit, path)
            # Revalidate ownership, uniqueness and handles after cross-process messages.
            current_rows = api.rows(dialog)
            if (choose_dialog(api.rows(), pid) != dialog
                    or any(row['pid'] != pid for row in current_rows)
                    or controls(current_rows) != (edit, button)):
                raise RuntimeError('Picker ownership/controls changed before Open')
            api.message(button, 0x00F5)
            return dict(pid=pid, title=TITLE, selected_path=path, dialog=dialog,
                        filename_control=edit, open_control=button, method='Win32 owned controls')
        sleep(.1)
    raise TimeoutError('Exact owned model picker was not available within bound')


def owned_snapshot(api, pid):
    """Bounded metadata only; never child text, item contents or foreign titles."""
    windows = [row for row in api.rows() if row['pid'] == pid]
    result = {'pid': pid, 'windows': [], 'truncated': len(windows) > 16,
              'scope': 'owned top-level captions and control metadata only; no file-list text'}
    for row in windows[:16]:
        item = {key: row[key] for key in ('hwnd', 'pid', 'visible', 'enabled', 'id', 'owners') if key in row}
        item.update(title=row.get('title', '')[:256], **{'class': row.get('class', '')[:128]})
        try:
            children = [r for r in api.rows(row['hwnd']) if r['pid'] == pid]
            item['controls'] = [{**{key: r[key] for key in ('hwnd', 'pid', 'visible', 'enabled', 'id') if key in r},
                                 'class': r.get('class', '')[:128], 'parents': r.get('parents', [])[:32]}
                                for r in children[:128]]
            item['controls_truncated'] = len(children) > 128
        except Exception as error:
            item['control_error'] = str(error)[:256]
        result['windows'].append(item)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pid', type=int, required=True)
    parser.add_argument('--model', type=Path, required=True)
    args = parser.parse_args()
    if not args.model.is_absolute() or args.model.name != 'Qwen3.5-4B-Q4_K_M.gguf' or not args.model.is_file():
        raise ValueError('Explicit existing pinned model filename required')
    api = Win32(args.pid)
    try:
        print(json.dumps(drive(api, args.pid, str(args.model))))
        return 0
    except Exception as error:
        report = {'state': 'failed', 'pid': args.pid, 'error': str(error), 'error_type': type(error).__name__}
        try:
            report['owned_windows'] = owned_snapshot(api, args.pid)
        except Exception as diagnostic_error:
            report['diagnostic_error'] = str(diagnostic_error)[:256]
        print(json.dumps(report))
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
