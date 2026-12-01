"""Run the Notes validation only after the exact Macro recovery fully exits.

No model execution, training changes, package replacement, download, or retry.
The children retain their bounded Windows Job ownership and RAM stop floors.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from pinned_rust import configure as pinned_rust

ROOT = Path(__file__).resolve().parents[2]
MACRO = Path('E:/Projects/second-brain/.runtime/lora/macro-v3/experiments/macro-v3-4b-20261130-deltanet1276-recovery1')
sys.path.insert(0, str(ROOT / 'docs/migration/evidence/gpu-document-integration-20261125/supervisor-helpers'))
from job_api import memory


def training_done(folder):
    try:
        state = json.loads((folder / 'supervisor.json').read_text())
    except (OSError, ValueError):
        return False
    if state.get('status') == 'failed':
        raise RuntimeError('Macro recovery failed; hold compiler for diagnosis')
    if state.get('status') != 'complete':
        return False
    for phase in ('training', 'eval-prepare', 'eval-admit', 'eval-baseline', 'eval-adapter', 'eval-compare', 'workflow-report'):
        try:
            if json.loads((folder / (phase + '-exit.json')).read_text())['exit_code'] != 0:
                raise RuntimeError('Macro child failed: ' + phase)
        except (OSError, KeyError, ValueError):
            return False
    return True


def source_identity():
    def git(*args):
        return subprocess.check_output(['git', '--no-optional-locks', *args], cwd=ROOT,
                                       text=True, timeout=20, creationflags=subprocess.CREATE_NO_WINDOW).strip()
    return dict(head=git('rev-parse', 'HEAD'), changes=git('status', '--porcelain', '--untracked-files=all'))


def busy():
    command = '@(Get-Process cargo,rustc,nvcc,cicc,cl,cmake,MSBuild,loklm-native -ErrorAction SilentlyContinue).Count'
    result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', command],
                            capture_output=True, text=True, check=True, timeout=15,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    return int(result.stdout.strip()) != 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    output = args.output.absolute()
    output.mkdir(parents=True)  # exclusive; never overwrite earlier evidence
    identity = source_identity()
    plan_hash = hashlib.sha256((MACRO / 'plan.json').read_bytes()).hexdigest()
    state = dict(state='waiting_for_training_and_evaluation', pid=os.getpid(), child_pid=None, source=identity, macro_plan_sha256=plan_hash,
                 model_execution=False, queue_limit_seconds=64800, admission_free_gib=12)
    def save():
        state['updated_utc'] = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
        temporary = output / 'status.tmp'
        temporary.write_text(json.dumps(state, indent=2))
        temporary.replace(output / 'status.json')
    started = time.monotonic()
    stable = None
    try:
        save()
        while True:
            if (output / 'cancel').exists():
                raise RuntimeError('Queue cancelled; no new build launched')
            if time.monotonic() - started > 64800:
                raise TimeoutError('18-hour queue admission expired')
            done = training_done(MACRO)
            free = memory()
            ready = done and free >= 12 * 1024**3 and not busy()
            state.update(macro_complete=done, free_bytes=free)
            if ready:
                stable = stable or time.monotonic()
                if time.monotonic() - stable >= 30:
                    break
            else:
                stable = None
            save()
            time.sleep(10)
        if source_identity() != identity or hashlib.sha256((MACRO / 'plan.json').read_bytes()).hexdigest() != plan_hash:
            raise RuntimeError('Source or experiment identity changed while queued')
        # Complete status is written only after the supervised children exited.
        # Also verify no training/evaluator process still exists in WSL.
        query = subprocess.run(['wsl.exe', '-e', 'pgrep', '-af',
            'training[.]train_lora|training[.]macro_v3[.]recover_deltanet|training[.]eval[.]hf_runner'],
            capture_output=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW)
        if query.returncode != 1:
            raise RuntimeError('WSL training/evaluation process remains or process check failed')
        env = dict(os.environ, PYTHONDONTWRITEBYTECODE='1')
        state['toolchain'] = pinned_rust(env)
        commands = [
            ('build', [sys.executable, '-B', 'native/scripts/build-notes-preview.py', '--output', str(output / 'build')], 2500),
            ('notes-ui', [sys.executable, '-B', 'native/scripts/supervise-notes.py', '--build', str(output / 'build'), '--output', str(output / 'notes-ui')], 220),
            ('markdown-regression', [sys.executable, '-B', 'native/scripts/supervise-markdown.py', '--build', str(output / 'build'), '--output', str(output / 'markdown-ui')], 220),
        ]
        for phase, command, timeout in commands:
            if (output / 'cancel').exists():
                raise RuntimeError('Queue cancelled between phases')
            state.update(state='running', phase=phase)
            save()
            with (output / (phase + '.log')).open('xb') as log:
                child = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                         creationflags=subprocess.CREATE_NO_WINDOW)
                state['child_pid']=child.pid
                save()
                try:
                    code = child.wait(timeout=timeout)
                except BaseException:
                    # Closing its owner process closes the kill-on-close Job;
                    # never enumerate or terminate unrelated processes.
                    child.kill()
                    child.wait(timeout=20)
                    raise
            state[phase + '_exit_code'] = code
            state['child_pid']=None
            save()
            if code:
                raise RuntimeError('Validation failed: ' + phase + '; inspect preserved log')
        state.update(state='mistral_compiler_queued', notes_checks_passed=True,
                     screenshots_inspected=False, packaged=False, full_parity=False)
        save()
        mistral=Path('C:/Users/denys/orca/workspaces/LokLM/loklm-mistral-engine/native/engines/mistral-adapter')
        continuation=Path('C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm120a/resume-after-notes-20261130')
        if (output / 'cancel').exists():
            raise RuntimeError('Queue cancelled before Mistral compiler')
        command=[sys.executable,'-B',str(mistral/'scripts/continue_sdk.py'),
                 '--output',str(continuation),'--release-file',str(output/'notes-ui/supervisor.json')]
        state['mistral_output']=str(continuation)
        save()
        with (output/'mistral.log').open('xb') as log:
            child=subprocess.Popen(command,cwd=mistral,env=env,stdout=log,stderr=subprocess.STDOUT,
                                   creationflags=subprocess.CREATE_NO_WINDOW)
            state['child_pid']=child.pid
            save()
            try:
                code=child.wait(timeout=49000)  # retained queue 12 h + compiler 90 min
            except BaseException:
                child.kill();child.wait(timeout=20);raise
        state['mistral_exit_code']=code
        state['child_pid']=None
        if code:
            raise RuntimeError('Mistral compiler stopped; Notes results retained, no automatic retry')
        state.update(state='checks_passed_screenshot_review_pending', screenshots_inspected=False,
                     packaged=False, full_parity=False)
        save()
        return 0
    except BaseException as exc:
        state.update(state='stopped', error=str(exc))
        save()
        raise


if __name__ == '__main__':
    raise SystemExit(main())
