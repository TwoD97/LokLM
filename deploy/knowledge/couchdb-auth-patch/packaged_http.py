"""Explicitly opt-in, disposable CouchDB authorization probe; no production access.

--self-test runs pure helper tests only. --run requires an admitted Docker slot.
The existing exact image must already be available; never builds or pulls.
"""
import argparse
import base64
import io
import tarfile
from datetime import datetime, timezone
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time
import unittest
import uuid


IMAGE = 'sha256:693fff8dde592d14714b4849b66947b78249f6cb55d55c7edd1c5f0d49b2a05b'
DOCKER_HOST = 'unix:///var/run/docker.sock'
LABEL = 'org.loklm.authorization-fixture'
MAX_RESPONSE = 65536
ADMIN = 'fixture-admin'
MEMBER = 'loklm-sync'
DATABASE = 'loklm-knowledge'
POLICY = {'admins': {'names': [ADMIN], 'roles': []},
          'members': {'names': [MEMBER], 'roles': []}}
EMPTY_POLICY = {'admins': {'names': [], 'roles': []},
                'members': {'names': [], 'roles': []}}


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def clean_environment(environment):
    return {key: value for key, value in environment.items()
            if not key.startswith(('DOCKER_', 'COMPOSE_', 'COUCHDB_', 'LOKLM_'))}


def redact(value, sensitive, limit=2048):
    text = str(value)
    # Include raw generated passwords, credentials and their Basic encodings.
    # Redact before truncation, including common JSON escape representations.
    for secret in sorted(set(sensitive), key=len, reverse=True):
        if secret:
            text = text.replace(secret, '[redacted]')
            text = text.replace(json.dumps(secret)[1:-1], '[redacted]')
    text = re.sub(r'(?i)(authorization\s*[:=]\s*)([^\r\n]+)', r'\1[redacted]', text)
    text = ''.join(char for char in text if char in '\n\t' or ord(char) >= 32)
    return text[:limit]


def error_summary(payload, sensitive):
    if not isinstance(payload, dict):
        return {}
    return {key: redact(payload[key], sensitive) for key in ('error', 'reason')
            if isinstance(payload.get(key), str)}


def denied_policy_check(status, before, after):
    return status in (401, 403) and before == POLICY and after == before


def inspect_port(info, fixture):
    if info.get('Image') != IMAGE or info.get('Config', {}).get('Labels', {}).get(LABEL) != fixture:
        raise ValueError('Unexpected fixture identity')
    ports = info.get('NetworkSettings', {}).get('Ports', {})
    bindings = ports.get('5984/tcp')
    published = {key for key, value in ports.items() if value}
    if published != {'5984/tcp'} or not isinstance(bindings, list) or len(bindings) != 1:
        raise ValueError('Unexpected published ports')
    binding = bindings[0]
    if binding.get('HostIp') != '127.0.0.1' or not str(binding.get('HostPort', '')).isdigit():
        raise ValueError('Non-loopback fixture binding')
    port = int(binding['HostPort'])
    if not 1 <= port <= 65535:
        raise ValueError('Invalid fixture port')
    return port


def owned_identity(info, fixture, name, kind):
    if kind == 'container':
        return (info.get('Name') == '/' + name
                and info.get('Config', {}).get('Labels', {}).get(LABEL) == fixture)
    return info.get('Name') == name and info.get('Labels', {}).get(LABEL) == fixture


def run_probe(output, compilation):
    if os.name != 'posix':
        raise ValueError('Run the Docker probe in Linux/WSL using the local Unix socket')
    compiled = json.loads(compilation.read_text())
    if not compiled.get('accepted') or compiled.get('image') != 'sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9':
        raise ValueError('Production compiler/helper gate has not passed')
    expected_source = next(row['patched_sha256'] for row in json.loads(
        (Path(__file__).parent / 'patch-manifest.json').read_text())['files']
        if row['path'].endswith('fabric_db_meta.erl'))
    if compiled.get('source_sha256') != expected_source:
        raise ValueError('Compiled source does not match reviewed patch')
    beam = (Path(__file__).parent / 'evidence/production/fabric_db_meta.beam').resolve(strict=True)
    expected_beam = compiled['beam_sha256']
    if hashlib.sha256(beam.read_bytes()).hexdigest() != expected_beam:
        raise ValueError('Production BEAM hash changed')
    # Reserve a fresh report before starting anything; never overwrite evidence.
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open('x', encoding='utf8') as stream:
        stream.write('{"state":"started","runtime_accepted":false}\n')
    output.chmod(0o600)
    fixture = 'loklm-auth-' + uuid.uuid4().hex
    names = {kind: fixture + '-' + kind for kind in ('container', 'network', 'volume')}
    environment = clean_environment(os.environ)
    report = {'fixture': fixture, 'image_id': IMAGE, 'started_utc': datetime.now(timezone.utc).isoformat(),
              'runtime_accepted': False, 'checks': [], 'requests': [], 'cleanup': {},
              'models_loaded': False, 'production_accessed': False,
              'script_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'candidate_beam_sha256': expected_beam, 'candidate_source_sha256': expected_source,
              'compiler_report_sha256': hashlib.sha256(compilation.read_bytes()).hexdigest(),
              'original_image_unchanged': True, 'upstream_http_eunit_run': False}
    passwords = {user: secrets.token_urlsafe(40) for user in
                 (ADMIN, MEMBER, 'fixture-named-admin', 'fixture-role-admin')}
    wrong_password = secrets.token_urlsafe(40)
    sensitive = [*passwords.values(), wrong_password]
    for user, password in [*passwords.items(), (MEMBER, wrong_password)]:
        credentials = user + ':' + password
        sensitive.extend([credentials, base64.b64encode(credentials.encode()).decode()])
    stage = 'image verification'
    container_id = None
    logs_since = None
    attempted = set()
    deadline = time.monotonic() + 240
    cleaning = False

    def remaining(maximum):
        if cleaning:
            return min(maximum, 20)
        value = min(maximum, deadline - time.monotonic())
        if value <= 0:
            raise TimeoutError('Fixture execution deadline reached')
        return value

    def docker(*args, timeout=30, check=True):
        result = subprocess.run(['docker', '--host', DOCKER_HOST, *args], capture_output=True,
                                env=environment, timeout=remaining(timeout))
        if check and result.returncode:
            raise RuntimeError('Disposable Docker command failed; raw output withheld')
        return result

    def check(label, passed):
        report['checks'].append({'case': label, 'passed': bool(passed)})
        if not passed:
            raise RuntimeError('Candidate behavior assertion failed: ' + label)

    def request(label, method, path, user=None, password=None, data=None, record=True):
        headers = {'Content-Type': 'application/json', 'Accept': 'application/json'}
        if user:
            credentials = user + ':' + (password if password is not None else passwords[user])
            headers['Authorization'] = 'Basic ' + base64.b64encode(credentials.encode()).decode()
        connection = http.client.HTTPConnection('127.0.0.1', port, timeout=remaining(5))
        try:
            connection.request(method, path, json.dumps(data) if data is not None else None, headers)
            response = connection.getresponse()
            raw = response.read(MAX_RESPONSE + 1)
            if len(raw) > MAX_RESPONSE:
                raise ValueError('Fixture response exceeded bound')
            try:
                payload = json.loads(raw)
            except (ValueError, UnicodeError):
                payload = None
            if record:
                report['requests'].append({'case': label, 'method': method, 'path': path,
                    'status': response.status,
                    'request_id': redact(response.getheader('X-Couch-Request-ID', ''), sensitive, 128),
                    **error_summary(payload, sensitive)})
            return response.status, payload
        finally:
            connection.close()

    try:
        inspected = json.loads(docker('image', 'inspect', IMAGE).stdout)
        if len(inspected) != 1 or inspected[0].get('Id') != IMAGE:
            raise ValueError('Exact local image is unavailable')
        with tempfile.TemporaryDirectory(prefix=fixture + '-') as private:
            envfile = Path(private) / 'synthetic.env'
            envfile.write_text('COUCHDB_USER=' + ADMIN + '\nCOUCHDB_PASSWORD=' + passwords[ADMIN] + '\n', encoding='utf8')
            envfile.chmod(0o600)
            stage = 'resource creation'
            attempted.add('network')
            # A dedicated bridge permits an ephemeral loopback publication;
            # Docker suppresses published ports on internal-only networks.
            # This fixture performs no requests outside its own loopback endpoint.
            docker('network', 'create', '--label', LABEL + '=' + fixture, names['network'])
            attempted.add('volume')
            docker('volume', 'create', '--label', LABEL + '=' + fixture, names['volume'])
            attempted.add('container')
            result = docker('create', '--pull', 'never', '--name', names['container'],
                            '--label', LABEL + '=' + fixture, '--network', names['network'],
                            '--publish', '127.0.0.1::5984', '--cpus', '1', '--memory', '1g',
                            '--pids-limit', '256', '--env-file', str(envfile),
                            '--mount', 'type=volume,source=' + names['volume'] + ',target=/opt/couchdb/data', IMAGE)
            container_id = result.stdout.decode().strip()
            # Verify packaged bytes/ownership BEFORE startup; no BEAM mount exists.
            stopped = json.loads(docker('container', 'inspect', container_id).stdout)[0]
            target = '/opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam'
            if (stopped['Image'] != IMAGE or stopped['State']['Status'] != 'created'
                    or stopped['Config']['Labels'].get(LABEL) != fixture
                    or any(m['Destination'] == target for m in stopped['Mounts'])):
                raise ValueError('Packaged candidate identity or unexpected overlay')
            verified = []
            for path, file_digest in [(target, expected_beam),
                ('/opt/couchdb/etc/local.d/loklm.ini', '9e48b0ef51abde3797976951b45e295528b25ecea752283ebd6f55232f74da50')]:
                archive = docker('cp', container_id + ':' + path, '-').stdout
                with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
                    members = [m for m in tar if m.isfile()]
                    if len(members) != 1 or members[0].size > 1024 * 1024:
                        raise ValueError('Unexpected packaged file archive')
                    member = members[0]
                    if (hashlib.sha256(tar.extractfile(member).read()).hexdigest() != file_digest
                            or member.uid != 5984 or member.gid != 5984 or member.mode != 0o644):
                        raise ValueError('Packaged file hash/ownership/mode mismatch')
                    verified.append({'path': path, 'sha256': file_digest, 'uid': member.uid,
                                     'gid': member.gid, 'mode': oct(member.mode)})
            report['verified_packaged_files'] = verified
            report['beam_overlay_used'] = False
            check('packaged production BEAM and config verified before startup', True)
            docker('start', container_id)
            logs_since = report['started_utc']
            info = json.loads(docker('container', 'inspect', container_id).stdout)[0]
            report['startup'] = {
                'status': info.get('State', {}).get('Status'),
                'exit_code': info.get('State', {}).get('ExitCode'),
                'ports': info.get('NetworkSettings', {}).get('Ports'),
                'requested_ports': info.get('HostConfig', {}).get('PortBindings'),
            }
            port = inspect_port(info, fixture)
            check('exact pinned image and only ephemeral loopback port', True)
            stage = 'readiness'
            ready_deadline = min(deadline, time.monotonic() + 60)
            while True:
                try:
                    if request('readiness', 'GET', '/_up', record=False)[0] == 200:
                        break
                except (OSError, http.client.HTTPException):
                    pass
                if time.monotonic() >= ready_deadline:
                    raise TimeoutError('Disposable CouchDB did not become ready')
                time.sleep(.5)
            # /_up can become healthy just before asynchronous admin hashing.
            # Wait for authenticated session identity; never accept failed writes.
            stage = 'administrator authentication readiness'
            while True:
                status, session = request('authenticated readiness', 'GET', '/_session', ADMIN, record=False)
                if status == 200 and isinstance(session, dict) and session.get('userCtx', {}).get('name') == ADMIN:
                    break
                if time.monotonic() >= ready_deadline:
                    raise TimeoutError('Synthetic administrator did not become ready')
                time.sleep(.1)
            stage = 'fresh database setup'
            if request('users database', 'PUT', '/_users', ADMIN)[0] not in (201, 202, 412):
                raise RuntimeError('User database initialization failed')
            if request('synthetic member', 'PUT', '/_users/org.couchdb.user:' + MEMBER, ADMIN,
                       data={'name': MEMBER, 'password': passwords[MEMBER], 'roles': [], 'type': 'user'})[0] not in (201, 202):
                raise RuntimeError('Synthetic member initialization failed')
            if request('fresh database', 'PUT', '/' + DATABASE, ADMIN)[0] not in (201, 202):
                raise RuntimeError('Fresh database initialization failed')
            policy_path = '/' + DATABASE + '/_security'
            if request('initial exact policy', 'PUT', policy_path, ADMIN, data=POLICY)[0] != 200:
                raise RuntimeError('Initial policy failed')
            status, before = request('baseline policy', 'GET', policy_path, ADMIN)
            if status != 200 or before != POLICY:
                raise RuntimeError('Baseline policy mismatch')
            report['baseline_policy_sha256'] = digest(before)
            check('member can read database', request('member positive read', 'GET', '/' + DATABASE, MEMBER)[0] == 200)
            stage = 'authorization matrix'
            for label, user, password in [('anonymous', None, None), ('wrong credentials', MEMBER, wrong_password),
                                          ('authenticated non-admin', MEMBER, None)]:
                status, _ = request(label + ' policy write', 'PUT', policy_path, user, password, EMPTY_POLICY)
                after_status, after = request(label + ' policy after', 'GET', policy_path, ADMIN)
                expected_status = 403 if user == MEMBER and password is None else 401
                check(label + ' exact HTTP ' + str(expected_status) + ' and exact policy preserved',
                      status == expected_status and after_status == 200 and denied_policy_check(status, before, after))
                report['requests'][-2]['policy_unchanged'] = after_status == 200 and after == before
                # Do not build subsequent controls on an unexpectedly changed boundary.
                if after_status != 200 or after != before:
                    raise RuntimeError('Denied-write policy invariant failed')
            admin_status, _ = request('administrator positive write', 'PUT', policy_path, ADMIN, data=before)
            final_status, final = request('administrator policy after', 'GET', policy_path, ADMIN)
            check('administrator can write original valid policy', admin_status == 200)
            check('administrator control preserves exact policy', final_status == 200 and final == before)
            # Actual separate database-admin accounts: names and roles each work.
            for user, roles in [('fixture-named-admin', []), ('fixture-role-admin', ['fixture-db-admin'])]:
                created, _ = request('create ' + user, 'PUT', '/_users/org.couchdb.user:' + user, ADMIN,
                                     data={'name': user, 'password': passwords[user], 'roles': roles, 'type': 'user'})
                check(user + ' created', created in (201, 202))
                policy = json.loads(json.dumps(POLICY))
                policy['admins'] = {'names': [user] if not roles else [], 'roles': roles}
                installed, _ = request(user + ' install role/name policy', 'PUT', policy_path, ADMIN, data=policy)
                check(user + ' policy installed', installed == 200)
                proposal = json.loads(json.dumps(policy))
                proposal['fixture_marker'] = user
                written, _ = request(user + ' positive policy write', 'PUT', policy_path, user, data=proposal)
                checked, actual = request(user + ' positive readback', 'GET', policy_path, ADMIN)
                check(user + ' actual policy update succeeds', written == 200 and checked == 200 and actual == proposal)
                denied, _ = request(user + ' member denied', 'PUT', policy_path, MEMBER, data=EMPTY_POLICY)
                checked, actual = request(user + ' unchanged after member denial', 'GET', policy_path, ADMIN)
                check(user + ' member HTTP403 leaves exact policy unchanged', denied == 403 and checked == 200 and actual == proposal)
            restored, _ = request('restore original policy', 'PUT', policy_path, ADMIN, data=POLICY)
            final_status, final = request('restored final policy', 'GET', policy_path, ADMIN)
            check('original policy restored', restored == 200 and final_status == 200 and final == POLICY)
            report['final_policy_sha256'] = digest(final)
            report['runtime_accepted'] = all(row['passed'] for row in report['checks'])
    except (OSError, ValueError, RuntimeError, TimeoutError, subprocess.SubprocessError, http.client.HTTPException) as error:
        report['failure'] = {'stage': stage, 'type': type(error).__name__,
                             'reason': redact(str(error), sensitive)}
        report['runtime_accepted'] = False
    finally:
        cleaning = True
        # Logs are restricted to this unique synthetic container and request window.
        # Never collect logs/inspect environment from unrelated services.
        if container_id and logs_since:
            try:
                logs = docker('logs', '--since', logs_since, '--tail', '120', container_id, check=False)
                report['scoped_logs'] = {'command_succeeded': logs.returncode == 0,
                    'since': logs_since, 'tail_limit': 120,
                    'text': redact((logs.stdout + logs.stderr).decode('utf8', errors='replace'), sensitive, 16000)}
            except (OSError, subprocess.SubprocessError):
                report['scoped_logs'] = {'available': False}
        for kind in ('container', 'volume', 'network'):
            if kind not in attempted:
                continue
            name = names[kind]
            try:
                inspection = docker(kind, 'inspect', name, check=False)
                if inspection.returncode:
                    # A daemon error is not proof of cleanup or absence.
                    report['cleanup'][kind] = 'absence_unverified'
                    continue
                info = json.loads(inspection.stdout)[0]
                if not owned_identity(info, fixture, name, kind):
                    report['cleanup'][kind] = 'identity_mismatch_not_removed'
                    continue
                args = ['container', 'rm', '--force', info['Id']] if kind == 'container' else [kind, 'rm', name]
                removed = docker(*args, check=False)
                report['cleanup'][kind] = 'removed' if removed.returncode == 0 else 'removal_failed'
            except (OSError, ValueError, KeyError, IndexError, subprocess.SubprocessError):
                report['cleanup'][kind] = 'cleanup_unverified'
        report['cleanup_complete'] = all(value == 'removed' for value in report['cleanup'].values())
        report['finished_utc'] = datetime.now(timezone.utc).isoformat()
        report['runtime_accepted'] = report['runtime_accepted'] and report['cleanup_complete']
        output.write_text(json.dumps(report, indent=2) + '\n', encoding='utf8')
    print(json.dumps({'report': str(output), 'runtime_accepted': report['runtime_accepted'],
                      'checks_passed': sum(row['passed'] for row in report['checks']),
                      'checks_total': len(report['checks']), 'cleanup_complete': report['cleanup_complete']}))
    return 0 if report['runtime_accepted'] else 1


class HelperTests(unittest.TestCase):
    def test_redaction_precedes_truncation_and_excludes_payload(self):
        secret = 'synthetic-long-password'
        value = error_summary({'error': 'forbidden', 'reason': secret + ' denied', 'password': secret}, [secret])
        self.assertEqual(value, {'error': 'forbidden', 'reason': '[redacted] denied'})
        self.assertNotIn(secret, redact('Authorization: Basic dangerous\n' + secret, [secret], 100))
        self.assertNotIn('dangerous', redact('Authorization: Basic dangerous', [], 100))

    def test_500_is_never_an_authorization_pass(self):
        for status in (200, 400, 404, 500, 503):
            self.assertFalse(denied_policy_check(status, POLICY, POLICY))
        for status in (401, 403):
            self.assertTrue(denied_policy_check(status, POLICY, POLICY))
            self.assertFalse(denied_policy_check(status, POLICY, EMPTY_POLICY))

    def test_exact_loopback_image_and_label(self):
        info = {'Image': IMAGE, 'Config': {'Labels': {LABEL: 'test'}},
                'NetworkSettings': {'Ports': {'5984/tcp': [{'HostIp': '127.0.0.1', 'HostPort': '31415'}]}}}
        self.assertEqual(inspect_port(info, 'test'), 31415)
        # CouchDB exposes cluster ports in image metadata without publishing them.
        info['NetworkSettings']['Ports']['4369/tcp'] = None
        info['NetworkSettings']['Ports']['9100/tcp'] = None
        self.assertEqual(inspect_port(info, 'test'), 31415)
        extra = json.loads(json.dumps(info))
        extra['NetworkSettings']['Ports']['4369/tcp'] = [{'HostIp': '127.0.0.1', 'HostPort': '31416'}]
        with self.assertRaises(ValueError):
            inspect_port(extra, 'test')
        for host in ('0.0.0.0', '::', '192.168.0.2'):
            changed = json.loads(json.dumps(info))
            changed['NetworkSettings']['Ports']['5984/tcp'][0]['HostIp'] = host
            with self.assertRaises(ValueError):
                inspect_port(changed, 'test')
        with self.assertRaises(ValueError):
            inspect_port(info, 'other')

    def test_cleanup_never_accepts_only_a_matching_name(self):
        self.assertFalse(owned_identity({'Name': '/test'}, 'fixture', 'test', 'container'))
        self.assertTrue(owned_identity({'Name': '/test', 'Config': {'Labels': {LABEL: 'fixture'}}}, 'fixture', 'test', 'container'))
        self.assertFalse(owned_identity({'Name': 'test', 'Labels': {LABEL: 'other'}}, 'fixture', 'test', 'volume'))
        self.assertTrue(owned_identity({'Name': 'test', 'Labels': {LABEL: 'fixture'}}, 'fixture', 'test', 'volume'))

    def test_deployment_environment_is_not_inherited(self):
        self.assertEqual(clean_environment({'PATH': '/bin', 'DOCKER_HOST': 'remote', 'DOCKER_CONTEXT': 'personal',
                                           'COMPOSE_FILE': 'production', 'COUCHDB_PASSWORD': 'private', 'LOKLM_X': 'value'}), {'PATH': '/bin'})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument('--self-test', action='store_true')
    action.add_argument('--run', action='store_true')
    parser.add_argument('--output', type=Path)
    parser.add_argument('--compile-report', type=Path)
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(HelperTests))
        return 0 if result.wasSuccessful() else 1
    if not args.output:
        parser.error('--run requires a fresh --output path')
    if not args.compile_report:
        parser.error('--run requires --compile-report from the accepted gate')
    return run_probe(args.output, args.compile_report)


if __name__ == '__main__':
    raise SystemExit(main())
