import { EnrollmentError, LIMITS, sha256 } from '../note-identity/identity.mjs';

export function refuse(code, uncertain = false) { throw new EnrollmentError(code, uncertain); }
export function noteRevision(value) {
  if (typeof value !== 'string' || !/^[1-9][0-9]{0,15}-[a-z0-9]{1,96}$/i.test(value)) refuse('invalid_revision');
  return value;
}
export function notePath(path) {
  if (typeof path !== 'string' || Buffer.byteLength(path) > LIMITS.path || !path.endsWith('.md') || /[:\\\0\r\n]/.test(path)) refuse('invalid_path');
  if (path.split('/').some(s => !s || s === '.' || s === '..' || s.startsWith('.'))) refuse('invalid_path');
  return path;
}
export function boundedString(value, limit = 4096) {
  if (typeof value !== 'string' || !value || Buffer.byteLength(value) > limit || /[\0\r\n]/.test(value)) refuse('invalid_metadata');
  return value;
}
function safeInt(value, limit = Number.MAX_SAFE_INTEGER) {
  if (!Number.isSafeInteger(value) || value < 0 || value > limit) refuse('invalid_metadata');
  return value;
}
function deleted(meta) {
  for (const key of ['deleted', '_deleted']) if (meta[key] !== undefined && typeof meta[key] !== 'boolean') refuse('invalid_metadata');
  return meta.deleted === true || meta._deleted === true;
}
function conflicts(meta) {
  const revisions = meta._conflicts ?? [];
  if (!Array.isArray(revisions) || revisions.length > 64) refuse('invalid_conflicts');
  return revisions.map(noteRevision);
}

/** Bind already-open upstream services. This module never constructs/opens a database. */
export function createServiceMapper({ fileAccess, localDatabase, pathService, parseFilePath, identityState, isActive }) {
  for (const [object, methods] of [[fileAccess, ['checkIsTargetFile', 'fetch', 'storeWithLiveBaseRevision']], [localDatabase, ['getRaw', 'getDBEntryMeta']], [pathService, ['path2id']], [identityState, ['knownIdentity', 'identityOwner']]]) {
    if (!object || methods.some(name => typeof object[name] !== 'function')) refuse('invalid_owner_services');
  }
  if (typeof parseFilePath !== 'function' || typeof isActive !== 'function') refuse('invalid_owner_services');
  function active() { if (isActive() !== true || localDatabase.isReady !== true) refuse('owner_retired'); }
  async function read(operation) {
    active();
    const value = await operation();
    active();
    return value;
  }
  async function admit(path) {
    active();
    notePath(path);
    const parsed = parseFilePath(path);
    if (parsed !== path) refuse('path_changed');
    if (await read(() => fileAccess.checkIsTargetFile(parsed)) !== true) refuse('not_target');
    const id = boundedString(await read(() => pathService.path2id(parsed)));
    return { path: parsed, id };
  }
  function metadata(raw, admitted, expected = null) {
    if (!raw || raw._id !== admitted.id) refuse('wrong_document');
    const revision = noteRevision(raw._rev);
    if (expected !== null && revision !== expected) refuse('wrong_revision');
    const isDeleted = deleted(raw);
    if (!isDeleted) {
      if (raw.path !== admitted.path || !['plain', 'newnote', 'notes'].includes(raw.type)) refuse('wrong_document');
      safeInt(raw.size, LIMITS.bytes); safeInt(raw.ctime); safeInt(raw.mtime);
    }
    return { revision, deleted: isDeleted, conflicts: conflicts(raw) };
  }
  async function head(admitted) {
    let raw;
    try { raw = await read(() => localDatabase.getRaw(admitted.id, { conflicts: true })); }
    catch (error) {
      if (error?.status !== 404) throw error;
      // Upstream's includeDeleted path resolves current tombstones with its own bounded recheck.
      const tombstone = await read(() => localDatabase.getDBEntryMeta(admitted.path, { conflicts: true }, true));
      if (!tombstone || !deleted(tombstone)) refuse('missing_document');
      return metadata(tombstone, admitted);
    }
    return metadata(raw, admitted);
  }
  const mapper = {
    async readRevision(path, revision) {
      noteRevision(revision);
      const admitted = await admit(path);
      const raw = await read(() => localDatabase.getRaw(admitted.id, { rev: revision, conflicts: true }));
      const checked = metadata(raw, admitted, revision);
      if (checked.deleted) return checked;
      // Do not trust fetch's inverted-looking skipCheck conditions. Admission above is explicit.
      const file = await read(() => fileAccess.fetch(admitted.path, revision, true, false));
      if (!file || file.path !== path || file.name !== path.split('/').at(-1) || file.isInternal || file.isFolder || deleted(file) || !(file.body instanceof Blob)) refuse('invalid_reconstructed_file');
      if (file.stat?.type !== 'file' || file.stat.size !== raw.size || file.stat.ctime !== raw.ctime || file.stat.mtime !== raw.mtime || file.body.size !== raw.size) refuse('reconstructed_metadata_mismatch');
      const bytes = Buffer.from(await read(() => file.body.arrayBuffer()));
      if (bytes.length !== raw.size || bytes.length > LIMITS.bytes) refuse('reconstructed_size_mismatch');
      const current = await head(admitted);
      return { ...checked, conflicts: [...new Set([...checked.conflicts, ...current.conflicts])], bytes, ctime: raw.ctime, mtime: raw.mtime };
    },
    async readHead(path) { return head(await admit(path)); },
    async knownIdentity(path) { await admit(path); return read(() => identityState.knownIdentity(path)); },
    async identityOwner(id) { return read(() => identityState.identityOwner(id)); },
    async storeWithLiveBaseRevision(file, revision, skipCheck) {
      if (skipCheck !== false) refuse('target_checks_required');
      noteRevision(revision);
      const admitted = await admit(file?.path);
      if (!(file.body instanceof Blob) || file.body.size > LIMITS.bytes || file.stat?.size !== file.body.size || file.stat?.type !== 'file' || file.name !== admitted.path.split('/').at(-1) || file.isInternal || file.isFolder || deleted(file)) refuse('invalid_write_file');
      safeInt(file.stat.ctime); safeInt(file.stat.mtime);
      const current = await head(admitted);
      if (current.revision !== revision || current.deleted || current.conflicts.length) refuse('changed_or_conflicted');
      active();
      // Do not race/retire the awaited write: once dispatched its outcome must be observed.
      return await fileAccess.storeWithLiveBaseRevision(file, revision, false);
    },
    async inspectChange(change) {
      const id = boundedString(change?.id);
      if (!Array.isArray(change?.changes) || change.changes.length !== 1) refuse('ambiguous_change');
      const revision = noteRevision(change.changes[0]?.rev);
      if (change.deleted === true) return null;
      try {
      const raw = await read(() => localDatabase.getRaw(id, { rev: revision, conflicts: true }));
      if (!raw || raw._id !== id || raw._rev !== revision) refuse('wrong_document');
      if (!['plain', 'newnote', 'notes'].includes(raw.type)) return null;
      if (deleted(raw)) return null;
      const path = notePath(raw.path);
      const admitted = await admit(path);
      if (admitted.id !== id) refuse('wrong_document');
      const snapshot = await mapper.readRevision(path, revision);
      const current = await mapper.readHead(path);
      if (snapshot.deleted || snapshot.conflicts.length || current.deleted || current.conflicts.length || current.revision !== revision) refuse('changed_or_conflicted');
      return { id, path, revision, sha256: sha256(snapshot.bytes) };
      } catch (error) {
        const policyCodes = new Set(['invalid_path', 'not_target', 'changed_or_conflicted', 'invalid_metadata', 'invalid_conflicts', 'wrong_document', 'wrong_revision']);
        if (error instanceof EnrollmentError && policyCodes.has(error.code)) return { review: { id, revision, reason: error.code, disposition: 'excluded' } };
        // Database/network/missing chunk/retirement errors hold the page for retry.
        throw error;
      }
    },
  };
  return Object.freeze(mapper);
}
