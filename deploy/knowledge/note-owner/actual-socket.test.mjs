/** Actual Linux transport fixture. Run only in the explicitly scheduled isolated container. */
import nodeTest from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import net from 'node:net';
import { once } from 'node:events';
import { startPrivateControlServer } from './socket-server.mjs';
import { sendOwnerControl } from './control-client.mjs';
import { CONTROL_DIRECTORY, CONTROL_SOCKET, CONTROL_LIMITS } from './socket-policy.mjs';

const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
let firstFailure = false;
function test(name, body) {
  return nodeTest(name, async context => {
    if (firstFailure) { context.skip('stopped after first fixture failure'); return; }
    try { await body(context); }
    catch (error) { firstFailure = true; throw error; }
  });
}
async function until(predicate, limit = 2000) {
  const deadline = Date.now() + limit;
  while (!predicate()) { if (Date.now() >= deadline) throw new Error('synthetic barrier timeout'); await delay(10); }
}
async function absent() { await assert.rejects(fs.lstat(CONTROL_SOCKET), error => error.code === 'ENOENT'); }
async function connect() {
  const socket = net.createConnection({ path: CONTROL_SOCKET, allowHalfOpen: true });
  await once(socket, 'connect'); return socket;
}
function reply(socket) {
  return new Promise(resolve => {
    const chunks = []; let size = 0, error = null, done = false;
    const timer = setTimeout(() => { error = 'fixture_timeout'; socket.destroy(); }, 10000);
    const finish = () => { if (done) return; done = true; clearTimeout(timer); socket.destroy(); resolve({ bytes: Buffer.concat(chunks), error }); };
    socket.on('data', chunk => { size += chunk.length; if (size > CONTROL_LIMITS.responseBytes + 1) { error = 'fixture_response_bound'; socket.destroy(); } else chunks.push(chunk); });
    socket.on('error', failure => { error = failure.code ?? 'socket_error'; });
    socket.once('end', finish); socket.once('close', finish);
  });
}
async function rawRequest(bytes) { const socket = await connect(); const result = reply(socket); socket.end(bytes); return result; }

test('fixture confirms exact runtime identity and fixed private root before transport work', async () => {
  assert.equal(process.platform, 'linux'); assert.equal(process.getuid(), 1000); assert.equal(process.getgid(), 1000);
  assert.equal(process.versions.node.split('.')[0], '22');
  const parent = await fs.lstat(CONTROL_DIRECTORY);
  assert.equal(parent.isDirectory(), true); assert.equal(parent.isSymbolicLink(), false); assert.equal(parent.uid, 1000); assert.equal(parent.mode & 0o7777, 0o700);
  await absent();
  console.log(JSON.stringify({ fixture: 'loklm_private_control_actual_socket', node: process.version, libuv: process.versions.uv,
    platform: process.platform, arch: process.arch, uid: process.getuid(), gid: process.getgid() }));
});

test('actual server and operator client exchange one EOF-framed request and native close unlinks', async () => {
  const calls = []; const server = await startPrivateControlServer({ enabled: true, dispatch: encoded => { calls.push(JSON.parse(encoded)); return { count: calls.length }; } });
  try {
    const endpoint = await fs.lstat(CONTROL_SOCKET); assert.equal(endpoint.isSocket(), true); assert.equal(endpoint.mode & 0o7777, 0o600); assert.equal(endpoint.uid, 1000);
    assert.deepEqual(await sendOwnerControl({ action: 'status' }), { ok: true, result: { count: 1 } });
    assert.deepEqual(calls, [{ action: 'status' }]);
  } finally { await server.close(); }
  await absent();
});

test('actual EOF gate rejects two lines, malformed UTF8 and oversized input without dispatch', async () => {
  let calls = 0; const server = await startPrivateControlServer({ enabled: true, dispatch: () => { calls++; return true; } });
  try {
    const socket = await connect(), response = reply(socket);
    socket.write('{}\n'); await delay(100); assert.equal(calls, 0); socket.end('{}\n');
    assert.equal(JSON.parse((await response).bytes).ok, false); assert.equal(calls, 0);
    const invalid = await rawRequest(Buffer.from([123, 0xff, 125, 10])); assert.equal(JSON.parse(invalid.bytes).ok, false);
    await rawRequest(Buffer.alloc(CONTROL_LIMITS.requestBytes + 1, 120)); assert.equal(calls, 0);
  } finally { await server.close(); }
  await absent();
});

test('actual partial request expires under the absolute five-second read deadline', async () => {
  let calls = 0; const server = await startPrivateControlServer({ enabled: true, dispatch: () => { calls++; return true; } });
  try {
    const socket = await connect(), response = reply(socket), began = Date.now(); socket.write('{"action":');
    const result = await response, elapsed = Date.now() - began;
    assert.equal(result.bytes.length, 0); assert.notEqual(result.error, 'fixture_timeout');
    assert.ok(elapsed >= CONTROL_LIMITS.readMs - 100 && elapsed < 9000); assert.equal(calls, 0);
  } finally { await server.close(); }
  await absent();
});

test('actual disconnected-client flood retains four work slots and admits again after completion', async () => {
  let release, calls = 0; const gate = new Promise(resolve => { release = resolve; });
  const server = await startPrivateControlServer({ enabled: true, dispatch: async () => { calls++; await gate; return true; } });
  const peers = [];
  try {
    for (let n = 0; n < 4; n++) { const socket = await connect(); socket.on('error', () => {}); socket.end('{}\n'); peers.push(socket); }
    await until(() => calls === 4);
    const clientClosures = peers.map(socket => once(socket, 'close'));
    peers.forEach(socket => socket.destroy()); await Promise.all(clientClosures);
    // Client-local close does not assert remote writable-half closure after an earlier EOF.
    console.log(JSON.stringify({ fixture: 'loklm_private_control_disconnect_observation',
      clientClosures: clientClosures.length, serverActiveConnections: server.status.activeConnections,
      reservedSlots: server.status.reservedSlots, pendingRequests: server.status.pendingRequests }));
    assert.equal(server.status.reservedSlots, 4); assert.equal(server.status.pendingRequests, 4);
    for (let n = 0; n < 20; n++) await rawRequest(Buffer.from('{}\n'));
    assert.equal(calls, 4); assert.equal(server.status.pendingRequests, 4);
    release(); await until(() => server.status.reservedSlots === 0);
    assert.equal((await sendOwnerControl({ action: 'status' })).ok, true); assert.equal(calls, 5);
  } finally { release(); peers.forEach(socket => socket.destroy()); await server.close(); }
  await absent();
});

test('actual close callers wait for a dispatched effect after client disconnect', async () => {
  let release, entered; const gate = new Promise(resolve => { release = resolve; }), begun = new Promise(resolve => { entered = resolve; });
  const server = await startPrivateControlServer({ enabled: true, dispatch: async () => { entered(); await gate; return true; } });
  const request = sendOwnerControl({ action: 'status' }); const unconfirmed = assert.rejects(request, error => error.code === 'control_response_unconfirmed' && error.writeMayHaveSucceeded === true);
  await begun; const first = server.close(), second = server.close(); assert.equal(first, second);
  let done = false; second.then(() => { done = true; }); await delay(100); assert.equal(done, false);
  release(); await Promise.all([first, unconfirmed]); assert.equal(done, true); await absent();
});

test('actual unsafe parent mode and preexisting listener are refused without removing that listener', async () => {
  await fs.chmod(CONTROL_DIRECTORY, 0o750);
  try { await assert.rejects(startPrivateControlServer({ enabled: true, dispatch: () => true }), error => error.code === 'unsafe_control_directory'); }
  finally { await fs.chmod(CONTROL_DIRECTORY, 0o700); }
  await absent();
  const existing = net.createServer(socket => socket.destroy());
  await new Promise((resolve, reject) => { existing.once('error', reject); existing.listen(CONTROL_SOCKET, resolve); });
  try {
    const original = await fs.lstat(CONTROL_SOCKET);
    await assert.rejects(startPrivateControlServer({ enabled: true, dispatch: () => true }), error => error.code === 'control_socket_exists');
    const after = await fs.lstat(CONTROL_SOCKET); assert.equal(after.ino, original.ino); assert.equal(existing.listening, true);
  } finally { await new Promise((resolve, reject) => existing.close(error => error ? reject(error) : resolve())); }
  await absent();
});

test('actual transport with injected listener-error event retires admission and awaits owner drain', async () => {
  let native, failure, release; const gate = new Promise(resolve => { release = resolve; });
  const server = await startPrivateControlServer({ enabled: true, dispatch: () => true, onFailure: reason => { failure = reason; return gate; } }, {
    net: { createServer(...args) { native = net.createServer(...args); return native; } },
  });
  native.emit('error', new Error('synthetic listener fault event'));
  assert.equal(failure, 'control_listener_failed'); assert.equal(server.status.admitting, false);
  const rejected = await rawRequest(Buffer.from('{}\n')); assert.equal(rejected.bytes.length, 0);
  const close = server.close(); let done = false; close.then(() => { done = true; }); await delay(100); assert.equal(done, false);
  release(); await close; assert.equal(done, true); await absent();
});
