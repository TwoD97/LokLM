"""Generate explicit packaged-image variants; original fixtures stay unchanged."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def change(source, before, after):
    if source.count(before) != 1:
        raise ValueError("Fixture anchor changed: " + before[:90])
    return source.replace(before, after, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build_report", type=Path)
    args = parser.parse_args()
    build = json.loads(args.build_report.read_text())
    if not build.get("accepted") or not build.get("default_image_unchanged"):
        raise ValueError("Packaged build gate not accepted")
    image = build["candidate_image_id"]
    if not image.startswith("sha256:") or len(image) != 71:
        raise ValueError("Invalid exact image ID")
    original_http = (ROOT / "candidate_http.py").read_text(encoding="utf-8")
    if hashlib.sha256(original_http.encode()).hexdigest() != "05bcc8b1a1507ed3f4a24e3474c5fbdd652db097ebb4dc24c153d534f1424f1a":
        raise ValueError("Reviewed HTTP fixture source changed")
    source = change(original_http,
        "IMAGE = 'sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9'",
        "IMAGE = " + repr(image))
    source = change(source, "compiled.get('image') != IMAGE", "compiled.get('image') != 'sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9'")
    source = change(source, "beam = (Path(compiled['output']) / 'fabric_db_meta.beam').resolve(strict=True)",
                    "beam = (Path(__file__).parent / 'evidence/production/fabric_db_meta.beam').resolve(strict=True)")
    source = change(source, """                            '--mount', 'type=volume,source=' + names['volume'] + ',target=/opt/couchdb/data',
                            '--mount', 'type=bind,source=' + str(beam) +
                            ',target=/opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam,readonly', IMAGE)""", """                            '--mount', 'type=volume,source=' + names['volume'] + ',target=/opt/couchdb/data', IMAGE)""")
    start = source.index("            # Prove the exact readonly overlay BEFORE")
    end = source.index("            docker('start', container_id)", start)
    source = source[:start] + """            # Verify packaged bytes/ownership BEFORE startup; no BEAM mount exists.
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
""" + source[end:]
    source = change(source, "            stage = 'fresh database setup'", """            # /_up can become healthy just before asynchronous admin hashing.
            # Wait for authenticated session identity; never accept failed writes.
            stage = 'administrator authentication readiness'
            while True:
                status, session = request('authenticated readiness', 'GET', '/_session', ADMIN, record=False)
                if status == 200 and isinstance(session, dict) and session.get('userCtx', {}).get('name') == ADMIN:
                    break
                if time.monotonic() >= ready_deadline:
                    raise TimeoutError('Synthetic administrator did not become ready')
                time.sleep(.1)
            stage = 'fresh database setup'""")
    (ROOT / "packaged_http.py").write_text(source, encoding="utf-8", newline="\n")

    original_gateway = (ROOT.parent / "test_gateway.py").read_text(encoding="utf-8")
    if hashlib.sha256(original_gateway.encode()).hexdigest() != "6ac23876c7911acac3365b4aaa8aca49887a1220cccd665a147a13fea21cfa73":
        raise ValueError("Reviewed original gateway fixture source changed")
    gateway = change(original_gateway, "from gateway_preflight import checks as gateway_checks", """import sys
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from gateway_preflight import checks as gateway_checks""")
    gateway = change(gateway, "HERE = Path(__file__).resolve().parent", "HERE = Path(__file__).resolve().parent.parent\nCANDIDATE_ROOT = Path(__file__).resolve().parent")
    gateway = change(gateway, "COUCH = 'loklm-test-couchdb:3.5.0'", "COUCH = " + repr(image))
    gateway = change(gateway, "KNOWLEDGE = os.environ.get('LOKLM_KNOWLEDGE_TEST_IMAGE', 'loklm-knowledge:u01-release')",
                     "KNOWLEDGE = 'sha256:bf1c6c43ed0572dd347a268af6c7a7680907da2663428391c1f6c9b25f753af4'")
    gateway = change(gateway, "LIVESYNC = 'loklm-test-livesync:1.0.51'",
                     "LIVESYNC = 'sha256:d1f30b731e0c11872da330ff29941ef92ca9ee6572c2201f7b44e1fa6a785394'")
    gateway = change(gateway, "    result = subprocess.run(command, input=data, capture_output=True, timeout=timeout, env=environment)", """    if command[0] == 'docker' and command[3] in ('pull', 'build', 'buildx'):
        raise RuntimeError('Image pulls/builds forbidden in candidate fixture')
    result = subprocess.run(command, input=data, capture_output=True, timeout=timeout, env=environment)""")
    gateway = change(gateway, "    try:\n        for name in ['appdata'", """    try:
        for required in (NGINX, KNOWLEDGE, LIVESYNC, COUCH):
            metadata = json.loads(run(['docker', 'image', 'inspect', required]).stdout)[0]
            if required == COUCH and metadata['Id'] != COUCH:
                raise RuntimeError('Candidate image identity mismatch')
        for name in ['appdata'""")
    gateway = change(gateway, "'knowledge': {'image': KNOWLEDGE}, 'livesync': {'image': LIVESYNC},\n            'setup': {'image': LIVESYNC}, 'couchdb': {'image': COUCH},\n            'gateway': {'networks':", "'knowledge': {'image': KNOWLEDGE, 'cpus': 0.5}, 'livesync': {'image': LIVESYNC, 'cpus': 0.25},\n            'setup': {'image': LIVESYNC, 'cpus': 0.25}, 'couchdb': {'image': COUCH, 'cpus': 0.5},\n            'gateway': {'cpus': 0.25, 'networks':")
    gateway = change(gateway, "['--profile', 'setup', 'run', '--rm', '--no-deps', '-T', 'setup']", "['--profile', 'setup', 'run', '--rm', '--no-deps', '--pull', 'never', '-T', 'setup']")
    gateway = change(gateway, "'--cpus', '1', '--memory', '512m'", "'--cpus', '0.5', '--memory', '512m'")
    gateway = change(gateway, "    report = None", "    report = None\n    failure = None")
    gateway = change(gateway, "    finally:\n        for name in helpers:", """    except Exception as error:
        failure = {'type': type(error).__name__, 'reason': str(error)}
        raise
    finally:
        for name in helpers:""")
    gateway = change(gateway, "            shutil.rmtree(root)", """            shutil.rmtree(root)
        if failure:
            failure_report = {'candidate_image_id': COUCH, 'project': project, 'checks': passed,
                              'failure': failure, 'accepted': False,
                              'cleanup': 'owned project containers/networks and synthetic files removed',
                              'candidate_fixture_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
            with (CANDIDATE_ROOT / 'evidence' / ('packaged-gateway-failed-' + project + '.json')).open('x') as stream:
                stream.write(json.dumps(failure_report, indent=2) + '\\n')""")
    gateway = change(gateway, "        output = HERE / 'reports'", "        report['candidate_fixture_sha256'] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()\n        report['candidate_image_id'] = COUCH\n        report['beam_overlay_used'] = False\n        output = CANDIDATE_ROOT / 'evidence'")
    gateway = change(gateway, "        (output / 'gateway-acceptance.json').write_text(json.dumps(report, indent=2) + '\\n')", """        destination = output / ('packaged-gateway-' + project + '.json')
        with destination.open('x') as stream:
            stream.write(json.dumps(report, indent=2) + '\\n')
        print(json.dumps({'report': str(destination), 'passed': len(passed), 'candidate_image_id': COUCH}))""")
    (ROOT / "packaged_gateway.py").write_text(gateway, encoding="utf-8", newline="\n")
    provenance = {"build_report": args.build_report.name, "candidate_image_id": image,
                  "original_http_variant_sha256": hashlib.sha256(original_http.encode()).hexdigest(),
                  "packaged_http_sha256": hashlib.sha256(source.encode()).hexdigest(),
                  "original_gateway_sha256": hashlib.sha256(original_gateway.encode()).hexdigest(),
                  "packaged_gateway_sha256": hashlib.sha256(gateway.encode()).hexdigest(),
                  "originals_modified": False, "gateway_assertions_removed": 0,
                  "cpu_ceiling": "1.25 services + 0.5 active sequential helper = 1.75"}
    (ROOT / "packaged-fixture-provenance.json").write_text(json.dumps(provenance, indent=2) + "\n")
    print(json.dumps({"candidate_image_id": image, "generated": ["packaged_http.py", "packaged_gateway.py"]}))


if __name__ == "__main__":
    main()
