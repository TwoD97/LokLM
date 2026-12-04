"""Scheduled Linux-only transport fixture in an existing cached image. Never builds/pulls."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time
import uuid

IMAGE = 'sha256:d1f30b731e0c11872da330ff29941ef92ca9ee6572c2201f7b44e1fa6a785394'
LABEL = 'loklm.fixture'
FILES = ('note-owner/actual-socket.test.mjs', 'note-owner/socket-server.mjs',
         'note-owner/socket-protocol.mjs', 'note-owner/socket-policy.mjs',
         'note-owner/control-client.mjs', 'note-owner/mapper.mjs', 'note-identity/identity.mjs',
         'note-owner/run_actual_socket_test.py')


def hashes(root):
    return {name: hashlib.sha256((root / name).read_bytes()).hexdigest() for name in FILES}


def docker(*args, timeout=15):
    return subprocess.run(['docker', *args], capture_output=True, text=True, timeout=timeout)


def runtime_identity(stdout):
    records = []
    for line in stdout.splitlines():
        if '"fixture":"loklm_private_control_actual_socket"' not in line:
            continue
        try:
            records.append(json.loads(line[line.index('{'):]))
        except (ValueError, json.JSONDecodeError):
            return None
    if len(records) != 1:
        return None
    record = records[0]
    if (record.get('platform') != 'linux' or record.get('uid') != 1000 or record.get('gid') != 1000
            or not str(record.get('node', '')).startswith('v22.') or not isinstance(record.get('libuv'), str)):
        return None
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    if args.report.exists():
        parser.error('report exists; preserve evidence and select a new path')
    root = Path(__file__).resolve().parent.parent
    name = 'loklm-private-control-' + uuid.uuid4().hex
    before = hashes(root)
    image = docker('image', 'inspect', '--format', '{{.Id}}', IMAGE)
    if image.returncode or image.stdout.strip() != IMAGE:
        raise RuntimeError('exact cached image unavailable; no pull attempted')
    command = ['run', '--rm', '--name', name, '--label', f'{LABEL}={name}',
               '--user', '1000:1000', '--network', 'none', '--read-only', '--cpus', '0.5',
               '--memory', '256m', '--pids-limit', '64', '--cap-drop', 'ALL',
               '--security-opt', 'no-new-privileges',
               '--tmpfs', '/run/loklm-note-owner:rw,noexec,nosuid,nodev,size=1m,mode=0700,uid=1000,gid=1000',
               '--tmpfs', '/tmp:rw,noexec,nosuid,nodev,size=8m,mode=0700,uid=1000,gid=1000',
               '--mount', f'type=bind,src={root / "note-owner"},dst=/test/note-owner,readonly',
               '--mount', f'type=bind,src={root / "note-identity"},dst=/test/note-identity,readonly',
               '--entrypoint', 'node', IMAGE, '--test', '--test-concurrency=1', '--test-timeout=15000',
               '/test/note-owner/actual-socket.test.mjs']
    outcome = {'version': 1, 'image': IMAGE, 'source_before': before, 'argv': command,
               'scope': 'Actual rootless Linux Unix transport; synthetic dispatch only',
               'pouchdb_tested': False, 'daemon_tested': False, 'vault_tested': False,
               'encryption_tested': False, 'rust_index_tested': False}
    start = time.monotonic()
    try:
        # Reserve 15 seconds of the 60-second owned window for verified cleanup.
        result = docker(*command, timeout=45)
        outcome.update(exit_code=result.returncode, stdout=result.stdout, stderr=result.stderr,
                       runtime_identity=runtime_identity(result.stdout))
    except subprocess.TimeoutExpired:
        outcome.update(exit_code=None, timeout_seconds=45)
    finally:
        inspect = docker('container', 'inspect', name, timeout=5)
        if inspect.returncode == 0:
            metadata = json.loads(inspect.stdout)
            if len(metadata) != 1 or metadata[0]['Config']['Labels'].get(LABEL) != name:
                raise RuntimeError('ownership mismatch; no removal attempted')
            removal = docker('rm', '-f', name, timeout=5)
            if removal.returncode:
                raise RuntimeError('owned container cleanup failed')
        remaining = docker('ps', '-aq', '--filter', f'label={LABEL}={name}', timeout=5)
        if remaining.returncode or remaining.stdout.strip():
            raise RuntimeError('owned container closure unconfirmed')
        outcome['owned_containers_remaining'] = 0
        outcome['elapsed_seconds'] = round(time.monotonic() - start, 3)
        outcome['source_after'] = hashes(root)
        outcome['source_stable'] = before == outcome['source_after']
        outcome['runner_sha256'] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        outcome['passed'] = outcome.get('exit_code') == 0 and outcome['source_stable'] and outcome.get('runtime_identity') is not None
        args.report.parent.mkdir(parents=True, exist_ok=True)
        with args.report.open('x', encoding='utf-8') as output:
            json.dump(outcome, output, indent=2)
            output.write('\n')
    print(json.dumps({key: outcome[key] for key in ('passed', 'exit_code', 'elapsed_seconds', 'source_stable', 'owned_containers_remaining')}))
    return 0 if outcome['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
