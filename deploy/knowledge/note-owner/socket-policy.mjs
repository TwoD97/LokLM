import { refuse } from './mapper.mjs';

export const CONTROL_DIRECTORY = '/run/loklm-note-owner';
export const CONTROL_SOCKET = `${CONTROL_DIRECTORY}/control.sock`;
export const CONTROL_LIMITS = Object.freeze({ requestBytes: 65536, responseBytes: 1048576, connections: 4, readMs: 5000, responseMs: 5000, clientMs: 30000 });

/** Read-only namespace admission. Provisioning belongs to the reviewed deployment. */
export async function verifyControlNamespace(fs, uid, { socket = 'absent' } = {}) {
  if (!Number.isSafeInteger(uid) || uid < 0) refuse('control_uid_unavailable');
  const identities = [];
  for (const name of ['/', '/run', CONTROL_DIRECTORY]) {
    const stat = await fs.lstat(name);
    if (stat.isSymbolicLink() || !stat.isDirectory() || ![0, uid].includes(stat.uid) || (stat.mode & 0o022) !== 0) refuse('unsafe_control_directory');
    if (name === CONTROL_DIRECTORY && (stat.uid !== uid || (stat.mode & 0o7777) !== 0o700)) refuse('unsafe_control_directory');
    identities.push({ name, dev: stat.dev, ino: stat.ino });
  }
  let endpoint;
  try { endpoint = await fs.lstat(CONTROL_SOCKET); }
  catch (error) { if (error?.code !== 'ENOENT') throw error; }
  if (socket === 'absent') { if (endpoint) refuse('control_socket_exists'); }
  else if (socket === 'present') {
    if (!endpoint || endpoint.isSymbolicLink() || !endpoint.isSocket() || endpoint.uid !== uid || (endpoint.mode & 0o7777) !== 0o600) refuse('unsafe_control_socket');
  } else refuse('invalid_control_check');
  return { directories: identities, endpoint: endpoint ? { dev: endpoint.dev, ino: endpoint.ino } : null };
}

export function sameDirectories(before, after) {
  return before.directories.length === after.directories.length && before.directories.every((row, i) => row.name === after.directories[i].name && row.dev === after.directories[i].dev && row.ino === after.directories[i].ino);
}
