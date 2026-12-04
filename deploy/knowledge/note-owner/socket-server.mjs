import net from 'node:net';
import fs from 'node:fs/promises';
import { CONTROL_SOCKET, CONTROL_LIMITS, verifyControlNamespace, sameDirectories } from './socket-policy.mjs';
import { attachControlConnection } from './socket-protocol.mjs';
import { refuse } from './mapper.mjs';

/** No startup effects unless explicitly enabled and called by the existing owner. */
export async function startPrivateControlServer({ enabled, dispatch, onFailure = () => {} }, dependencies = {}) {
  if (enabled !== true) return null;
  const platform = dependencies.platform ?? process.platform;
  const uid = dependencies.uid ?? process.getuid?.();
  if (platform !== 'linux' || typeof dispatch !== 'function') refuse('private_control_unsupported');
  const files = dependencies.fs ?? fs, network = dependencies.net ?? net;
  const timers = dependencies.timers ?? { setTimeout, clearTimeout };
  const before = await verifyControlNamespace(files, uid);
  const sockets = new Set(), pending = new Set(), slots = new Set();
  let admitting = false, closing = false, closePromise = null, bound = false, identity = null;
  let fault = null, failureTask = Promise.resolve();
  const server = network.createServer({ allowHalfOpen: true }, socket => {
    if (!admitting || closing || slots.size >= CONTROL_LIMITS.connections) { socket.destroy(); return; }
    const slot = { closed: false, completed: true }; slots.add(slot);
    const release = () => { if (slot.closed && slot.completed) slots.delete(slot); };
    sockets.add(socket);
    attachControlConnection(socket, { dispatch, pending, timers, isAdmitting: () => admitting && !closing,
      onClose: () => { sockets.delete(socket); slot.closed = true; release(); },
      onDispatchStart: () => { slot.completed = false; },
      onDispatchEnd: () => { slot.completed = true; release(); } });
  });
  server.maxConnections = CONTROL_LIMITS.connections;
  server.on('error', () => {
    admitting = false;
    if (fault) return;
    fault = 'control_listener_failed';
    // Conservative policy: any listener-level error retires enrollment until explicit restart.
    try { failureTask = Promise.resolve(onFailure(fault)); } catch (error) { failureTask = Promise.reject(error); }
    failureTask.catch(() => {});
  });
  const handle = {
    get status() { return { admitting, activeConnections: sockets.size, reservedSlots: slots.size, pendingRequests: pending.size, fault,
      cleanup: 'node_native_pathname_unlink_in_trusted_namespace' }; },
    close() {
      if (closePromise) return closePromise;
      closing = true; admitting = false;
      closePromise = (async () => {
        // Node/libuv owns pathname unlink. No manual unlink and no inode-guard claim.
        const nativeClose = bound ? new Promise((resolve, reject) => {
          server.close(error => error ? reject(error) : resolve());
        }) : Promise.resolve();
        for (const socket of sockets) socket.destroy();
        await Promise.allSettled([...pending]); // Started effects finish even if the client disconnected.
        await Promise.allSettled([failureTask]);
        await nativeClose;
        let current;
        try { current = await files.lstat(CONTROL_SOCKET); }
        catch (error) { if (error?.code !== 'ENOENT') throw error; }
        if (current) fault = identity && current.dev === identity.dev && current.ino === identity.ino ? 'control_socket_cleanup_incomplete' : 'control_socket_path_changed';
      })();
      return closePromise;
    },
  };
  try {
    await new Promise((resolve, reject) => {
      server.once('error', reject);
      server.listen({ path: CONTROL_SOCKET, readableAll: false, writableAll: false }, () => {
        server.removeListener('error', reject); bound = true; resolve();
      });
    });
    const created = await files.lstat(CONTROL_SOCKET);
    if (!created.isSocket() || created.isSymbolicLink() || created.uid !== uid) refuse('unsafe_control_socket');
    identity = { dev: created.dev, ino: created.ino };
    await files.chmod(CONTROL_SOCKET, 0o600);
    const verified = await verifyControlNamespace(files, uid, { socket: 'present' });
    if (!sameDirectories(before, verified) || verified.endpoint.dev !== identity.dev || verified.endpoint.ino !== identity.ino) refuse('control_namespace_changed');
    if (fault) refuse(fault);
    admitting = true;
    return handle;
  } catch (error) { await handle.close(); throw error; }
}
