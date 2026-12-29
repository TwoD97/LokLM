// Runs the pinned upstream service implementation. Only its database/storage
// dependencies are injected; this is not a PouchDB, replication or encryption test.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { enrollNote, sha256 } from './identity.mjs';
import { createServiceMapper } from '../note-owner/mapper.mjs';

const root = process.env.LOKLM_NOTE_IDENTITY_COMMONLIB_ROOT;
const lockPath = process.env.LOKLM_NOTE_IDENTITY_INSTALLED_LOCK;
assert.ok(root && lockPath, 'set explicit pinned COMMONLIB_ROOT and INSTALLED_LOCK paths');
const contract = JSON.parse(readFileSync(new URL('./upstream-contract.json', import.meta.url)));
const lockBytes = readFileSync(lockPath);
assert.equal(sha256(lockBytes), contract.installedLockSha256);
const installed = JSON.parse(lockBytes).packages[`node_modules/${contract.package}`];
assert.equal(installed.version, contract.packageVersion);
assert.equal(installed.integrity, contract.declaredArchiveIntegrity);
for (const [file, expected] of Object.entries(contract.files)) {
  assert.equal(sha256(readFileSync(join(root, file))), expected, file);
}
const { ServiceDatabaseFileAccessBase } = await import(pathToFileURL(join(root,
  'dist/serviceModules/ServiceDatabaseFileAccessBase.js')).href);

const PATH = 'Notes/Grüße.md';
const DOC = `doc:${PATH}`;
const UUID = '9918a120-93c2-4927-a08a-648067cd3444';
const ORIGINAL = Buffer.from('\ufeff# Grüße\r\nExact ordinary content.\r\n');
const FIRST = '1-aaaa';
const SECOND = '2-bbbb';

function fixture() {
  let current = FIRST;
  let active = true;
  let target = true;
  const revisions = new Map([[FIRST, {
    _id: DOC, _rev: FIRST, path: PATH, type: 'plain', datatype: 'plain',
    ctime: 10, mtime: 20, size: ORIGINAL.length, data: ORIGINAL.toString('utf8'),
  }]]);
  const calls = [];
  const events = [];
  const writeGate = { before: null, result: null };
  const clone = value => structuredClone(value);
  const database = {
    isReady: true,
    async getRaw(id, options) {
      assert.equal(id, DOC);
      const row = revisions.get(options?.rev ?? current);
      assert.ok(row, 'test double only admits known exact revisions');
      return clone(row);
    },
    async getDBEntryMeta(path, options, includeDeleted) {
      assert.equal(path, PATH);
      assert.equal(includeDeleted, true);
      return this.getRaw(DOC, options);
    },
    async readDBEntryFromMeta(meta, metaOnly, wait, localOnly) {
      assert.equal(metaOnly, false);
      assert.equal(wait, true);
      assert.equal(localOnly, false);
      assert.ok(revisions.has(meta._rev));
      return clone(revisions.get(meta._rev));
    },
    async putDBEntryWithLiveBaseRevision(entry, base, chunksOnly) {
      calls.push({ method: 'live-base', base, chunksOnly, entry });
      await writeGate.before?.();
      if (writeGate.result) return writeGate.result();
      if (base !== current) return false;
      assert.equal(chunksOnly, false);
      assert.equal(entry._id, DOC);
      assert.equal(entry.path, PATH);
      assert.equal(entry.type, 'plain');
      assert.equal(entry.datatype, 'plain');
      assert.ok(entry.data instanceof Blob);
      assert.equal(entry.data.type, 'text/plain');
      const bytes = Buffer.from(await entry.data.arrayBuffer());
      assert.equal(entry.size, bytes.length);
      revisions.set(SECOND, { ...entry, _rev: SECOND, data: bytes.toString('utf8') });
      current = SECOND;
      return { ok: true, id: DOC, rev: SECOND };
    },
    async putDBEntry() { assert.fail('ordinary/force-base route must not be called'); },
    async putDBEntryAsIndependentRoot() { assert.fail('independent-root route must not be called'); },
  };
  const pathService = { async path2id(path) { assert.equal(path, PATH); return DOC; } };
  const fileAccess = new ServiceDatabaseFileAccessBase({
    API: { addLog() {} },
    events: { emitEvent(name) { events.push(name); } },
    vault: { async isTargetFile(path) { assert.equal(path, PATH); return target; } },
    storageAccess: {},
    database: { localDatabase: database },
    path: pathService,
  });
  const mapper = createServiceMapper({
    fileAccess, localDatabase: database, pathService, parseFilePath: path => path,
    identityState: { async knownIdentity() { return null; }, async identityOwner() { return null; } },
    isActive: () => active,
  });
  return {
    mapper, fileAccess, database, calls, events, writeGate, revisions,
    current: () => current,
    retire() { active = false; },
    deny() { target = false; },
    advance() {
      const revision = '2-cccc';
      revisions.set(revision, { ...clone(revisions.get(current)), _rev: revision });
      current = revision;
    },
  };
}
const request = { path: PATH, expectedRevision: FIRST, expectedSha256: sha256(ORIGINAL) };
const options = { enabled: true, uuid: () => UUID, now: () => 30 };

test('real upstream fetch reconstructs exact revision Blob and mapper metadata', async () => {
  const f = fixture();
  const file = await f.fileAccess.fetch(PATH, FIRST, true, false);
  assert.equal(file.name, 'Grüße.md');
  assert.equal(file.path, PATH);
  assert.equal(file.stat.type, 'file');
  assert.equal(file.stat.size, ORIGINAL.length);
  assert.deepEqual(Buffer.from(await file.body.arrayBuffer()), ORIGINAL);
  assert.deepEqual((await f.mapper.readRevision(PATH, FIRST)).bytes, ORIGINAL);
  assert.equal(f.calls.length, 0);
});

test('primitive uses actual live-base service route, exact receipt and readback', async () => {
  const f = fixture();
  const result = await enrollNote(request, f.mapper, options);
  assert.equal(result.outcome, 'enrolled');
  assert.equal(result.revision, SECOND);
  assert.equal(result.identity, UUID);
  assert.equal(f.calls.length, 1);
  assert.equal(f.calls[0].base, FIRST);
  assert.equal(f.calls[0].entry.ctime, 10);
  assert.equal(f.calls[0].entry.mtime, 30);
  const after = (await f.mapper.readRevision(PATH, SECOND)).bytes;
  assert.equal(sha256(after), result.enrolledSha256);
  const offset = result.insertion.offset;
  assert.deepEqual(Buffer.concat([after.subarray(0, offset),
    after.subarray(offset + result.enrolledBytes - result.originalBytes)]), ORIGINAL);
  assert.deepEqual(f.events, ['file-saved']);
  // Upstream's event has no path payload; it does not itself prove reflection.
});

test('actual service preserves refusal on a raced live base without forced rewrite', async () => {
  const f = fixture();
  f.writeGate.before = () => f.advance();
  await assert.rejects(enrollNote(request, f.mapper, options), error =>
    error.code === 'revision_not_written' && error.writeMayHaveSucceeded === false);
  assert.equal(f.current(), '2-cccc');
  assert.equal(f.calls.length, 1);
  assert.equal(f.revisions.has(SECOND), false);
  assert.deepEqual(f.events, []);
});

test('explicit target denial stops before actual upstream write', async () => {
  const f = fixture();
  f.deny();
  await assert.rejects(enrollNote(request, f.mapper, options), error => error.code === 'read_failed');
  assert.equal(f.current(), FIRST);
  assert.equal(f.calls.length, 0);
  assert.deepEqual(f.events, []);
});

test('upstream invalid receipt remains unconfirmed; it never becomes success', async () => {
  const f = fixture();
  f.writeGate.result = () => ({ ok: true, rev: FIRST });
  await assert.rejects(enrollNote(request, f.mapper, options), error =>
    error.code === 'write_unconfirmed' && error.writeMayHaveSucceeded === true);
  assert.equal(f.calls.length, 1);
  assert.equal(f.current(), FIRST);
});

test('retirement after started real service write preserves uncertainty and never resends', async () => {
  const f = fixture();
  f.writeGate.before = () => f.retire();
  await assert.rejects(enrollNote(request, f.mapper, options), error =>
    error.code === 'readback_unconfirmed' && error.writeMayHaveSucceeded === true);
  assert.equal(f.current(), SECOND);
  assert.equal(f.calls.length, 1);
});
