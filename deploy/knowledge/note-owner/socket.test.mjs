import test from 'node:test';
import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { CONTROL_DIRECTORY, CONTROL_SOCKET, CONTROL_LIMITS, verifyControlNamespace } from './socket-policy.mjs';
import { decodeControlFrame } from './socket-protocol.mjs';
import { startPrivateControlServer } from './socket-server.mjs';
import { sendOwnerControl } from './control-client.mjs';
import { createOwnerDaemonHost } from './daemon.mjs';

const tick = () => new Promise(resolve => setImmediate(resolve));
const coded = code => error => error?.code === code;
function stat(type, mode, uid, ino) {
  return { mode, uid, dev: 1, ino, isSymbolicLink: () => type === 'symlink', isDirectory: () => type === 'dir', isSocket: () => type === 'socket' };
}
class Socket extends EventEmitter {
  destroyed = false; response = null;
  end(bytes) { this.response = bytes; this.emit('sent', bytes); }
  destroy() { if (!this.destroyed) { this.destroyed = true; this.emit('close'); } }
}
function fixture() {
  const paths = new Map([['/', stat('dir', 0o755, 0, 1)], ['/run', stat('dir', 0o755, 0, 2)], [CONTROL_DIRECTORY, stat('dir', 0o700, 1000, 3)]]);
  const operations = [], timers = new Map();
  const fs = { async lstat(p) { operations.push(['stat', p]); if (!paths.has(p)) throw Object.assign(new Error('missing'), { code: 'ENOENT' }); return paths.get(p); },
    async chmod(p, mode) { operations.push(['chmod', p, mode]); paths.get(p).mode = mode; } };
  const clock = { setTimeout(fn, ms) { const token = { unref() {} }; timers.set(token, { fn, ms }); return token; }, clearTimeout(token) { timers.delete(token); } };
  let server, client;
  const net = {
    createServer(options, onConnection) {
      assert.equal(options.allowHalfOpen, true); operations.push(['createServer']);
      server = new EventEmitter(); server.on('connection', onConnection);
      server.listen = (options, ready) => {
        operations.push(['listen', options]); assert.equal(options.path, CONTROL_SOCKET);
        paths.set(CONTROL_SOCKET, stat('socket', 0o755, 1000, 4)); queueMicrotask(ready);
      };
      server.close = callback => { operations.push(['nativeClose']); paths.delete(CONTROL_SOCKET); queueMicrotask(() => callback()); };
      return server;
    },
    createConnection(options) { assert.deepEqual(options, { path: CONTROL_SOCKET, allowHalfOpen: true }); client = new Socket(); operations.push(['connect']); queueMicrotask(() => client.emit('connect')); return client; },
  };
  return { paths, operations, timers, dependencies: { fs, net, timers: clock, platform: 'linux', uid: 1000 },
    connection() { const socket = new Socket(); server.emit('connection', socket); return socket; },
    get client() { return client; },
    listenerError() { server.emit('error', new Error('synthetic listener failure')); },
    expire(ms) { for (const { fn, ms: duration } of [...timers.values()]) if (ms === duration) fn(); },
  };
}
function frame(socket, value) { socket.emit('data', Buffer.from(`${JSON.stringify(value)}\n`)); socket.emit('end'); }

test('disabled server/import requires no namespace, network or timers', async () => {
  let touched = false;
  const dependencies = new Proxy({}, { get() { touched = true; throw new Error('must not touch'); } });
  assert.equal(await startPrivateControlServer({ enabled: false }, dependencies), null); assert.equal(touched, false);
});
test('namespace permits root-owned0755 ancestors, requires owned0700 leaf and refuses unsafe cases', async () => {
  const valid = fixture(); await verifyControlNamespace(valid.dependencies.fs, 1000);
  for (const mode of ['ancestor_write', 'ancestor_symlink', 'wrong_owner', 'leaf_mode', 'socket_exists', 'missing']) {
    const f = fixture();
    if (mode === 'ancestor_write') f.paths.get('/run').mode = 0o777;
    if (mode === 'ancestor_symlink') f.paths.set('/run', stat('symlink', 0o755, 0, 2));
    if (mode === 'wrong_owner') f.paths.get(CONTROL_DIRECTORY).uid = 2000;
    if (mode === 'leaf_mode') f.paths.get(CONTROL_DIRECTORY).mode = 0o750;
    if (mode === 'socket_exists') f.paths.set(CONTROL_SOCKET, stat('socket', 0o600, 1000, 4));
    if (mode === 'missing') f.paths.delete(CONTROL_DIRECTORY);
    await assert.rejects(startPrivateControlServer({ enabled: true, dispatch() {} }, f.dependencies));
    assert.equal(f.operations.some(row => row[0] === 'createServer'), false);
  }
});
test('EOF plus one final LF is required; first newline never dispatches', async () => {
  const f = fixture(), calls = [];
  const server = await startPrivateControlServer({ enabled: true, dispatch: async encoded => { calls.push(encoded); return { status: 'synthetic' }; } }, f.dependencies);
  const socket = f.connection(); socket.emit('data', Buffer.from('{"action":"status"}\n')); await tick(); assert.equal(calls.length, 0);
  socket.emit('end'); await tick(); assert.equal(calls.length, 1); assert.equal(JSON.parse(socket.response).ok, true);
  await server.close(); assert.equal(f.timers.size, 0);
});
test('multiple requests, missing LF, raw CR and malformed UTF8 are rejected before dispatch', async () => {
  for (const bytes of [Buffer.from('{}\n{}\n'), Buffer.from('{}'), Buffer.from('{}\r\n'), Buffer.from([123, 0xff, 125, 10])]) {
    const f = fixture(); let calls = 0;
    const server = await startPrivateControlServer({ enabled: true, dispatch: () => { calls++; } }, f.dependencies);
    const socket = f.connection(); socket.emit('data', bytes); socket.emit('end'); await tick();
    assert.equal(calls, 0); assert.equal(JSON.parse(socket.response).ok, false); await server.close();
  }
  assert.throws(() => decodeControlFrame(Buffer.from('{}\n\n')), coded('invalid_control_frame'));
});
test('split UTF8 is decoded only after EOF and never repaired', async () => {
  const f = fixture(), calls = []; const server = await startPrivateControlServer({ enabled: true, dispatch: encoded => { calls.push(JSON.parse(encoded)); return true; } }, f.dependencies);
  const socket = f.connection(), bytes = Buffer.from('{"label":"ä"}\n'), split = bytes.indexOf(0xc3) + 1;
  socket.emit('data', bytes.subarray(0, split)); socket.emit('data', bytes.subarray(split)); socket.emit('end'); await tick();
  assert.deepEqual(calls, [{ label: 'ä' }]); await server.close();
});
test('absolute read deadline, request bytes and four-connection limit prevent mutation', async () => {
  const f = fixture(); let calls = 0; const server = await startPrivateControlServer({ enabled: true, dispatch: () => { calls++; } }, f.dependencies);
  const sockets = Array.from({ length: 4 }, () => f.connection()), fifth = f.connection(); assert.equal(fifth.destroyed, true);
  sockets[0].emit('data', Buffer.alloc(CONTROL_LIMITS.requestBytes + 1)); assert.equal(sockets[0].destroyed, true);
  sockets[1].emit('data', Buffer.from('{}\n')); f.expire(CONTROL_LIMITS.readMs); sockets[1].emit('end');
  await tick(); assert.equal(calls, 0); assert.equal(server.status.activeConnections, 0); await server.close();
});
test('safe errors and response cap never expose exception text or oversized result', async () => {
  for (const mode of ['throw', 'oversized']) {
    const f = fixture(); const server = await startPrivateControlServer({ enabled: true, dispatch: async () => {
      if (mode === 'throw') throw new Error('SYNTHETIC_PRIVATE_ERROR'); return 'x'.repeat(CONTROL_LIMITS.responseBytes);
    } }, f.dependencies);
    const socket = f.connection(); frame(socket, {}); await tick();
    assert.ok(socket.response.length < 256); assert.equal(socket.response.toString().includes('SYNTHETIC_PRIVATE_ERROR'), false);
    const response = JSON.parse(socket.response); assert.equal(response.ok, false);
    if (mode === 'oversized') assert.equal(response.error.requestMayHaveCompleted, true);
    await server.close();
  }
});
test('close retires admission and both callers await a dispatched operation after client disconnect', async () => {
  const f = fixture(); let release, entered;
  const gate = new Promise(resolve => { release = resolve; }), started = new Promise(resolve => { entered = resolve; });
  const server = await startPrivateControlServer({ enabled: true, dispatch: async () => { entered(); await gate; return true; } }, f.dependencies);
  const socket = f.connection(); frame(socket, {}); await started; socket.destroy();
  const first = server.close(), second = server.close(); assert.equal(first, second);
  let done = false; second.then(() => { done = true; }); await tick(); assert.equal(done, false);
  const late = f.connection(); assert.equal(late.destroyed, true); release(); await first; assert.equal(done, true);
  assert.equal(f.operations.filter(row => row[0] === 'nativeClose').length, 1); assert.equal(f.paths.has(CONTROL_SOCKET), false);
});
test('disconnected clients retain admission slots until dispatch finishes; EOF floods cannot grow work', async () => {
  const f = fixture(); let release, calls = 0; const gate = new Promise(resolve => { release = resolve; });
  const server = await startPrivateControlServer({ enabled: true, dispatch: async () => { calls++; await gate; return true; } }, f.dependencies);
  for (let n = 0; n < CONTROL_LIMITS.connections; n++) { const socket = f.connection(); frame(socket, {}); socket.destroy(); }
  await tick(); assert.equal(calls, 4); assert.equal(server.status.activeConnections, 0); assert.equal(server.status.reservedSlots, 4);
  for (let n = 0; n < 100; n++) { const socket = f.connection(); assert.equal(socket.destroyed, true); frame(socket, {}); }
  await tick(); assert.equal(calls, 4); assert.equal(server.status.pendingRequests, 4); assert.equal(f.timers.size, 0);
  release(); await tick(); assert.equal(server.status.reservedSlots, 0); assert.equal(server.status.pendingRequests, 0);
  const next = f.connection(); frame(next, {}); await tick(); assert.equal(calls, 5); await server.close();
});
test('listener failure retires admission synchronously and close awaits its owner drain', async () => {
  const f = fixture(); let failure = null, release; const gate = new Promise(resolve => { release = resolve; });
  const server = await startPrivateControlServer({ enabled: true, dispatch: () => true, onFailure: reason => { failure = reason; return gate; } }, f.dependencies);
  f.listenerError(); assert.equal(failure, 'control_listener_failed'); assert.equal(server.status.admitting, false);
  assert.equal(f.connection().destroyed, true);
  let done = false; const close = server.close().then(() => { done = true; }); await tick(); assert.equal(done, false);
  release(); await close; assert.equal(done, true); assert.equal(server.status.fault, 'control_listener_failed');
});
test('server chmod/verifies its socket and makes no manual unlink cleanup claim', async () => {
  const f = fixture(); const server = await startPrivateControlServer({ enabled: true, dispatch: () => true }, f.dependencies);
  assert.equal(f.paths.get(CONTROL_SOCKET).mode, 0o600);
  assert.equal(server.status.cleanup, 'node_native_pathname_unlink_in_trusted_namespace');
  assert.equal(typeof f.dependencies.fs.unlink, 'undefined'); await server.close();
});
test('client validates socket permissions, sends EOF and accepts only bounded complete response', async () => {
  const f = fixture(); f.paths.set(CONTROL_SOCKET, stat('socket', 0o600, 1000, 4));
  const request = sendOwnerControl({ action: 'status' }, f.dependencies); await tick();
  assert.equal(f.client.response.toString(), '{"action":"status"}\n');
  f.client.emit('data', Buffer.from('{"ok":true,"result":{"pending":0}}\n')); f.client.emit('end');
  assert.deepEqual(await request, { ok: true, result: { pending: 0 } }); assert.equal(f.timers.size, 0);
  f.paths.get(CONTROL_SOCKET).mode = 0o666;
  await assert.rejects(sendOwnerControl({ action: 'status' }, f.dependencies), coded('unsafe_control_socket'));
});
test('root client may access sidecar-owned namespace; other UID cannot', async () => {
  const f = fixture(); f.paths.set(CONTROL_SOCKET, stat('socket', 0o600, 1000, 4));
  await assert.rejects(sendOwnerControl({}, { ...f.dependencies, uid: 2000 }), coded('unsafe_control_directory'));
  const request = sendOwnerControl({}, { ...f.dependencies, uid: 0 }); await tick();
  f.client.emit('data', Buffer.from('{"ok":true,"result":true}\n')); f.client.emit('end'); assert.equal((await request).ok, true);
});
test('client timeout/malformed/oversized response never retries an uncertain request', async () => {
  for (const mode of ['timeout', 'malformed', 'oversized']) {
    const f = fixture(); f.paths.set(CONTROL_SOCKET, stat('socket', 0o600, 1000, 4));
    const request = sendOwnerControl({}, f.dependencies); const observed = assert.rejects(request, error => error.code === 'control_response_unconfirmed' && error.writeMayHaveSucceeded === true);
    await tick();
    if (mode === 'timeout') f.expire(CONTROL_LIMITS.clientMs);
    if (mode === 'malformed') { f.client.emit('data', Buffer.from('{}\n{}\n')); f.client.emit('end'); }
    if (mode === 'oversized') f.client.emit('data', Buffer.alloc(CONTROL_LIMITS.responseBytes + 1));
    await observed; assert.equal(f.operations.filter(row => row[0] === 'connect').length, 1);
  }
});
test('daemon preparation has no startup effects; close during pending server start awaits cleanup', async () => {
  const callbacks = Object.fromEntries(['onBeforeUnload', 'onUnload', 'onSuspending', 'onResumed'].map(key => [key, []]));
  const lifecycle = Object.fromEntries(Object.keys(callbacks).map(key => [key, { addHandler(fn) { callbacks[key].push(fn); return () => callbacks[key].splice(callbacks[key].indexOf(fn), 1); } }]));
  let release, entered, controllerClosed = false, socketClosed = false, starts = 0;
  const gate = new Promise(resolve => { release = resolve; }), begun = new Promise(resolve => { entered = resolve; });
  const controller = { status: { status: 'active' }, async resume() {}, async close() { controllerClosed = true; }, async pause() {} };
  const host = createOwnerDaemonHost({ controller, lifecycle, enabled: true, startServer: async () => { starts++; entered(); await gate; return { async close() { socketClosed = true; } }; } });
  assert.equal(starts, 0); assert.equal(callbacks.onBeforeUnload.length, 0);
  const start = host.start(); const observed = assert.rejects(start, /owner_retired/); await begun;
  const first = host.close(), second = host.close(); assert.equal(first, second); assert.equal(controllerClosed, true);
  let done = false; second.then(() => { done = true; }); await tick(); assert.equal(done, false); release();
  await Promise.all([first, observed]); assert.equal(socketClosed, true); assert.equal(done, true);
});
