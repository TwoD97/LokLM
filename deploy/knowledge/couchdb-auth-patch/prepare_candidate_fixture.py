"""Create isolated fixture variant without changing the strict original probe."""
from pathlib import Path
import hashlib
import json

ROOT = Path(__file__).resolve().parent
original = ROOT.parent / "test_couchdb_authorization.py"
source = original.read_text(encoding="utf-8")


def replace(before, after):
    global source
    if source.count(before) != 1:
        raise ValueError("Original fixture anchor changed: " + before[:80])
    source = source.replace(before, after, 1)


replace('import base64\n', 'import base64\nimport io\nimport tarfile\n')
replace('def run_probe(output):', 'def run_probe(output, compilation):')
replace("    # Reserve a fresh report before starting anything; never overwrite evidence.", """    compiled = json.loads(compilation.read_text())
    if not compiled.get('accepted') or compiled.get('image') != IMAGE:
        raise ValueError('Production compiler/helper gate has not passed')
    expected_source = next(row['patched_sha256'] for row in json.loads(
        (Path(__file__).parent / 'patch-manifest.json').read_text())['files']
        if row['path'].endswith('fabric_db_meta.erl'))
    if compiled.get('source_sha256') != expected_source:
        raise ValueError('Compiled source does not match reviewed patch')
    beam = (Path(compiled['output']) / 'fabric_db_meta.beam').resolve(strict=True)
    expected_beam = compiled['beam_sha256']
    if hashlib.sha256(beam.read_bytes()).hexdigest() != expected_beam:
        raise ValueError('Production BEAM hash changed')
    # Reserve a fresh report before starting anything; never overwrite evidence.""")
replace("              'script_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}", """              'script_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'candidate_beam_sha256': expected_beam, 'candidate_source_sha256': expected_source,
              'compiler_report_sha256': hashlib.sha256(compilation.read_bytes()).hexdigest(),
              'original_image_unchanged': True, 'upstream_http_eunit_run': False}""")
replace("    passwords = {ADMIN: secrets.token_urlsafe(40), MEMBER: secrets.token_urlsafe(40)}", """    passwords = {user: secrets.token_urlsafe(40) for user in
                 (ADMIN, MEMBER, 'fixture-named-admin', 'fixture-role-admin')}""")
replace("        report['checks'].append({'case': label, 'passed': bool(passed)})", """        report['checks'].append({'case': label, 'passed': bool(passed)})
        if not passed:
            raise RuntimeError('Candidate behavior assertion failed: ' + label)""")
replace("            result = docker('run', '--detach', '--pull', 'never', '--name', names['container'],", "            result = docker('create', '--pull', 'never', '--name', names['container'],")
replace("                            '--mount', 'type=volume,source=' + names['volume'] + ',target=/opt/couchdb/data', IMAGE)", """                            '--mount', 'type=volume,source=' + names['volume'] + ',target=/opt/couchdb/data',
                            '--mount', 'type=bind,source=' + str(beam) +
                            ',target=/opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam,readonly', IMAGE)""")
replace("            logs_since = report['started_utc']", """            # Prove the exact readonly overlay BEFORE any CouchDB process starts.
            stopped = json.loads(docker('container', 'inspect', container_id).stdout)[0]
            target = '/opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam'
            mounts = [m for m in stopped['Mounts'] if m['Destination'] == target]
            if (stopped['Image'] != IMAGE or stopped['State']['Status'] != 'created'
                    or stopped['Config']['Labels'].get(LABEL) != fixture or len(mounts) != 1
                    or mounts[0]['Source'] != str(beam) or mounts[0]['RW']):
                raise ValueError('Candidate readonly mount identity mismatch')
            archive = docker('cp', container_id + ':' + target, '-').stdout
            with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
                members = [m for m in tar if m.isfile()]
                if len(members) != 1 or members[0].size > 1024 * 1024:
                    raise ValueError('Unexpected candidate BEAM archive')
                if hashlib.sha256(tar.extractfile(members[0]).read()).hexdigest() != expected_beam:
                    raise ValueError('Container candidate BEAM mismatch')
            # The stock root entrypoint repairs files not owned by couchdb. Give
            # only this task-owned candidate the image's declared user ownership
            # before starting, so that readonly mount need not be chowned.
            passwd_archive = docker('cp', container_id + ':/etc/passwd', '-').stdout
            with tarfile.open(fileobj=io.BytesIO(passwd_archive)) as tar:
                members = [m for m in tar if m.isfile()]
                if len(members) != 1 or members[0].size > 65536:
                    raise ValueError('Unexpected image passwd metadata')
                entries = tar.extractfile(members[0]).read().decode().splitlines()
            account = [line.split(':') for line in entries if line.startswith('couchdb:')]
            if len(account) != 1 or not account[0][2].isdigit() or not account[0][3].isdigit():
                raise ValueError('Image couchdb uid/gid unavailable')
            uid, gid = int(account[0][2]), int(account[0][3])
            os.chown(beam, uid, gid)
            report['candidate_file_owner'] = {'uid': uid, 'gid': gid}
            check('exact production BEAM verified inside stopped readonly candidate', True)
            docker('start', container_id)
            logs_since = report['started_utc']""")
replace("                check(label + ' denied with 401/403 and exact policy preserved',\n                      after_status == 200 and denied_policy_check(status, before, after))", """                expected_status = 403 if user == MEMBER and password is None else 401
                check(label + ' exact HTTP ' + str(expected_status) + ' and exact policy preserved',
                      status == expected_status and after_status == 200 and denied_policy_check(status, before, after))""")
replace("            report['final_policy_sha256'] = digest(final)", """            # Actual separate database-admin accounts: names and roles each work.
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
            report['final_policy_sha256'] = digest(final)""")
replace("    parser.add_argument('--output', type=Path)", "    parser.add_argument('--output', type=Path)\n    parser.add_argument('--compile-report', type=Path)")
replace("    return run_probe(args.output)", """    if not args.compile_report:
        parser.error('--run requires --compile-report from the accepted gate')
    return run_probe(args.output, args.compile_report)""")
(ROOT / "candidate_http.py").write_text(source, encoding="utf-8", newline="\n")
(ROOT / "candidate-fixture-provenance.json").write_text(json.dumps({
    'original_probe_sha256': hashlib.sha256(original.read_bytes()).hexdigest(),
    'candidate_probe_sha256': hashlib.sha256(source.encode()).hexdigest(),
    'original_probe_modified': False,
    'boundary': 'readonly verified production BEAM overlay plus strict status and named/role admin cases'
}, indent=2) + '\n')
print('Prepared separate candidate_http.py; original probe unchanged')
