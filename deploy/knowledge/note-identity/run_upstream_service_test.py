"""Bounded, offline service-contract test in an already-cached LiveSync image.

Run on the Linux Docker host. Does not build/pull an image, open a vault, start
CouchDB, or exercise encryption. The actual service has injected DB dependencies.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time
import uuid

IMAGE = 'sha256:d1f30b731e0c11872da330ff29941ef92ca9ee6572c2201f7b44e1fa6a785394'
LABEL = 'loklm.fixture'
FILES = (
    'note-identity/upstream-service.test.mjs',
    'note-identity/identity.mjs',
    'note-identity/upstream-contract.json',
    'note-owner/mapper.mjs',
)


def source_hashes(root):
    return {name: hashlib.sha256((root / name).read_bytes()).hexdigest() for name in FILES}


def docker(*args, timeout=15):
    return subprocess.run(['docker', *args], capture_output=True, text=True, timeout=timeout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    if args.report.exists():
        parser.error('report already exists; preserve it and choose a new path')
    root = Path(__file__).resolve().parent.parent
    name = 'loklm-service-contract-' + uuid.uuid4().hex
    before = source_hashes(root)
    image = docker('image', 'inspect', '--format', '{{.Id}}', IMAGE)
    if image.returncode or image.stdout.strip() != IMAGE:
        raise RuntimeError('exact cached image is unavailable; no pull attempted')
    command = [
        'run', '--rm', '--name', name, '--label', f'{LABEL}={name}',
        '--network', 'none', '--read-only', '--cpus', '0.5', '--memory', '256m',
        '--pids-limit', '64', '--cap-drop', 'ALL', '--security-opt', 'no-new-privileges',
        '--env', 'LOKLM_NOTE_IDENTITY_COMMONLIB_ROOT=/app/node_modules/@vrtmrz/livesync-commonlib',
        '--env', 'LOKLM_NOTE_IDENTITY_INSTALLED_LOCK=/app/node_modules/.package-lock.json',
        '--mount', f'type=bind,src={root},dst=/test,readonly',
        '--entrypoint', 'node', IMAGE, '--test', '--test-concurrency=1',
        '/test/note-identity/upstream-service.test.mjs',
    ]
    started = time.monotonic()
    outcome = {'version': 1, 'image': IMAGE, 'source_before': before,
               'scope': 'Actual pinned service implementation with injected database dependencies',
               'real_database_tested': False, 'encryption_tested': False,
               'filesystem_reflection_tested': False, 'argv': command}
    try:
        result = docker(*command, timeout=60)
        outcome.update(exit_code=result.returncode, stdout=result.stdout, stderr=result.stderr)
    except subprocess.TimeoutExpired:
        outcome.update(exit_code=None, timeout_seconds=60)
    finally:
        outcome['elapsed_seconds'] = round(time.monotonic() - started, 3)
        # Remove only this UUID container after confirming our exact ownership label.
        inspect = docker('container', 'inspect', name)
        if inspect.returncode == 0:
            metadata = json.loads(inspect.stdout)
            if len(metadata) != 1 or metadata[0]['Config']['Labels'].get(LABEL) != name:
                raise RuntimeError('container ownership mismatch; no removal attempted')
            removed = docker('rm', '-f', name)
            if removed.returncode:
                raise RuntimeError('owned container cleanup failed')
        remaining = docker('ps', '-aq', '--filter', f'label={LABEL}={name}')
        if remaining.returncode or remaining.stdout.strip():
            raise RuntimeError('could not confirm owned container closure')
        outcome['owned_containers_remaining'] = 0
        outcome['source_after'] = source_hashes(root)
        outcome['source_stable'] = outcome['source_after'] == before
        outcome['runner_sha256'] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        outcome['passed'] = outcome.get('exit_code') == 0 and outcome['source_stable']
        args.report.parent.mkdir(parents=True, exist_ok=True)
        # Exclusive creation avoids replacing a concurrently produced report.
        with args.report.open('x', encoding='utf-8') as stream:
            json.dump(outcome, stream, indent=2)
            stream.write('\n')
    print(json.dumps({key: outcome[key] for key in ('passed', 'exit_code', 'elapsed_seconds',
                                                  'source_stable', 'owned_containers_remaining')}))
    return 0 if outcome['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
