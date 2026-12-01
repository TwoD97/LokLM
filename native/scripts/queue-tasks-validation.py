"""Validate Todos and Calendar after the owned Mistral compiler exits; never overlap jobs.

No models, downloads, training, installer replacement, or automatic retries.
Each build/native child owns its bounded kill-on-close Windows Job.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]


def identity():
    def git(*args):
        return subprocess.check_output(['git', '--no-optional-locks', *args], cwd=ROOT,
                                       text=True, timeout=15).strip()
    return {'head': git('rev-parse', 'HEAD'), 'worktree': git('status', '--porcelain')}


def compiler_released(directory):
    try:
        queue = json.loads((directory / 'queue.json').read_text())
    except (OSError, ValueError):
        return False
    if queue.get('state') not in ('compiler_passed', 'compiler_failed', 'failed'):
        return False
    status_path = directory / 'status.json'
    if status_path.exists():
        status = json.loads(status_path.read_text())
        if status.get('state') not in ('finished', 'failed') or status.get('owned_active_processes') != 0:
            return False
    command = "@(Get-Process cargo,rustc,nvcc,cicc,cl,cmake,MSBuild,loklm-native -ErrorAction SilentlyContinue).Count"
    result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', command],
                            capture_output=True, text=True, timeout=15, check=True,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    return int(result.stdout.strip()) == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--compiler', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir()
    original = identity()
    state = {'state': 'waiting_for_mistral', 'source': original, 'compiler': str(args.compiler),
             'model_execution': False, 'packaged': False, 'screenshots_inspected': False}
    child = None
    def save():
        state['updated_utc'] = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        temporary = output / 'queue.tmp'
        temporary.write_text(json.dumps(state, indent=2) + '\n')
        temporary.replace(output / 'queue.json')
    try:
        started = time.monotonic()
        stable_since = None
        while True:
            if (output / 'cancel').exists():
                raise RuntimeError('Cancelled before validation launch')
            if time.monotonic() - started > 43200:
                raise TimeoutError('12-hour queue expired without compiler release')
            released = compiler_released(args.compiler)
            state['compiler_released'] = released
            if released:
                stable_since = stable_since or time.monotonic()
                if time.monotonic() - stable_since >= 10:
                    break
            else:
                stable_since = None
            save()
            time.sleep(5)
        if identity() != original:
            raise RuntimeError('Source changed while queued; no build launched')
        build = output / 'build'
        commands = [('build', ['native/scripts/build-notes-preview.py', '--output', str(build)], 2500)]
        for module in ('tasks', 'calendar', 'notes', 'markdown'):
            commands.append((module + '-ui', [f'native/scripts/supervise-{module}.py', '--build', str(build),
                                             '--output', str(output / (module + '-ui'))], 220))
        for phase, command, timeout in commands:
            if (output / 'cancel').exists():
                raise RuntimeError('Cancelled between validation phases')
            state.update(state='running', phase=phase)
            save()
            with (output / (phase + '.log')).open('xb') as log:
                child = subprocess.Popen([sys.executable, '-B', *command], cwd=ROOT,
                                         env=dict(os.environ, PYTHONDONTWRITEBYTECODE='1'),
                                         stdout=log, stderr=subprocess.STDOUT,
                                         creationflags=subprocess.CREATE_NO_WINDOW)
                state['child_pid'] = child.pid
                save()
                try:
                    code = child.wait(timeout=timeout)
                except BaseException:
                    child.kill()
                    child.wait(timeout=20)
                    raise
            state.update(child_pid=None)
            state[phase + '_exit_code'] = code
            save()
            if code:
                raise RuntimeError(phase + ' failed; inspect retained evidence, no automatic retry')
        if identity() != original:
            raise RuntimeError('Source changed during validation')
        state['state'] = 'checks_passed_screenshot_review_pending'
        save()
        return 0
    except BaseException as exc:
        state.update(state='failed', error=str(exc))
        save()
        raise


if __name__ == '__main__':
    raise SystemExit(main())
