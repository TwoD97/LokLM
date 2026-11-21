import { CONTROL_LIMITS } from './socket-policy.mjs';
import { refuse } from './mapper.mjs';

export function decodeControlFrame(bytes, limit = CONTROL_LIMITS.requestBytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 2 || bytes.length > limit || bytes.at(-1) !== 10) refuse('invalid_control_frame');
  let newlines = 0;
  for (const byte of bytes) { if (byte === 10) newlines++; if (byte === 13) refuse('invalid_control_frame'); }
  if (newlines !== 1) refuse('invalid_control_frame');
  try { return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes.subarray(0, -1)); }
  catch { refuse('invalid_control_encoding'); }
}

export function safeControlError(error, requestMayHaveCompleted = false) {
  return { ok: false, error: { code: typeof error?.code === 'string' && /^[a-z_]{1,64}$/.test(error.code) ? error.code : 'control_operation_failed',
    requestMayHaveCompleted: requestMayHaveCompleted || error?.writeMayHaveSucceeded === true } };
}
export function encodeControlResponse(result) {
  let bytes;
  try { bytes = Buffer.from(`${JSON.stringify(result)}\n`); } catch { refuse('control_response_unencodable'); }
  if (bytes.length > CONTROL_LIMITS.responseBytes) refuse('control_response_too_large');
  return bytes;
}

/** Buffers until peer EOF. No request is dispatched merely upon seeing its first newline. */
export function attachControlConnection(socket, { dispatch, isAdmitting, pending, timers, onClose, onDispatchStart, onDispatchEnd }) {
  let chunks = [], length = 0, ended = false, rejected = false, readTimer, responseTimer;
  function cleanup() { timers.clearTimeout(readTimer); timers.clearTimeout(responseTimer); chunks = []; onClose(); }
  function destroy() { rejected = true; socket.destroy(); }
  function respond(value) {
    if (socket.destroyed) return;
    let bytes;
    try { bytes = encodeControlResponse(value); }
    catch (error) { bytes = encodeControlResponse(safeControlError(error, true)); }
    responseTimer = timers.setTimeout(destroy, CONTROL_LIMITS.responseMs);
    responseTimer?.unref?.();
    socket.end(bytes);
  }
  readTimer = timers.setTimeout(destroy, CONTROL_LIMITS.readMs); readTimer?.unref?.();
  socket.on('error', destroy);
  socket.once('close', cleanup);
  socket.on('data', chunk => {
    if (ended || rejected || !isAdmitting()) { destroy(); return; }
    if (!(chunk instanceof Uint8Array)) { destroy(); return; }
    length += chunk.byteLength;
    if (length > CONTROL_LIMITS.requestBytes) { destroy(); return; }
    chunks.push(Buffer.from(chunk));
  });
  socket.once('end', () => {
    ended = true; timers.clearTimeout(readTimer);
    if (rejected || socket.destroyed || !isAdmitting()) { destroy(); return; }
    let encoded;
    try { encoded = decodeControlFrame(Buffer.concat(chunks, length)); }
    catch (error) { respond(safeControlError(error)); return; }
    chunks = [];
    onDispatchStart();
    const task = Promise.resolve().then(async () => {
      if (!isAdmitting()) { destroy(); return; }
      try { respond({ ok: true, result: await dispatch(encoded) }); }
      catch (error) { respond(safeControlError(error)); }
    });
    pending.add(task);
    task.finally(() => { pending.delete(task); onDispatchEnd(); }).catch(() => {});
  });
}
