import net from 'node:net';
import fs from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import { CONTROL_DIRECTORY, CONTROL_SOCKET, CONTROL_LIMITS, verifyControlNamespace } from './socket-policy.mjs';
import { decodeControlFrame } from './socket-protocol.mjs';
import { refuse } from './mapper.mjs';

/** Same-user local client only. No database is imported/opened and no remote address is accepted. */
export async function sendOwnerControl(request, dependencies = {}) {
  const platform = dependencies.platform ?? process.platform, uid = dependencies.uid ?? process.getuid?.();
  if (platform !== 'linux') refuse('private_control_unsupported');
  let payload;
  try { payload = Buffer.from(`${JSON.stringify(request)}\n`); } catch { refuse('invalid_control_request'); }
  if (payload.length > CONTROL_LIMITS.requestBytes) refuse('control_request_too_large');
  const files = dependencies.fs ?? fs, network = dependencies.net ?? net, timers = dependencies.timers ?? { setTimeout, clearTimeout };
  const ownerUid = uid === 0 ? (await files.lstat(CONTROL_DIRECTORY)).uid : uid;
  await verifyControlNamespace(files, ownerUid, { socket: 'present' });
  return new Promise((resolve, reject) => {
    const socket = network.createConnection({ path: CONTROL_SOCKET, allowHalfOpen: true });
    let chunks = [], size = 0, finished = false, sent = false;
    function fail() {
      if (finished) return;
      finished = true; timers.clearTimeout(timer); socket.destroy();
      const error = new Error('control_response_unconfirmed'); error.code = 'control_response_unconfirmed'; error.writeMayHaveSucceeded = sent;
      reject(error);
    }
    const timer = timers.setTimeout(fail, CONTROL_LIMITS.clientMs); timer?.unref?.();
    socket.once('connect', () => { sent = true; socket.end(payload); }); // EOF authorizes server parsing.
    socket.on('error', fail);
    socket.on('data', chunk => {
      if (finished || !(chunk instanceof Uint8Array)) { fail(); return; }
      size += chunk.byteLength;
      if (size > CONTROL_LIMITS.responseBytes) { fail(); return; }
      chunks.push(Buffer.from(chunk));
    });
    socket.once('end', () => {
      if (finished) return;
      try {
        const result = JSON.parse(decodeControlFrame(Buffer.concat(chunks, size), CONTROL_LIMITS.responseBytes));
        if (!result || typeof result !== 'object' || typeof result.ok !== 'boolean' || (result.ok ? !Object.hasOwn(result, 'result') : !result.error || typeof result.error.code !== 'string' || !/^[a-z_]{1,64}$/.test(result.error.code))) throw new Error('shape');
        finished = true; timers.clearTimeout(timer); chunks = []; socket.destroy(); resolve(result);
      } catch { fail(); }
    });
    socket.once('close', () => { if (!finished) fail(); });
  });
}

export async function runControlClient({ stdin = process.stdin, stdout = process.stdout } = {}) {
  const chunks = []; let size = 0;
  for await (const chunk of stdin) {
    const bytes = Buffer.from(chunk); size += bytes.length;
    if (size > CONTROL_LIMITS.requestBytes) refuse('control_request_too_large');
    chunks.push(bytes);
  }
  let request;
  try { request = JSON.parse(decodeControlFrame(Buffer.concat(chunks, size))); } catch { refuse('invalid_control_request'); }
  const result = await sendOwnerControl(request);
  stdout.write(`${JSON.stringify(result)}\n`);
  if (!result.ok) process.exitCode = 1;
}

// Importing this module has no connection/stdin effects; execution is an explicit operator action.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  runControlClient().catch(error => {
    process.stderr.write(`${JSON.stringify({ ok: false, error: { code: /^[a-z_]{1,64}$/.test(error?.code ?? '') ? error.code : 'control_client_failed', requestMayHaveCompleted: error?.writeMayHaveSucceeded === true } })}\n`);
    process.exitCode = 1;
  });
}
