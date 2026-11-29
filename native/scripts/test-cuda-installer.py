"""Install/reinstall/uninstall one local preview in an isolated test directory.

Refuses an existing Preview registration or a running native app. Uses no model,
no personal vault and no application-data deletion checkbox. Only this test's
fresh registry entries/sentinels are removed after successful uninstallation.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import winreg

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'))
from job_api import C, EXTENDED, active, checked, k, memory, n

KEYS = [r'Software\Microsoft\Windows\CurrentVersion\Uninstall\LokLM Native Preview',
        r'Software\loklm\LokLM Native Preview']
VIEWS = (winreg.KEY_WOW64_64KEY, winreg.KEY_WOW64_32KEY)


def exists(key, view):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_READ | view):
            return True
    except FileNotFoundError:
        return False


def sha(path):
    with path.open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def snapshot(folder):
    return {p.relative_to(folder).as_posix(): sha(p) for p in folder.rglob('*') if p.is_file()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bundle-report', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--install-dir', required=True, type=Path)
    args = parser.parse_args()
    bundle = json.loads(args.bundle_report.read_text(encoding='utf-8-sig'))
    if not bundle['bundled'] or not bundle['sourceAndPackageUnchanged']:
        raise RuntimeError('Require an admitted completed installer')
    installer = Path(bundle['installer']['path'])
    if sha(installer) != bundle['installer']['sha256']:
        raise RuntimeError('Installer bytes changed')
    target = args.install_dir.absolute()
    if target.parent != Path('E:/LokLM-Releases') or not target.name.startswith('acceptance-install-') or target.exists():
        raise RuntimeError('Require a fresh direct acceptance-install child of E:/LokLM-Releases')
    if any(exists(key, view) for key in KEYS for view in VIEWS):
        raise RuntimeError('An existing native Preview registration must be preserved')
    ps = Path(os.environ['SystemRoot']) / 'System32/WindowsPowerShell/v1.0/powershell.exe'
    count = subprocess.check_output([str(ps), '-NoProfile', '-NonInteractive', '-Command',
                                   '@(Get-Process -Name loklm-native,loklm-native-ui -ErrorAction SilentlyContinue).Count'],
                                  text=True, timeout=15).strip()
    if count != '0':
        raise RuntimeError('A native app is running; do not let NSIS close another session')
    out = args.output.absolute()
    out.mkdir()
    expected_report = args.bundle_report.parent / 'installed-package-report.json'
    expected = json.loads(expected_report.read_text())
    job = k.CreateJobObjectW(None, None)
    checked(job)
    limits = EXTENDED()
    limits.basic.flags = 0x2000
    checked(k.SetInformationJobObject(job, 9, C.byref(limits), C.sizeof(limits)))
    started = time.monotonic()
    result = {'state': 'running', 'phases': [], 'installer_sha256': sha(installer),
              'install_dir': str(target), 'model_execution': False, 'clean_host': False}
    sentinels = []

    def run(name, command, env=None):
        if memory() < 5 * 1024**3:
            raise RuntimeError('RAM floor reached')
        with (out / (name + '.log')).open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                     creationflags=0x4 | 0x08000000)
            try:
                checked(k.AssignProcessToJobObject(job, int(child._handle)))
                if n.NtResumeProcess(int(child._handle)) != 0:
                    raise RuntimeError('Resume failed')
            except BaseException:
                child.kill()
                child.wait(timeout=10)
                raise
            deadline = min(started + 900, time.monotonic() + 240)
            while child.poll() is None or active(job):
                if time.monotonic() >= deadline or memory() < 5 * 1024**3:
                    raise TimeoutError('Bounded installer check stopped')
                time.sleep(.25)
            if child.returncode != 0:
                raise RuntimeError(f'{name} exited {child.returncode}')
        result['phases'].append(name)
        (out / 'status.json').write_text(json.dumps(result, indent=2))

    def verify_installed():
        if (target / 'package-report.json').read_bytes() != expected_report.read_bytes():
            raise RuntimeError('Installed report differs from exact bundle input')
        for row in expected['files']:
            p = target / row['path']
            if p.stat().st_size != row['bytes'] or sha(p) != row['sha256']:
                raise RuntimeError('Installed file differs: ' + row['path'])

    try:
        # Only create data-preservation sentinels where no real Preview data exists.
        for variable in ('LOCALAPPDATA', 'APPDATA'):
            folder = Path(os.environ[variable]) / 'com.loklm.native.preview'
            if not folder.exists():
                folder.mkdir()
                sentinel = folder / 'installer-acceptance-owned.txt'
                sentinel.write_text('Synthetic preservation sentinel, 2026-11-29\n')
                sentinels.append((sentinel, sha(sentinel)))
        result['fresh_default_data_sentinels'] = len(sentinels)
        run('install', [str(installer), '/S', '/NS', '/D=' + str(target)])
        verify_installed()
        if not any(exists(KEYS[0], view) for view in VIEWS):
            raise RuntimeError('Expected per-user uninstall registration')
        run('installed-ui', [shutil.which('node'), str(ROOT / 'native/scripts/cuda-preview-smoke.mjs'),
                             str(target), str(out / 'ui')],
            dict(os.environ, LOKLM_PREVIEW_SMOKE_SUPERVISED='1'))
        data_before = snapshot(out / 'ui/vault')
        run('same-version-reinstall', [str(installer), '/S', '/NS', '/UPDATE', '/D=' + str(target)])
        verify_installed()
        if snapshot(out / 'ui/vault') != data_before:
            raise RuntimeError('Reinstall changed the copied external vault')
        uninstaller = target / 'uninstall.exe'
        # Update-mode cleanup preserves any existing preview jump-list/autostart
        # state even if a portable preview was used without an installation key.
        run('uninstall-update-mode-preserving-data', [str(uninstaller), '/S', '/UPDATE'])
        if (target / 'loklm-native.exe').exists() or any(exists(KEYS[0], view) for view in VIEWS):
            raise RuntimeError('Uninstall left the app or registration')
        if snapshot(out / 'ui/vault') != data_before or any(sha(p) != digest for p, digest in sentinels):
            raise RuntimeError('Uninstall changed preserved synthetic data')
        result['external_vault_unchanged'] = True
        result['default_data_sentinels_preserved'] = True
        # NSIS intentionally retains the install preference. These keys were all
        # absent at preflight and belong only to this completed isolated test.
        for view in VIEWS:
            if exists(KEYS[1], view):
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEYS[1], 0, winreg.KEY_READ | view) as key:
                    if winreg.QueryInfoKey(key)[0]:
                        raise RuntimeError('Unexpected subkeys; preserve registry for review')
                winreg.DeleteKeyEx(winreg.HKEY_CURRENT_USER, KEYS[1], view, 0)
        for path, digest in sentinels:
            if sha(path) != digest:
                raise RuntimeError('Sentinel changed; do not clean it up')
            path.unlink()
            if not list(path.parent.iterdir()):
                path.parent.rmdir()
        result['state'] = 'passed'
    except BaseException as error:
        result.update(state='failed', error=str(error))
    finally:
        checked(k.TerminateJobObject(job, 126))
        deadline = time.monotonic() + 10
        while active(job) and time.monotonic() < deadline:
            time.sleep(.1)
        result['owned_processes_after_cleanup'] = active(job)
        if active(job):
            result['state'] = 'failed'
        checked(k.CloseHandle(job))
        result['elapsed_seconds'] = round(time.monotonic() - started, 3)
        result['limits'] = ['Same-version reinstall, not a future-version upgrade',
                           'Uninstall uses /UPDATE to preserve shell history/autostart; interactive data-deletion checkbox untested',
                           'Existing Windows/WebView2/driver host, not a clean VM',
                           'No model or GPU execution from installed package']
        (out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print(json.dumps(result, indent=2))
    return 0 if result['state'] == 'passed' else 1


if __name__ == '__main__':
    raise SystemExit(main())
