import { createHash, randomUUID } from 'node:crypto';

export const LIMITS = Object.freeze({ bytes: 4 * 1024 * 1024, frontmatter: 16384, path: 4096, revision: 128 });
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const REVISION = /^[1-9][0-9]{0,15}-[0-9a-z]{1,96}$/i;
const BOM = Buffer.from([0xef, 0xbb, 0xbf]);

export class EnrollmentError extends Error {
  constructor(code, writeMayHaveSucceeded = false) {
    super(code);
    this.name = 'EnrollmentError';
    this.code = code;
    this.writeMayHaveSucceeded = writeMayHaveSucceeded;
  }
}
function fail(code, uncertain = false) { throw new EnrollmentError(code, uncertain); }
export function sha256(bytes) { return createHash('sha256').update(bytes).digest('hex'); }
function validId(id) { return typeof id === 'string' && UUID.test(id); }
function revision(value) {
  if (typeof value !== 'string' || value.length > LIMITS.revision || !REVISION.test(value)) fail('invalid_revision');
  return value;
}
function bytesCopy(input) {
  if (!(input instanceof Uint8Array) || input.byteLength > LIMITS.bytes) fail('invalid_bytes');
  const bytes = Buffer.from(input);
  let text;
  try { text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes); }
  catch { fail('unsupported_encoding'); }
  if (text.includes('\0') || text.replaceAll('\r\n', '').includes('\r')) fail('unsupported_text');
  return bytes;
}
function scalar(value) {
  // Deliberately small flat YAML subset. Nothing is reserialized or repaired.
  if (!value || value.startsWith('#')) return true;
  if (value.startsWith('"')) return /^"(?:[^"\\\r\n]|\\["\\/bfnrt]|\\u[0-9a-fA-F]{4})*"(?:\s+#.*)?$/.test(value);
  if (value.startsWith("'")) return /^'(?:[^']|'')*'(?:\s+#.*)?$/.test(value);
  return !/^[\[\]{}&*!|>@`%?]/.test(value) && !/:\s/.test(value) && !/[\[\]{}]/.test(value);
}

/** Return a new buffer and one insertion range; never mutate or normalize input. */
export function enrollBytes(input, newId, knownIdentity = null, headerValidator = null) {
  const bytes = bytesCopy(input);
  if (!validId(newId) || (knownIdentity !== null && !validId(knownIdentity))) fail('invalid_identity');
  const offset = bytes.subarray(0, 3).equals(BOM) ? 3 : 0;
  const text = bytes.subarray(offset).toString('utf8');
  if (text.startsWith('\ufeff')) fail('repeated_bom');
  let insertionOffset = offset;
  let newline = text.includes('\n') && text.slice(0, text.indexOf('\n')).endsWith('\r') ? '\r\n' : '\n';
  let existing = null;
  let hasFrontmatter = false;
  let headerBytes = 0;
  if (/^---(?:\r?\n|$)/.test(text)) {
    hasFrontmatter = true;
    const first = text.indexOf('\n');
    if (first < 0) fail('malformed_frontmatter');
    newline = text[first - 1] === '\r' ? '\r\n' : '\n';
    insertionOffset += first + 1; // Opening marker is ASCII.
    const end = /^---(?:\r?\n|$)/gm;
    end.lastIndex = first + 1;
    const match = end.exec(text);
    if (!match || Buffer.byteLength(text.slice(0, match.index + match[0].length), 'utf8') > LIMITS.frontmatter) fail('malformed_frontmatter');
    headerBytes = Buffer.byteLength(text.slice(0, match.index + match[0].length), 'utf8');
    const header = text.slice(first + 1, match.index);
    if (headerValidator !== null) {
      if (typeof headerValidator !== 'function') fail('invalid_header_validator');
      existing = headerValidator(header);
      if (existing !== null && !validId(existing)) fail('invalid_identity');
      if (existing !== null) existing = existing.toLowerCase();
    } else {
      const keys = new Set();
      for (const line of header.split(/\r?\n/)) {
        if (!line.trim() || /^\s*#/.test(line)) continue;
        const field = /^([A-Za-z_][A-Za-z0-9_-]*):(?:[ \t]+(.*)|[ \t]*)$/.exec(line);
        if (!field || !scalar(field[2] ?? '')) fail('unsupported_frontmatter');
        const [, key, value = ''] = field;
        if (keys.has(key)) fail(key === 'loklm_id' ? 'duplicate_identity' : 'duplicate_frontmatter_key');
        keys.add(key);
        if (key === 'loklm_id') {
          const identity = /^(?:([0-9a-f-]+)|"([0-9a-f-]+)"|'([0-9a-f-]+)')[ \t]*$/i.exec(value);
          existing = identity && (identity[1] ?? identity[2] ?? identity[3]);
          if (!validId(existing)) fail('invalid_identity');
          existing = existing.toLowerCase();
        }
      }
    }
  }
  if (knownIdentity !== null && existing !== knownIdentity.toLowerCase()) fail('identity_removed_or_changed');
  if (existing !== null) return { bytes, identity: existing, changed: false, insertion: null };
  const identity = newId.toLowerCase();
  const inserted = Buffer.from(hasFrontmatter ? `loklm_id: ${identity}${newline}` : `---${newline}loklm_id: ${identity}${newline}---${newline}`, 'ascii');
  if (hasFrontmatter && headerBytes + inserted.length > LIMITS.frontmatter) fail('frontmatter_output_too_large');
  if (bytes.length + inserted.length > LIMITS.bytes) fail('output_too_large');
  return {
    bytes: Buffer.concat([bytes.subarray(0, insertionOffset), inserted, bytes.subarray(insertionOffset)]),
    identity, changed: true, insertion: { offset: insertionOffset, length: inserted.length },
  };
}

function pathValue(path) {
  if (typeof path !== 'string' || Buffer.byteLength(path, 'utf8') > LIMITS.path || !path.endsWith('.md') || /[:\\\0\r\n]/.test(path)) fail('invalid_path');
  if (path.split('/').some(part => !part || part === '.' || part === '..' || part.startsWith('.'))) fail('invalid_path');
  return path;
}
function live(meta, expected) {
  if (!meta || meta.revision !== expected || meta.deleted !== false || !Array.isArray(meta.conflicts)) fail('changed_or_deleted');
  if (meta.conflicts.length) fail('conflicted');
}
function timestamp(value) {
  if (!Number.isSafeInteger(value) || value < 0) fail('invalid_timestamp');
  return value;
}
async function call(operation, code, uncertain = false) {
  try { return await operation(); }
  catch { fail(code, uncertain); } // Never expose provider exception/body/path through diagnostics.
}

/**
 * Inject the existing owner's service, never open a second database.
 * readRevision/readHead/knownIdentity/identityOwner are integration ports, not claimed upstream APIs.
 * storeWithLiveBaseRevision is the upstream service method; pass normal target checks (false).
 */
export async function enrollNote(request, service, options = {}) {
  if (options.enabled !== true) fail('enrollment_disabled');
  const path = pathValue(request?.path);
  const expected = revision(request?.expectedRevision);
  if (typeof request?.expectedSha256 !== 'string' || !/^[0-9a-f]{64}$/.test(request.expectedSha256)) fail('invalid_hash');
  const expectedHash = request.expectedSha256;
  const snapshot = await call(() => service.readRevision(path, expected), 'read_failed');
  live(snapshot, expected);
  const before = bytesCopy(snapshot.bytes);
  if (sha256(before) !== expectedHash) fail('source_hash_changed');
  const known = await call(() => service.knownIdentity(path), 'ownership_read_failed');
  if (known !== null && !validId(known)) fail('invalid_ownership');
  const transformed = enrollBytes(before, (options.uuid ?? randomUUID)(), known, options.headerValidator ?? null);
  const owner = await call(() => service.identityOwner(transformed.identity), 'ownership_read_failed');
  if (owner !== null && owner !== path) fail('duplicate_identity');
  live(await call(() => service.readHead(path), 'head_read_failed'), expected);
  const metadata = {
    version: 1, identity: transformed.identity, originalRevision: expected,
    originalSha256: sha256(before), enrolledSha256: sha256(transformed.bytes),
    originalBytes: before.length, enrolledBytes: transformed.bytes.length, insertion: transformed.insertion,
  };
  if (!transformed.changed) return { ...metadata, outcome: 'already_enrolled', revision: expected };
  const file = {
    name: path.split('/').at(-1), path,
    stat: { type: 'file', size: transformed.bytes.length, ctime: timestamp(snapshot.ctime), mtime: timestamp((options.now ?? Date.now)()) },
    body: new Blob([transformed.bytes], { type: 'text/plain' }), deleted: false,
  };
  const result = await call(() => service.storeWithLiveBaseRevision(file, expected, false), 'write_unconfirmed', true);
  if (result === false) fail('revision_not_written');
  try { revision(result); } catch { fail('write_unconfirmed', true); }
  if (result === expected) fail('write_unconfirmed', true);
  const readback = await call(() => service.readRevision(path, result), 'readback_unconfirmed', true);
  try {
    live(readback, result);
    if (!bytesCopy(readback.bytes).equals(transformed.bytes)) fail('readback_mismatch');
    live(await service.readHead(path), result);
  } catch { fail('readback_unconfirmed', true); }
  return { ...metadata, outcome: 'enrolled', revision: result };
}
