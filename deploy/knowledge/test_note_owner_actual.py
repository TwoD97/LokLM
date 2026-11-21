"""UNRUN actual owner acceptance. Explicit images, Linux root, synthetic data only.

No Docker activity or fixture allocation at import. See OWNER_ACTUAL_ORCHESTRATION.md.
"""
import argparse
import base64
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import re
import secrets
import selectors
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

HERE = Path(__file__).resolve().parent
DRIVER = HERE / 'note-owner/actual-owner-integration.mjs'
DRIVER_SHA = 'be96c7c02765ae4bb6dd35115db2fccbc4df2ec2cc27abde530070b82e24c88e'
IMAGE_ID = re.compile(r'^sha256:[0-9a-f]{64}$')
LABEL = 'org.loklm.synthetic-owner-acceptance'
NOTE = 'Ordinary new note.md'
HISTORY = 'Historical untouched.md'
HISTORICAL_BYTES = b'# Historical fixture\nNever approved for enrollment.\n'
RENAME = 'Renamed ordinary note.md'
ATTACHMENT = 'Ordinary attachment.bin'
OUTPUT_LIMIT = 4 * 1024 * 1024
HTTP_LIMIT = 8 * 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


class FixtureFailure(RuntimeError):
    """Only stable, nonsecret codes belong in exception messages."""


def exact_open_uri(hit):
    """Match the Rust file location, not just an Obsidian URI prefix."""
    uri, path, headings = hit.get('open_uri'), hit.get('path'), hit.get('heading_path')
    if (not isinstance(uri, str) or not isinstance(path, str)
            or not isinstance(headings, list) or not all(isinstance(h, str) for h in headings)):
        return False
    if (len(uri) > 32768 or '#' in uri or any(ord(c) <= 32 or ord(c) == 127 for c in uri)
            or re.search(r'%(?![0-9a-fA-F]{2})', uri)):
        return False
    # An empty final heading still appends '#', exactly as index.rs does.
    expected = path + '#' + headings[-1] if headings else path
    try:
        parts = urllib.parse.urlsplit(uri)
        if (parts.scheme, parts.netloc, parts.path, parts.fragment) != ('obsidian', 'open', '', ''):
            return False
        fields = urllib.parse.parse_qsl(parts.query, keep_blank_values=True, strict_parsing=True,
                                       encoding='utf-8', errors='strict', max_num_fields=2)
        return fields == [('file', expected)]
    except (ValueError, UnicodeError):
        return False


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise FixtureFailure('http_redirect_refused')


class OwnerFixture:
    def __init__(self, args):
        self.args = args
        self.identity = uuid.uuid4().hex
        self.prefix = 'loklm-owner-' + self.identity[:16]
        self.network = self.prefix + '-net'
        self.root = None
        self.evidence = None
        self.network_created = False
        self.containers = {}
        self.deadline = time.monotonic() + args.limit_seconds
        self.cleanup_deadline = None
        self.events = []
        self.report = {'schema': 1, 'status': 'unrun', 'fixture_id': self.identity,
                       'checks': [], 'phases': [], 'images': {},
                       'runtime_scope': 'actual_cli_socket_encrypted_peers_rust_lexical',
                       'same_process_settings_drain_tested': False,
                       'uncertain_effect_fault_tested': False,
                       'dense_model_tested': False, 'obsidian_ui_tested': False}
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
        self.api_token = None
        self.knowledge_ip = None
        self.daemons = {}

    def record_ownership(self):
        """Durable nonsecret recovery ledger before each resource creation."""
        if self.evidence is not None:
            value = {'fixture_id':self.identity,'label':LABEL,'network':self.network,
                     'network_create_attempted':self.network_created,'containers':self.containers,
                     'synthetic_root':str(self.root) if self.root is not None else None}
            temporary = self.evidence/'ownership.pending.json'
            temporary.write_text(json.dumps(value,indent=2)+'\n')
            temporary.replace(self.evidence/'ownership.json')

    def expect(self, condition, code):
        if not condition:
            raise FixtureFailure(code)
        self.report['checks'].append(code)

    def remaining(self, seconds):
        deadline = self.cleanup_deadline if self.cleanup_deadline is not None else self.deadline
        value = min(seconds, deadline - time.monotonic())
        if value <= 0:
            raise FixtureFailure('fixture_or_cleanup_deadline')
        return value

    def command(self, label, argv, *, timeout=30, data=None, allowed=(0,)):
        """Bound client wall time/output. Cleanup also stops server-side exec work."""
        limit = self.remaining(timeout)
        start = time.monotonic()
        env = {'PATH': os.environ.get('PATH', '/usr/bin:/bin'), 'LANG': 'C.UTF-8',
               'HOME': str(self.root or Path(tempfile.gettempdir()))}
        child = subprocess.Popen(argv, stdin=subprocess.PIPE if data is not None else subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 start_new_session=True, env=env)
        chunks = {'out': bytearray(), 'err': bytearray()}
        selector = selectors.DefaultSelector()
        reason = None
        try:
            for stream, key in ((child.stdout, 'out'), (child.stderr, 'err')):
                os.set_blocking(stream.fileno(), False)
                selector.register(stream, selectors.EVENT_READ, key)
            if data is not None:
                if len(data) > 65536:
                    raise FixtureFailure('command_input_bound')
                os.set_blocking(child.stdin.fileno(), False)
                selector.register(child.stdin, selectors.EVENT_WRITE, 'in')
                pending = memoryview(data)
            while selector.get_map():
                if time.monotonic() - start >= limit:
                    reason = 'command_deadline'
                    break
                for key, _ in selector.select(min(.2, max(.01, limit - (time.monotonic() - start)))):
                    if key.data == 'in':
                        try:
                            pending = pending[os.write(key.fd, pending):]
                        except BlockingIOError:
                            continue  # Preserve the complete pending suffix until writable again.
                        except BrokenPipeError:
                            pending = pending[len(pending):]
                        if not pending:
                            selector.unregister(key.fileobj)
                            key.fileobj.close()
                        continue
                    try:
                        block = os.read(key.fd, 65536)
                    except BlockingIOError:
                        continue
                    if not block:
                        selector.unregister(key.fileobj)
                        continue
                    chunks[key.data].extend(block)
                    if sum(len(v) for v in chunks.values()) > OUTPUT_LIMIT:
                        reason = 'command_output_bound'
                        break
                if reason:
                    break
            if reason:
                os.killpg(child.pid, signal.SIGKILL)
            child.wait(timeout=max(.1, min(5, limit - (time.monotonic() - start) + 1)))
        except BaseException:
            if child.poll() is None:
                os.killpg(child.pid, signal.SIGKILL)
                child.wait(timeout=5)
            raise
        finally:
            selector.close()
            for stream in (child.stdin, child.stdout, child.stderr):
                if stream is not None and not stream.closed:
                    stream.close()
            self.events.append({'operation': label, 'exit_code': child.returncode, 'stop_reason': reason,
                                'elapsed_seconds': round(time.monotonic() - start, 3),
                                'stdout_bytes': len(chunks['out']), 'stderr_bytes': len(chunks['err']),
                                'stdout_sha256': digest(chunks['out']), 'stderr_sha256': digest(chunks['err'])})
        if reason:
            raise FixtureFailure(reason + ':' + label)
        if child.returncode not in allowed:
            raise FixtureFailure('command_exit:' + label)
        self.last_output = {key: bytes(value) for key, value in chunks.items()}
        return child.returncode, bytes(chunks['out'])

    def docker(self, label, *argv, **kwargs):
        return self.command(label, ['docker', '--host', 'unix:///var/run/docker.sock', *argv], **kwargs)

    def inspect(self, kind, name, optional=False):
        code, output = self.docker('inspect_' + kind, kind, 'inspect', name,
                                  allowed=(0, 1) if optional else (0,))
        if code:
            # Never interpret daemon/permission errors as absence: require a successful list.
            _, names = self.docker('list_owned_' + kind, kind, 'ls',
                '--filter', 'label=' + LABEL + '=' + self.identity,
                '--format', '{{.Name}}' if kind == 'network' else '{{.Names}}',
                *([] if kind == 'network' else ['--all']))
            if name in names.decode().splitlines():
                raise FixtureFailure('inspection_failed_for_owned_resource')
            return None
        value = json.loads(output)
        if not isinstance(value, list) or len(value) != 1:
            raise FixtureFailure('inspect_shape')
        return value[0]

    def owned(self, name):
        if name not in self.containers:
            raise FixtureFailure('unregistered_container')
        value = self.inspect('container', name, optional=True)
        if value is None:
            return None
        if value['Config'].get('Labels', {}).get(LABEL) != self.identity or value['Name'] != '/' + name:
            raise FixtureFailure('container_ownership_mismatch')
        previous = self.containers[name]
        if previous is not None and value['Id'] != previous:
            raise FixtureFailure('container_id_changed')
        self.containers[name] = value['Id']
        if previous is None:
            self.record_ownership()
        return value

    def create(self, role, image, command=(), *, mounts=(), env=(), entrypoint=None,
               memory='1g', network=True, tmpfs=()):
        name = self.prefix + '-' + role
        if name in self.containers:
            raise FixtureFailure('container_name_reuse')
        self.containers[name] = None
        self.record_ownership()
        argv = ['container', 'create', '--name', name, '--label', LABEL + '=' + self.identity,
                '--pull=never', '--network', self.network if network else 'none', '--cpus', '0.5',
                '--memory', memory, '--memory-swap', memory, '--pids-limit', '128',
                '--log-driver', 'local', '--log-opt', 'max-size=5m', '--log-opt', 'max-file=1',
                '--security-opt', 'no-new-privileges:true', '--user', '1000:1000',
                '--cap-drop', 'ALL', '--read-only']
        for host, destination, writable in mounts:
            path = self.checked_path(host)
            argv += ['--mount', 'type=bind,src=' + str(path) + ',dst=' + destination + ('' if writable else ',readonly')]
        for value in env:
            argv += ['--env', value]
        for spec in tmpfs:
            argv += ['--tmpfs', spec]
        if entrypoint:
            argv += ['--entrypoint', entrypoint]
        self.docker('create_' + role, *argv, image, *command)
        value = self.owned(name)
        if value is None:
            raise FixtureFailure('created_container_absent')
        if value['HostConfig'].get('PortBindings') or value['HostConfig'].get('PublishAllPorts'):
            raise FixtureFailure('unexpected_host_port')
        return name

    def start(self, name):
        if self.owned(name) is None:
            raise FixtureFailure('start_missing_container')
        self.docker('start_owned', 'start', name)

    def oneshot(self, role, image, command, **options):
        name = self.create(role, image, command, **options)
        _, output = self.docker('oneshot_' + role, 'start', '--attach', '--interactive', name, timeout=75)
        state = self.owned(name)['State']
        self.expect(not state['Running'] and state['ExitCode'] == 0, role + '_closed_successfully')
        self.remove(name)
        return output

    def stop(self, name):
        value = self.owned(name)
        if value is not None and value['State']['Running']:
            self.docker('stop_owned', 'stop', '--time', '15', value['Id'], timeout=25)
            self.expect(not self.owned(name)['State']['Running'], 'owned_process_stopped')

    def remove(self, name):
        value = self.owned(name)
        if value is not None:
            self.docker('remove_owned', 'rm', '--force', '--volumes', value['Id'], timeout=20)
            if self.owned(name) is not None:
                raise FixtureFailure('owned_container_remains')

    def checked_path(self, path):
        path = Path(path)
        resolved = path.resolve(strict=True)
        if path == DRIVER:
            if digest(path.read_bytes()) != DRIVER_SHA or path.is_symlink():
                raise FixtureFailure('driver_identity_changed')
            return resolved
        if self.root is None or not resolved.is_relative_to(self.root) or path.is_symlink():
            raise FixtureFailure('fixture_path_escape')
        for parent in (path, *path.parents):
            if parent.is_symlink():
                raise FixtureFailure('fixture_symlink')
            if parent == self.root:
                break
        return resolved

    def mkdir(self, relative):
        path = self.root / relative
        path.mkdir(parents=True, exist_ok=False)
        os.chown(path, 1000, 1000)
        path.chmod(0o700)
        return path

    def file(self, relative, data, mode=0o600):
        path = self.root / relative
        self.checked_path(path.parent)
        with path.open('xb') as stream:
            stream.write(data)
        os.chown(path, 1000, 1000)
        path.chmod(mode)
        return path

    def read(self, relative, limit=1024*1024):
        path = self.root / relative
        self.checked_path(path)
        info = path.lstat()
        if not stat.S_ISREG(info.st_mode) or info.st_size > limit:
            raise FixtureFailure('fixture_file_bound')
        with path.open('rb') as stream:
            result = stream.read(limit + 1)
        if len(result) > limit:
            raise FixtureFailure('fixture_file_grew')
        return result

    def matches(self, relative, expected):
        try:
            return self.read(relative) == expected
        except FileNotFoundError:
            return False

    def poll(self, label, predicate, seconds=90):
        end = time.monotonic() + self.remaining(seconds)
        while time.monotonic() < end:
            if predicate():
                self.expect(True, label)
                return
            time.sleep(min(.5, max(0, end - time.monotonic())))
        raise FixtureFailure('poll_deadline:' + label)

    def address(self, name):
        value = self.owned(name)
        address = value['NetworkSettings']['Networks'][self.network]['IPAddress']
        if not ipaddress.ip_address(address).is_private:
            raise FixtureFailure('nonprivate_container_address')
        return address

    def http(self, address, port, path, *, auth=None, body=None, method='GET', timeout=5):
        if address not in self.approved_ips:
            raise FixtureFailure('unadmitted_http_address')
        headers = {'Content-Type': 'application/json'}
        if auth:
            headers['Authorization'] = auth
        request = urllib.request.Request('http://' + address + ':' + str(port) + path,
            data=None if body is None else json.dumps(body).encode(), headers=headers, method=method)
        try:
            response = self.opener.open(request, timeout=self.remaining(timeout))
        except urllib.error.HTTPError as error:
            response = error
        with response:
            raw = response.read(HTTP_LIMIT + 1)
            if len(raw) > HTTP_LIMIT:
                raise FixtureFailure('http_response_bound')
            return response.code, json.loads(raw) if raw else None

    def api(self, path, body=None, method='GET', *, timeout=5):
        return self.http(self.knowledge_ip, 8787, path, auth='Bearer ' + self.api_token,
                         body=body, method=method, timeout=timeout)

    def read_only_search(self, payload):
        """Only the fixed read-only search route may retry explicit gate rejection."""
        end = time.monotonic() + self.remaining(20)
        for _ in range(80):
            left = end - time.monotonic()
            if left <= 0:
                break
            code, value = self.api('/v1/search', payload, 'POST', timeout=min(5, left))
            if code == 200:
                return value
            if code != 429:
                raise FixtureFailure('read_only_search_http_' + str(code))
            left = end - time.monotonic()
            if left > 0:
                time.sleep(min(.25, left))
        raise FixtureFailure('read_only_search_gate_busy')

    def live_mounts(self, peer, writable_receipts=True):
        return [(self.root / peer / 'state', '/state', True), (self.root / peer / 'vault', '/vault', True),
                (self.root / 'fixture-state', '/fixture-state', writable_receipts),
                (DRIVER, '/fixture/actual-owner-integration.mjs', False)]

    def daemon(self, peer, role, enabled):
        name = self.create(role, self.args.owner_image, ['--interval', '2', 'daemon'], mounts=self.live_mounts(peer, peer == 'a'),
            env=['LOKLM_NOTE_OWNER_ENABLED=' + enabled, 'LOKLM_NOTE_OWNER_AUTHORITY=' + self.authority,
                 'LOKLM_NOTE_OWNER_FUTURE_ARRIVALS=1', 'LOKLM_NOTE_OWNER_SYNTHETIC_FIXTURE=1'],
            tmpfs=['/tmp:rw,noexec,nosuid,nodev,size=128m,mode=1777',
                   '/run/loklm-note-owner:rw,noexec,nosuid,nodev,size=1m,mode=0700,uid=1000,gid=1000'])
        self.start(name)
        self.daemons[peer] = name
        return name

    def phase(self, peer, phase):
        name = self.daemons[peer]
        self.expect(self.owned(name)['State']['Running'], 'daemon_running_before_' + phase)
        code, raw = self.docker('driver_' + phase, 'exec', name, 'node', '/fixture/actual-owner-integration.mjs', phase,
                                timeout=75, allowed=(0, 1))
        value = json.loads(raw or self.last_output['err'])
        self.report['phases'].append(value)
        self.expect(code == 0 and value.get('ok') is True and value.get('phase') == phase, 'actual_driver_' + phase)

    def owner_settled(self, label):
        def settled():
            _, raw = self.docker('owner_status', 'exec', '--interactive', self.daemons['a'], 'node',
                '/app/note-owner/control-client.mjs', data=b'{"action":"status"}\n', timeout=40)
            response = json.loads(raw)
            self.expect(response.get('ok') is True, 'actual_status_response')
            value = response['result']
            if value.get('status') != 'active' or value.get('faulted') is not False or value.get('reviews') != 0:
                raise FixtureFailure('owner_not_active_without_reviews')
            self.report['final_owner_status'] = value
            return value.get('pending') == 0
        self.poll('owner_settled_' + label, settled)

    def socket_ready(self, name):
        code, _ = self.docker('socket_readiness', 'exec', name, 'node', '-e',
            "const f=require('node:fs');try{process.exit(f.lstatSync('/run/loklm-note-owner/control.sock').isSocket()?0:1)}catch{process.exit(1)}",
            allowed=(0, 1), timeout=8)
        return code == 0

    def image_admission(self):
        for role, image in [('owner', self.args.owner_image), ('couchdb', self.args.couch_image), ('knowledge', self.args.knowledge_image)]:
            _, output = self.docker('admit_image_' + role, 'image', 'inspect', image)
            rows = json.loads(output)
            self.expect(len(rows) == 1 and rows[0]['Id'] == image and rows[0]['Os'] == 'linux', 'immutable_local_image_' + role)
            self.report['images'][role] = {'id': image, 'architecture': rows[0]['Architecture'], 'created': rows[0]['Created']}
            if role == 'owner':
                self.expect(rows[0]['Config'].get('Entrypoint') == ['node', '/app/dist/index.cjs', '/state', '--settings', '/state/settings.json', '--vault', '/vault'], 'original_owner_entrypoint')
            if role == 'knowledge':
                self.expect(rows[0]['Config'].get('Entrypoint') == ['loklm-knowledge'], 'real_knowledge_entrypoint')
        files = {}
        names = {'control-client.mjs','control.mjs','daemon.mjs','inventory.mjs','mapper.mjs','mirror.mjs','queue.mjs','runtime.mjs','settings-boundary.mjs','socket-policy.mjs','socket-protocol.mjs','socket-server.mjs','state.mjs'}
        for name in sorted(names):
            files['/app/note-owner/' + name] = digest((HERE/'note-owner'/name).read_bytes())
        for name in ('identity.mjs','yaml-header.mjs','yaml-provenance.json'):
            files['/app/note-identity/' + name] = digest((HERE/'note-identity'/name).read_bytes())
        self.file('image-files.json', json.dumps(files).encode(), 0o444)
        script = "const f=require('node:fs'),c=require('node:crypto');const m=JSON.parse(f.readFileSync('/fixture/image-files.json'));for(const [p,h] of Object.entries(m)){if(c.createHash('sha256').update(f.readFileSync(p)).digest('hex')!==h)process.exit(2)}const s=f.readFileSync('/app/dist/index.cjs','utf8');if(!s.includes('note_owner_invalid_binding'))process.exit(3);console.log(JSON.stringify({files:Object.keys(m).length,cli_sha256:c.createHash('sha256').update(s).digest('hex')}))"
        raw = self.oneshot('admit-owner-modules', self.args.owner_image, ['-e', script], entrypoint='node', network=False,
                            mounts=[(self.root/'image-files.json','/fixture/image-files.json',False)])
        self.report['owner_image_modules'] = json.loads(raw)
        self.report['owner_image_modules']['host_manifest_sha256'] = digest(json.dumps(files, sort_keys=True).encode())

    def setup(self):
        self.root = Path(tempfile.mkdtemp(prefix=self.prefix + '-', dir='/tmp')).resolve()
        self.root.chmod(0o755)
        (self.root/'ownership.json').write_text(json.dumps({'fixture_id':self.identity}))
        self.record_ownership()
        self.approved_ips = set()
        self.image_admission()
        # Register before invoking Docker so an uncertain create is inspected in cleanup.
        self.network_created = True
        self.record_ownership()
        self.docker('create_network', 'network', 'create', '--internal', '--label', LABEL + '=' + self.identity, self.network)
        net = self.inspect('network', self.network)
        self.expect(net.get('Internal') is True and net.get('Labels', {}).get(LABEL) == self.identity, 'isolated_internal_network')
        admin = secrets.token_urlsafe(32); password = secrets.token_urlsafe(32); phrase = secrets.token_urlsafe(32)
        self.file('couch.env', ('COUCHDB_USER=fixture-admin\nCOUCHDB_PASSWORD=' + admin + '\n').encode())
        couch = self.create_couch()
        self.start(couch)
        address = self.address(couch); self.approved_ips.add(address)
        self.couch_ip = address
        self.couch_auth = 'Basic ' + base64.b64encode(('fixture-admin:' + admin).encode()).decode()
        def ready():
            try:
                code, body = self.http(address,5984,'/_up',auth=self.couch_auth)
                return code == 200 and body.get('status') == 'ok'
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                return False
        self.poll('synthetic_couch_ready', ready)
        for database in ('_users','_replicator','_global_changes','knowledge'):
            code, _ = self.http(address,5984,'/'+database,auth=self.couch_auth,method='PUT')
            self.expect(code in ((201,202) if database=='knowledge' else (201,202,412)), 'couch_database_' + database)
        code, _ = self.http(address,5984,'/_users/org.couchdb.user:peer',auth=self.couch_auth,method='PUT',
                            body={'name':'peer','password':password,'roles':[],'type':'user'})
        self.expect(code in (201,202), 'nonadmin_peer_created')
        code, _ = self.http(address,5984,'/knowledge/_security',auth=self.couch_auth,method='PUT',
                            body={'admins':{'names':['fixture-admin'],'roles':[]},'members':{'names':['peer'],'roles':[]}})
        self.expect(code == 200, 'synthetic_couch_security_applied')
        for peer in ('a','b'):
            self.mkdir(peer); self.mkdir(peer+'/state'); self.mkdir(peer+'/vault')
            self.oneshot('init-'+peer, self.args.owner_image, ['/app/dist/index.cjs','init-settings','/state/settings.json'],
                         entrypoint='node', network=False, mounts=[(self.root/peer/'state','/state',True)],
                         env=['LOKLM_NOTE_OWNER_ENABLED=0'], tmpfs=['/tmp:size=128m,mode=1777'])
            path = self.root/peer/'state/settings.json'
            settings = json.loads(self.read(peer+'/state/settings.json'))
            settings.update(remoteType='', couchDB_URI='http://'+couch+':5984', couchDB_USER='peer', couchDB_PASSWORD=password,
                            couchDB_DBNAME='knowledge',liveSync=False,syncOnStart=False,syncOnSave=False,usePluginSync=False,
                            encrypt=True,passphrase=phrase,isConfigured=True)
            path.write_text(json.dumps(settings)); os.chown(path,1000,1000); path.chmod(0o600)
        self.mkdir('fixture-state')
        self.authority = str(uuid.uuid4())

    def create_couch(self):
        # Credentials never enter arguments. Upstream entrypoint keeps its image user/caps.
        name = self.prefix + '-couch'
        self.containers[name] = None
        self.record_ownership()
        self.docker('create_couch', 'container','create','--name',name,'--label',LABEL+'='+self.identity,
                    '--pull=never','--network',self.network,'--cpus','0.5','--memory','512m','--memory-swap','512m',
                    '--pids-limit','128','--log-driver','local','--log-opt','max-size=5m','--log-opt','max-file=1',
                    '--env-file',str(self.checked_path(self.root/'couch.env')),self.args.couch_image)
        value = self.owned(name)
        self.expect(not value['HostConfig'].get('PortBindings') and not value['HostConfig'].get('PublishAllPorts'), 'couch_has_no_host_ports')
        return name

    def encrypted_exclusion(self, label, markers):
        code, body = self.http(self.couch_ip,5984,'/knowledge/_all_docs?include_docs=true&limit=1001',auth=self.couch_auth)
        self.expect(code==200 and 2 < body['total_rows'] <= 1000 and len(body['rows'])==body['total_rows'], 'bounded_actual_remote_documents_' + label)
        wire = json.dumps(body, ensure_ascii=False).encode()
        self.expect(all(marker.encode() not in wire for marker in markers), 'remote_plaintext_excluded_' + label)
        self.report.setdefault('remote_observations',[]).append({'phase':label,'rows':len(body['rows']), 'response_sha256':digest(wire),
            'scope':'encrypt=true with actual peer readback and bounded document plaintext exclusion; not standalone cryptographic proof'})

    def knowledge_args(self, vault):
        return {'mounts':[(self.root/vault,'/knowledge',False),(self.root/'index','/index',True),(self.root/'api-token','/run/token',False)],
                'env':['LOKLM_VAULT=/knowledge','LOKLM_INDEX=/index','LOKLM_BIND=0.0.0.0:8787',
                       'LOKLM_TOKEN_FILE=/run/token','LOKLM_EMBED_ENDPOINT=','LOKLM_RERANK_ENDPOINT=',
                       'LOKLM_ANSWER_ENDPOINT=', 'LOKLM_MODEL_RUNTIME='],
                'memory':'2g','tmpfs':['/tmp:size=64m,mode=1777']}

    def source_rows(self):
        code, rows = self.api('/v1/sources')
        if code != 200 or not isinstance(rows, list):
            raise FixtureFailure('rust_sources_unavailable')
        return rows

    def reconcile(self, expected):
        end = time.monotonic() + self.remaining(20)
        while time.monotonic() < end:
            code, value = self.api('/v1/reconcile', {}, 'POST')
            if code == 429:  # Current handler refuses before acquiring gate/performing work.
                time.sleep(.25)
                continue
            self.expect(code == expected, 'rust_reconcile_http_' + str(expected))
            return value
        raise FixtureFailure('rust_reconcile_gate_busy')

    def index_admission(self, identity, enrolled):
        self.mkdir('index'); self.mkdir('index-admission-vault')
        self.file('index-admission-vault/'+NOTE, enrolled)
        self.api_token = secrets.token_urlsafe(40)
        self.file('api-token',self.api_token.encode(),0o400)
        raw = self.oneshot('rust-seed-index',self.args.knowledge_image,['reconcile'],network=False,
                           **self.knowledge_args('index-admission-vault'))
        seeded = json.loads(raw)
        self.expect(seeded['sources']==1 and seeded['chunks']>0 and seeded['embedded']==0, 'real_nonempty_index_from_actual_owner_bytes')
        self.report['index_setup']={'scope':'single admitted real-note snapshot, not successful full peer-B scan',
                                    'source_id':identity,'note_sha256':digest(enrolled),'index_status':seeded}
        name = self.create('rust-knowledge',self.args.knowledge_image,['serve'],**self.knowledge_args('b/vault'))
        self.start(name); self.knowledge = name
        self.knowledge_ip=self.address(name); self.approved_ips.add(self.knowledge_ip)
        def serving():
            try:return self.api('/v1/status')[0]==200
            except (urllib.error.URLError,TimeoutError,ConnectionError):return False
        self.poll('real_rust_service_available',serving)
        self.reconcile(409)
        code, status=self.api('/v1/status')
        self.expect(code==200 and status['dense'] is False and status['fingerprint']=='lexical-only-v1'
                    and status['last_error']=='reconcile_failed', 'real_whole_scan_failure_recorded')
        self.expect(status['index']==seeded, 'failed_whole_scan_preserves_nonempty_index_status')
        rows=self.source_rows()
        self.expect(len(rows)==1 and rows[0]['source_id']==identity and rows[0]['path']==NOTE
                    and rows[0]['content_hash']==digest(enrolled), 'failed_whole_scan_preserves_original_indexed_row')
        code, readiness=self.api('/v1/ready')
        self.expect(code==503 and readiness['ready'] is False, 'failed_whole_scan_not_ready')
        self.expect(self.read('b/vault/'+HISTORY)==HISTORICAL_BYTES and self.read('b/vault/'+NOTE)==enrolled, 'rust_scan_does_not_rewrite_peer_files')
        self.report['preapproval_refusal']={'http':409,'ready_http':503,'index_status':status['index'],'retained_sources':rows}

    def search(self, query, identity, path, content):
        body=self.read_only_search({'query':query,'source_ids':[identity]})
        self.expect(bool(body['hits']), 'lexical_hit_'+query)
        self.expect(all(row['source_id']==identity and row['path']==path and row['source_hash']==digest(content)
                        and exact_open_uri(row) for row in body['hits']), 'exact_source_opening_'+query)

    def run(self):
        self.setup()
        raw=self.oneshot('seed',self.args.owner_image,['/fixture/actual-owner-integration.mjs','seed'],
            entrypoint='node',network=False,mounts=self.live_mounts('a'),
            env=['LOKLM_NOTE_OWNER_SYNTHETIC_FIXTURE=1','LOKLM_NOTE_OWNER_ENABLED=0'])
        seed=json.loads(raw)
        self.expect(seed.get('ok') is True and seed.get('phase')=='seed','driver_seed_uuid_free')
        self.report['phases'].append(seed)
        disabled=self.daemon('a','disabled-a','0'); self.daemon('b','peer-b','0')
        self.poll('disabled_real_daemons_replicate_historical_bytes',lambda:self.matches('b/vault/'+HISTORY,HISTORICAL_BYTES))
        self.phase('a','disabled'); self.phase('b','disabled')
        self.stop(disabled); self.remove(disabled)
        owner=self.daemon('a','owner-a','1')
        self.poll('enabled_owner_private_socket',lambda:self.socket_ready(owner))
        self.phase('a','initialize'); self.phase('a','create')
        self.report['initialization_receipt']=json.loads(self.read('fixture-state/initialized.json',65536))
        enrolled_receipt=json.loads(self.read('fixture-state/enrolled.json',65536))
        identity=enrolled_receipt['identity']
        self.expect(str(uuid.UUID(identity))==identity,'identity_generated_by_actual_owner')
        enrolled=self.read('a/vault/'+NOTE)
        self.expect(digest(enrolled)==enrolled_receipt['enrolledSha256'],'enrolled_receipt_matches_actual_file')
        before=self.owned(owner)['State']['StartedAt']
        self.stop(owner); self.start(owner)
        self.poll('restarted_owner_private_socket',lambda:self.socket_ready(owner))
        self.expect(self.owned(owner)['State']['StartedAt']!=before,'real_same_container_daemon_restart_observed')
        self.phase('a','restart'); self.phase('b','peer')
        self.encrypted_exclusion('initial',['Never approved for enrollment.','Ordinary creation without an identity.','Synthetic only.'])
        self.index_admission(identity,enrolled)
        self.phase('a','historical'); self.phase('b','historical-peer')
        self.report['historical_approval']=json.loads(self.read('fixture-state/historical-approved-proposal.json',65536))
        older=json.loads(self.read('fixture-state/historical-enrolled.json',65536))
        history_id=older['identity']
        self.expect(str(uuid.UUID(history_id))==history_id and history_id!=identity,'distinct_actual_historical_identity')
        history=self.read('b/vault/'+HISTORY)
        self.expect(digest(history)==older['enrolledSha256'],'historical_receipt_matches_peer')
        self.reconcile(200)
        rows=self.source_rows()
        self.expect({row['source_id']:row['path'] for row in rows}=={identity:NOTE,history_id:HISTORY},'two_real_enrolled_sources_indexed')
        self.search('Ordinary',identity,NOTE,enrolled)
        self.search('Historical',history_id,HISTORY,history)
        code, readiness=self.api('/v1/ready')
        self.expect(code==200 and readiness['ready'] is True,'full_peer_vault_ready_after_consent')
        unchanged=self.reconcile(200)
        self.expect(unchanged['embedded']==0,'unchanged_lexical_reconcile_has_no_embeddings')
        excluded=self.read_only_search({'query':'Ordinary','source_ids':[str(uuid.uuid4())]})
        self.expect(excluded['hits']==[],'unrelated_source_scope_empty')
        binary=bytes(range(256))*1024+b'OWNER_ATTACHMENT_SYNTHETIC_PLAINTEXT'
        self.file('a/vault/'+ATTACHMENT,binary)
        self.poll('ordinary_attachment_exact_peer_replication',lambda:self.matches('b/vault/'+ATTACHMENT,binary))
        self.expect(b'loklm_id:' not in binary,'attachment_fixture_has_no_identity')
        self.owner_settled('attachment')
        edited=enrolled+b'\r\nOwnerPeerEditedToken readback from peer B.\r\n'
        self.checked_path(self.root/'b/vault'/NOTE).write_bytes(edited)
        self.poll('watched_peer_b_edit_reaches_owner',lambda:self.matches('a/vault/'+NOTE,edited))
        self.poll('rust_watcher_indexes_edit',lambda:any(row['source_id']==identity and row['content_hash']==digest(edited) for row in self.source_rows()))
        self.search('OwnerPeerEditedToken',identity,NOTE,edited)
        self.owner_settled('edit')
        self.expect(not (self.root/'b/vault'/RENAME).exists(),'rename_destination_unused')
        self.checked_path(self.root/'b/vault'/NOTE).rename(self.root/'b/vault'/RENAME)
        self.poll('watched_peer_b_rename_reaches_owner',lambda:self.matches('a/vault/'+RENAME,edited) and not (self.root/'a/vault'/NOTE).exists())
        self.poll('rust_watcher_keeps_id_new_opening_path',lambda:any(row['source_id']==identity and row['path']==RENAME and row['content_hash']==digest(edited) for row in self.source_rows()))
        self.search('OwnerPeerEditedToken',identity,RENAME,edited)
        self.owner_settled('rename')
        self.encrypted_exclusion('edited',['OwnerPeerEditedToken','Never approved for enrollment.','OWNER_ATTACHMENT_SYNTHETIC_PLAINTEXT'])
        self.checked_path(self.root/'b/vault'/RENAME).unlink()
        self.poll('watched_peer_b_delete_reaches_owner',lambda:not (self.root/'a/vault'/RENAME).exists() and not (self.root/'a/vault'/NOTE).exists())
        self.poll('rust_watcher_removes_deleted_source',lambda:[row['source_id'] for row in self.source_rows()]==[history_id])
        deleted=self.read_only_search({'query':'OwnerPeerEditedToken','source_ids':[identity]})
        self.expect(deleted['hits']==[],'deleted_source_not_retrieved')
        self.search('Historical',history_id,HISTORY,history)
        self.owner_settled('delete')
        self.expect(self.read('a/vault/'+HISTORY)==history and self.read('b/vault/'+HISTORY)==history,'unrelated_historical_source_preserved')
        self.expect(self.read('a/vault/'+ATTACHMENT)==binary and self.read('b/vault/'+ATTACHMENT)==binary,'attachment_survives_edit_rename_delete_without_enrollment')
        self.report['attachment']={'bytes':len(binary),'sha256':digest(binary)}
        self.report['generated_identities']={'new':identity,'historical':history_id}
        self.report['status']='passed_declared_external_scope'

    def cleanup(self):
        self.cleanup_deadline=time.monotonic()+120
        failures=[]
        for name in reversed(list(self.containers)):
            try:
                self.stop(name)
                self.remove(name)
            except BaseException:
                failures.append({'resource':name,'failure':'owned_container_cleanup_unconfirmed'})
        if self.network_created:
            try:
                value=self.inspect('network',self.network,optional=True)
                if value is not None:
                    if value.get('Labels',{}).get(LABEL)!=self.identity or value.get('Containers'):
                        raise FixtureFailure('network_ownership_or_attachments')
                    self.docker('remove_owned_network','network','rm',self.network,timeout=15)
            except BaseException:
                failures.append({'resource':self.network,'failure':'owned_network_cleanup_unconfirmed'})
        if self.root is not None:
            try:
                expected=Path('/tmp').resolve()
                if self.root.parent!=expected or not self.root.name.startswith(self.prefix+'-') or self.root.is_symlink():
                    raise FixtureFailure('temporary_root_ownership')
                if json.loads((self.root/'ownership.json').read_text())!={'fixture_id':self.identity}:
                    raise FixtureFailure('temporary_root_marker')
                if failures:
                    self.root.chmod(0o700)
                else:
                    if not shutil.rmtree.avoids_symlink_attacks:
                        raise FixtureFailure('safe_temporary_cleanup_unavailable')
                    shutil.rmtree(self.root)
            except BaseException:
                failures.append({'resource':'synthetic_temp_root','failure':'temporary_cleanup_unconfirmed'})
        self.report['cleanup']={'complete':not failures,'failures':failures,'retained_fixture_root':str(self.root) if failures else None}
        if failures:
            self.report['status']='failed_cleanup'


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--owner-image',required=True)
    parser.add_argument('--couch-image',required=True)
    parser.add_argument('--knowledge-image',required=True)
    parser.add_argument('--evidence-dir',required=True,type=Path)
    parser.add_argument('--limit-seconds',type=int,default=1200)
    parser.add_argument('--execute-synthetic-owner-acceptance',action='store_true',required=True)
    args=parser.parse_args()
    if sys.platform!='linux' or os.geteuid()!=0:
        parser.error('requires scheduled Linux root execution against local unix Docker socket')
    if not all(IMAGE_ID.fullmatch(value) for value in (args.owner_image,args.couch_image,args.knowledge_image)):
        parser.error('all three images must be explicit already-built sha256 IDs; tags/defaults refused')
    if not 120 <= args.limit_seconds <= 1800:
        parser.error('limit must be within120..1800seconds')
    if digest(DRIVER.read_bytes())!=DRIVER_SHA or DRIVER.is_symlink():
        parser.error('reviewed driver identity changed')
    evidence=args.evidence_dir.absolute()
    if evidence.exists() or evidence.is_symlink() or not evidence.parent.is_dir() or evidence.parent.resolve()!=evidence.parent:
        parser.error('evidence directory must be new with an existing canonical non-symlink parent')
    evidence.mkdir(mode=0o700)
    fixture=OwnerFixture(args)
    fixture.evidence=evidence
    fixture.record_ownership()
    print(json.dumps({'state':'starting','fixture_id':fixture.identity,'evidence':str(evidence)}),flush=True)
    fixture.report['source_hashes']={str(path.relative_to(HERE)):digest(path.read_bytes()) for path in
        (Path(__file__).resolve(),DRIVER,HERE/'LiveSync.Dockerfile',HERE/'compose.note-owner.yaml')}
    fixture.report['started_utc']=time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime())
    def interrupted(_signal,_frame):
        raise FixtureFailure('supervisor_interrupted_or_deadline')
    prior=signal.signal(signal.SIGTERM,interrupted)
    signal.signal(signal.SIGALRM,interrupted)
    signal.setitimer(signal.ITIMER_REAL,args.limit_seconds)
    try:
        fixture.run()
    except BaseException as error:
        fixture.report['status']='failed'
        fixture.report['failure']=str(error) if isinstance(error,FixtureFailure) else type(error).__name__
    finally:
        signal.setitimer(signal.ITIMER_REAL,0)
        # Repeated signals cannot skip exact owned cleanup. No broad service cleanup.
        signal.signal(signal.SIGTERM,signal.SIG_IGN)
        signal.signal(signal.SIGINT,signal.SIG_IGN)
        fixture.cleanup()
        fixture.report['operations']=fixture.events
        fixture.report['finished_utc']=time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime())
        try:
            fixture.report['source_hashes_unchanged']=all(digest((HERE/name).read_bytes())==sha for name,sha in fixture.report['source_hashes'].items())
        except OSError:
            fixture.report['source_hashes_unchanged']=False
        if not fixture.report['source_hashes_unchanged']:
            fixture.report['status']='failed_source_drift'
        (evidence/'report.json').write_text(json.dumps(fixture.report,indent=2)+'\n')
        signal.signal(signal.SIGTERM,prior)
    print(json.dumps({'status':fixture.report['status'],'checks':len(fixture.report['checks']),
                      'cleanup_complete':fixture.report['cleanup']['complete'],'report':str(evidence/'report.json')}))
    return 0 if fixture.report['status']=='passed_declared_external_scope' else 1


if __name__=='__main__':
    raise SystemExit(main())
