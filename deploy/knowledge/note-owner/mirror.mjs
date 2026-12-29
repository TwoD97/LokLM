import { enrollBytes, LIMITS, sha256 } from '../note-identity/identity.mjs';
import { notePath, refuse } from './mapper.mjs';

/** Uses the existing upstream protected reflector and owning FileAccessCLI binary reader. */
export function createMirrorVerifier({ mapper, fileHandler, vaultAccess, settings, parseFilePath, headerValidator, isActive }) {
  for (const [object, names] of [[fileHandler, ['dbToStorage']], [vaultAccess, ['getAbstractFileByPath', 'isFile', 'getPath', 'nativeFileToUXFileInfoStub', 'vaultReadBinary']]]) {
    if (!object || names.some(name => typeof object[name] !== 'function')) refuse('invalid_mirror_services');
  }
  function active() {
    if (isActive() !== true) refuse('owner_retired');
    if (settings()?.writeDocumentsIfConflicted !== false) refuse('unsafe_reflection_policy');
  }
  async function head(receipt) {
    active();
    const current = await mapper.readHead(receipt.path);
    if (current.deleted || current.conflicts.length || current.revision !== receipt.revision) refuse('mirror_head_changed');
    active();
  }
  return async function confirm(receipt, { reflect = false } = {}) {
    active(); notePath(receipt.path);
    if (parseFilePath(receipt.path) !== receipt.path) refuse('path_changed');
    await head(receipt);
    if (reflect) {
      // No specific revision route: that route bypasses incoming conflict protection upstream.
      if (await fileHandler.dbToStorage(receipt.path, receipt.path, false) !== true) refuse('mirror_unconfirmed');
    }
    active();
    const file = await vaultAccess.getAbstractFileByPath(receipt.path);
    if (!vaultAccess.isFile(file) || vaultAccess.getPath(file) !== receipt.path) refuse('mirror_missing');
    const before = vaultAccess.nativeFileToUXFileInfoStub(file);
    if (before.path !== receipt.path || before.stat?.type !== 'file' || !Number.isSafeInteger(before.stat.size) || before.stat.size < 0 || before.stat.size > LIMITS.bytes) refuse('mirror_invalid_stat');
    const binary = await vaultAccess.vaultReadBinary(file);
    if (!(binary instanceof ArrayBuffer)) refuse('mirror_not_binary');
    const bytes = Buffer.from(binary);
    if (bytes.length !== before.stat.size || sha256(bytes) !== receipt.sha256) refuse('mirror_bytes_changed');
    const parsed = enrollBytes(bytes, receipt.identity, receipt.identity, headerValidator);
    if (parsed.changed || parsed.identity !== receipt.identity) refuse('mirror_identity_changed');
    const afterFile = await vaultAccess.getAbstractFileByPath(receipt.path);
    if (!vaultAccess.isFile(afterFile) || vaultAccess.getPath(afterFile) !== receipt.path) refuse('mirror_missing');
    const after = vaultAccess.nativeFileToUXFileInfoStub(afterFile);
    if (after.path !== before.path || ['size', 'ctime', 'mtime', 'type'].some(key => after.stat?.[key] !== before.stat[key])) refuse('mirror_stat_changed');
    await head(receipt);
    return true;
  };
}
