import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createServiceMapper } from './mapper.mjs';
import { OwnerState, previewActivation, STATE_ID, STATE_LIMITS, reviewDigest } from './state.mjs';
import { EnrollmentQueue } from './queue.mjs';
import { sha256, enrollNote } from '../note-identity/identity.mjs';

const AUTH = '8e10560e-ced0-43c6-a2ea-ac39eac5377a';
const ID = 'eb7c9c53-c3e1-4549-96cf-03f2cb43a99b';
const PATH = 'Notes/Ordinary.md';
const digest = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const coded = code => error => error.code === code;
const clone = value => structuredClone(value);
const error404 = () => Object.assign(new Error('missing'), { status: 404 });
function fakeRaw(baseline = []) {
  let saved = null;
  const raw = {
    databaseId: 'physical-db-one', sequence: 5, puts: [], page: { results: [], last_seq: 5 }, failPut: null,
    async id() { return this.databaseId; },
    async allDocs(options) {
      assert.equal(options.include_docs, false); assert.equal(options.update_seq, true);
      return { total_rows: baseline.length, update_seq: this.sequence, rows: baseline.map(row => ({ id: row.id, key: row.id, value: { rev: row.revision } })) };
    },
    async get(id) { assert.equal(id, STATE_ID); if (!saved) throw error404(); return clone(saved); },
    async put(value, options) {
      assert.equal(options, undefined);
      this.puts.push(clone(value));
      if (this.failPut?.(value)) throw Object.assign(new Error('synthetic write failure'), { status: 409 });
      if (value._rev !== saved?._rev) throw Object.assign(new Error('conflict'), { status: 409 });
      saved = clone(value); saved._rev = `0-${Number(saved._rev?.split('-')[1] ?? 0) + 1}`;
      return { ok: true, id: STATE_ID, rev: saved._rev };
    },
    changes(options) {
      this.changeOptions = options;
      const promise = Promise.resolve(clone(this.page));
      promise.cancel = () => { this.cancelled = true; };
      return promise;
    },
    corrupt(transform) { saved = transform(clone(saved)); },
  };
  return raw;
}
async function activate(raw, historicalApprovals = [], futureArrivals = true) {
  const preview = await previewActivation(raw, AUTH, futureArrivals);
  return OwnerState.activate(raw, { preview, consentDigest: preview.digest, historicalApprovals, historicalConsentDigest: digest(historicalApprovals), enabled: true });
}

test('historical batches are bounded atomic additions with binding-specific consent and no re-baseline', async () => {
  const selected = Array.from({ length: 65 }, (_, n) => ({ id: `old:${n}`, path: `Old${n}.md`, revision: '2-bbbb', sha256: '1'.repeat(64) }));
  const raw = fakeRaw(selected.map(p => ({ id: p.id, revision: '1-aaaa' }))), state = await activate(raw);
  const baseline = state.snapshot.baseline, checkpoint = state.snapshot.checkpoint;
  await assert.rejects(state.enqueueHistorical(selected.slice(0, 17), 'x', () => true));
  assert.throws(() => state.previewHistorical([selected[0], selected[0]]), coded('duplicate_historical_selection'));
  assert.throws(() => state.previewHistorical([{ ...selected[0], id: 'new:1' }]), coded('not_historical'));
  const review = state.previewHistorical(selected.slice(0, 16));
  await assert.rejects(state.enqueueHistorical(review.proposals, '0'.repeat(64), () => true), coded('historical_consent_mismatch'));
  assert.equal(raw.puts.length, 1);
  for (let offset = 0; offset < 64; offset += 16) {
    const batch = state.previewHistorical(selected.slice(offset, offset + 16));
    await state.enqueueHistorical(batch.proposals, batch.consentDigest, () => true);
  }
  const puts = raw.puts.length;
  await assert.rejects(state.enqueueHistorical([selected[64]], 'x', () => true), coded('owner_state_capacity'));
  assert.equal(raw.puts.length, puts); assert.equal(state.snapshot.pending.length, 64);
  assert.deepEqual(state.snapshot.baseline, baseline); assert.equal(state.snapshot.checkpoint, checkpoint);
  await assert.rejects(state.enqueueHistorical(review.proposals, review.consentDigest, () => true), coded('historical_note_already_managed'));
  await state.close();
  const reopened = await OwnerState.open(raw, { authorityId: AUTH, enabled: true });
  assert.equal(reopened.snapshot.pending.length, 64); assert.deepEqual(reopened.snapshot.baseline, baseline); await reopened.close();
});

test('historical consent cannot cross physical bindings or retry an unconfirmed state write', async () => {
  const p = { id: 'old:1', path: 'Old.md', revision: '1-aaaa', sha256: '1'.repeat(64) };
  async function bound(raw, authority = AUTH, vaultRoot = '/same-vault') {
    const preview = await previewActivation(raw, authority, true);
    return OwnerState.activate(raw, { preview, consentDigest: preview.digest, enabled: true, deployment: { vaultRoot } });
  }
  const raw = fakeRaw([p]), first = await bound(raw), review = first.previewHistorical([p]);
  for (const changed of ['database', 'authority', 'activation', 'vault']) {
    const otherRaw = fakeRaw(changed === 'activation' ? [p, { id: 'other-old', revision: '1-aaaa' }] : [p]);
    if (changed === 'database') otherRaw.databaseId = 'physical-db-two';
    const other = await bound(otherRaw, changed === 'authority' ? ID : AUTH, changed === 'vault' ? '/other-vault' : '/same-vault');
    await assert.rejects(other.enqueueHistorical([p], review.consentDigest, () => true), coded('historical_consent_mismatch'));
    assert.equal(otherRaw.puts.length, 1); await other.close();
  }
  raw.failPut = () => true;
  await assert.rejects(first.enqueueHistorical([p], review.consentDigest, () => true), coded('owner_state_write_unconfirmed'));
  assert.equal(first.diagnostics.faulted, true); assert.equal(first.snapshot.pending.length, 0);
  const attempted = raw.puts.length;
  await assert.rejects(first.enqueueHistorical([p], review.consentDigest, () => true), coded('owner_state_retired'));
  assert.equal(raw.puts.length, attempted); await first.close();
});

test('historical capacity and existing review/retirement guards reject the entire selected batch', async () => {
  const selected = Array.from({ length: 65 }, (_, n) => ({ id: `old:${n}`, path: `Old${n}.md`, revision: '1-aaaa', sha256: '1'.repeat(64) }));
  const raw = fakeRaw(selected), state = await activate(raw);
  for (let offset = 0; offset < 63; offset += 16) {
    const preview = state.previewHistorical(selected.slice(offset, Math.min(63, offset + 16)));
    await state.enqueueHistorical(preview.proposals, preview.consentDigest, () => true);
  }
  const writes = raw.puts.length;
  await assert.rejects(state.enqueueHistorical(selected.slice(63), 'x', () => true), coded('owner_state_capacity'));
  assert.equal(state.snapshot.pending.length, 63); assert.equal(raw.puts.length, writes); await state.close();
  for (const managed of ['reviews', 'retiredOwners']) {
    const otherRaw = fakeRaw(selected.slice(0, 2)), opened = await activate(otherRaw); await opened.close();
    otherRaw.corrupt(value => {
      value[managed].push(managed === 'reviews'
        ? { id: selected[1].id, revision: '1-aaaa', reason: 'operator_dismissed', disposition: 'dismissed' }
        : { ...selected[1], identity: ID });
      return value;
    });
    const reopened = await OwnerState.open(otherRaw, { authorityId: AUTH, enabled: true });
    await assert.rejects(reopened.enqueueHistorical(selected.slice(0, 2), 'x', () => true), coded('historical_note_already_managed'));
    assert.equal(otherRaw.puts.length, 1); assert.equal(reopened.snapshot.pending.length, 0); await reopened.close();
  }
});
function serviceFixture(identityState = { knownIdentity: async () => null, identityOwner: async () => null }) {
  let body = Buffer.from('# Ordinary new note\nSynthetic text.\n');
  let current = '1-aaaa';
  let active = true;
  let deleted = false;
  let conflict = [];
  const calls = [];
  const rawDoc = rev => ({ _id: `doc:${PATH}`, _rev: rev ?? current, path: PATH, type: 'plain', size: body.length, ctime: 10, mtime: 20, deleted, _conflicts: conflict });
  const localDatabase = {
    isReady: true,
    async getRaw(id, options) { calls.push(['getRaw', id, options]); return rawDoc(options?.rev); },
    async getDBEntryMeta(path, options, includeDeleted) { calls.push(['getDBEntryMeta', path, options, includeDeleted]); return rawDoc(current); },
  };
  const fileAccess = {
    target: true,
    async checkIsTargetFile(path) { assert.equal(this, fileAccess); calls.push(['target', path]); return this.target; },
    async fetch(path, rev, wait, skip) {
      assert.equal(this, fileAccess); calls.push(['fetch', path, rev, wait, skip]);
      return { name: 'Ordinary.md', path, stat: { type: 'file', size: body.length, ctime: 10, mtime: 20 }, body: new Blob([body]), deleted };
    },
    async storeWithLiveBaseRevision(file, rev, skip) {
      assert.equal(this, fileAccess); calls.push(['write', file.path, rev, skip]);
      if (current !== rev || deleted) return false;
      body = Buffer.from(await file.body.arrayBuffer()); current = '2-bbbb';
      // Preserve fake source stat consistency after the upstream write.
      rawDoc.mtime = file.stat.mtime;
      return current;
    },
  };
  const pathService = { async path2id(path) { return `doc:${path}`; } };
  const mapper = createServiceMapper({ fileAccess, localDatabase, pathService, parseFilePath: path => path, identityState, isActive: () => active });
  return { mapper, fileAccess, localDatabase, pathService, calls, rawDoc, body: () => body, current: () => current,
    retire() { active = false; }, remove() { deleted = true; }, conflict() { conflict = ['2-cccc']; }, advance() { current = '2-cccc'; },
  };
}
const proposalFor = fixture => ({ id: `doc:${PATH}`, path: PATH, revision: fixture.current(), sha256: sha256(fixture.body()) });
const validator = header => {
  const match = /^loklm_id: ([0-9a-f-]+)$/m.exec(header);
  return match?.[1] ?? null;
};

test('mapper binds real method shape, explicit target/path and exact revision metadata before Blob fetch', async () => {
  const f = serviceFixture();
  const result = await f.mapper.readRevision(PATH, '1-aaaa');
  assert.deepEqual(result.bytes, f.body());
  assert.deepEqual(f.calls.find(c => c[0] === 'fetch'), ['fetch', PATH, '1-aaaa', true, false]);
  assert.equal(f.calls[0][0], 'target');
  assert.deepEqual(f.calls.find(c => c[0] === 'getRaw')[2], { rev: '1-aaaa', conflicts: true });
});

test('denied target, path traversal, renamed raw path, wrong revision/id/type never fetch', async () => {
  for (const mode of ['target', 'path', 'rawpath', 'rev', 'id', 'type']) {
    const f = serviceFixture();
    if (mode === 'target') f.fileAccess.target = false;
    if (!['target', 'path'].includes(mode)) f.localDatabase.getRaw = async () => ({ ...f.rawDoc('1-aaaa'), ...({ rawpath: { path: 'Other.md' }, rev: { _rev: '2-cccc' }, id: { _id: 'wrong' }, type: { type: 'leaf' } }[mode]) });
    await assert.rejects(f.mapper.readRevision(mode === 'path' ? '../secret.md' : PATH, '1-aaaa'));
    assert.equal(f.calls.some(c => c[0] === 'fetch'), false);
  }
});

test('reconstruction size/stat/path/internal mismatch fails closed', async () => {
  for (const mode of ['size', 'path', 'internal', 'type', 'body']) {
    const f = serviceFixture(); const original = f.fileAccess.fetch;
    f.fileAccess.fetch = async (...args) => { const file = await original.apply(f.fileAccess, args); if (mode === 'size') file.stat.size++; if (mode === 'path') file.path = 'Other.md'; if (mode === 'internal') file.isInternal = true; if (mode === 'type') file.stat.type = 'folder'; if (mode === 'body') file.body = 'not Blob'; return file; };
    await assert.rejects(f.mapper.readRevision(PATH, '1-aaaa'));
  }
});

test('owner retirement during read prevents late result publication', async () => {
  const f = serviceFixture();
  f.localDatabase.getRaw = async () => { f.retire(); return f.rawDoc('1-aaaa'); };
  await assert.rejects(f.mapper.readRevision(PATH, '1-aaaa'), coded('owner_retired'));
});

test('hard tombstone fallback only accepts actual deleted metadata and never fetches body', async () => {
  const f = serviceFixture(); f.remove();
  f.localDatabase.getRaw = async () => { throw error404(); };
  assert.equal((await f.mapper.readHead(PATH)).deleted, true);
  assert.deepEqual(f.calls.find(c => c[0] === 'getDBEntryMeta'), ['getDBEntryMeta', PATH, { conflicts: true }, true]);
  const g = serviceFixture(); g.localDatabase.getRaw = async () => { throw error404(); };
  await assert.rejects(g.mapper.readHead(PATH), coded('missing_document'));
});

test('mapper refuses forced-target bypass and changed/conflicted head before write', async () => {
  for (const mode of ['skip', 'changed', 'conflict']) {
    const f = serviceFixture();
    if (mode === 'changed') f.advance(); if (mode === 'conflict') f.conflict();
    const file = await f.fileAccess.fetch(PATH, '1-aaaa', true, false);
    await assert.rejects(f.mapper.storeWithLiveBaseRevision(file, '1-aaaa', mode === 'skip'));
    assert.equal(f.calls.some(c => c[0] === 'write'), false);
  }
});

test('mapper and enrollment primitive execute one actual-shape CAS with exact readback', async () => {
  const f = serviceFixture();
  const result = await enrollNote({ path: PATH, expectedRevision: '1-aaaa', expectedSha256: sha256(f.body()) }, f.mapper, { enabled: true, uuid: () => ID });
  assert.equal(result.outcome, 'enrolled');
  assert.equal(f.calls.filter(c => c[0] === 'write').length, 1);
});

test('activation snapshots metadata only and historical consent binds exact revision/hash', async () => {
  const p = { id: 'doc:Old.md', path: 'Old.md', revision: '1-aaaa', sha256: 'a'.repeat(64) };
  const raw = fakeRaw([{ id: p.id, revision: p.revision }]);
  const preview = await previewActivation(raw, AUTH, true);
  await assert.rejects(OwnerState.activate(raw, { preview, consentDigest: preview.digest, historicalApprovals: [p], enabled: true }), coded('historical_consent_mismatch'));
  assert.equal(raw.puts.length, 0);
  const state = await activate(raw, [p]);
  assert.deepEqual(state.snapshot.pending[0].proposal, p);
  assert.equal(state.snapshot.checkpoint, 5);
  await state.close();
});

test('truncated/moving invalid baseline is refused; consent mismatch writes nothing', async () => {
  const raw = fakeRaw();
  raw.allDocs = async () => ({ rows: [], total_rows: 1, update_seq: 5 });
  await assert.rejects(previewActivation(raw, AUTH, true), coded('baseline_incomplete'));
  const other = fakeRaw(); const preview = await previewActivation(other, AUTH, true);
  await assert.rejects(OwnerState.activate(other, { preview, consentDigest: '0'.repeat(64), enabled: true }), coded('consent_mismatch'));
  assert.equal(other.puts.length, 0);
});

test('restart preserves baseline/checkpoint and mismatched authority/database cannot adopt it', async () => {
  const raw = fakeRaw([{ id: 'old', revision: '1-aaaa' }]); const state = await activate(raw);
  await state.persistPage({ from: 5, through: 8, arrivals: [] }); await state.close();
  const reopened = await OwnerState.open(raw, { authorityId: AUTH, enabled: true });
  assert.equal(reopened.snapshot.checkpoint, 8); assert.equal(reopened.snapshot.baseline.documents[0].id, 'old'); await reopened.close();
  await assert.rejects(OwnerState.open(raw, { authorityId: ID, enabled: true }), coded('owner_binding_mismatch'));
  raw.databaseId = 'physical-db-two';
  await assert.rejects(OwnerState.open(raw, { authorityId: AUTH, enabled: true }), coded('owner_binding_mismatch'));
});

test('corrupt or missing state is never reconstructed on restart; duplicate local owner rejected', async () => {
  const raw = fakeRaw(); await assert.rejects(OwnerState.open(raw, { authorityId: AUTH, enabled: true })); assert.equal(raw.puts.length, 0);
  const state = await activate(raw);
  await assert.rejects(OwnerState.open(raw, { authorityId: AUTH, enabled: true }), coded('duplicate_local_owner'));
  await state.close(); raw.corrupt(s => ({ ...s, body: 'must not be accepted' }));
  const count = raw.puts.length;
  await assert.rejects(OwnerState.open(raw, { authorityId: AUTH, enabled: true }), coded('invalid_owner_state'));
  assert.equal(raw.puts.length, count);
});

test('page admission is atomic with checkpoint; overflow and historical edits cannot be skipped', async () => {
  const raw = fakeRaw([{ id: 'old', revision: '1-aaaa' }]); const state = await activate(raw);
  await assert.rejects(state.persistPage({ from: 5, through: 6, arrivals: [{ id: 'old', path: 'Old.md', revision: '2-bbbb', sha256: 'a'.repeat(64) }] }), coded('arrival_not_authorized'));
  const make = i => ({ id: `new${i}`, path: `New${i}.md`, revision: '1-aaaa', sha256: 'a'.repeat(64) });
  await state.persistPage({ from: 5, through: 6, arrivals: Array.from({ length: 32 }, (_, i) => make(i)) });
  await state.persistPage({ from: 6, through: 7, arrivals: Array.from({ length: 32 }, (_, i) => make(i + 32)) });
  await assert.rejects(state.persistPage({ from: 7, through: 8, arrivals: [make(64)] }), coded('owner_state_capacity'));
  assert.equal(state.snapshot.checkpoint, 7); assert.equal((await raw.get(STATE_ID)).checkpoint, 7);
  await state.close();
});

test('queued future arrival can coalesce edits, but durable intent cannot be replaced', async () => {
  const raw = fakeRaw(); const state = await activate(raw);
  const p = { id: 'new', path: 'New.md', revision: '1-aaaa', sha256: 'a'.repeat(64) };
  await state.persistPage({ from: 5, through: 6, arrivals: [p] });
  await state.persistPage({ from: 6, through: 7, arrivals: [{ ...p, revision: '2-bbbb' }] });
  assert.equal(state.snapshot.pending[0].proposal.revision, '2-bbbb');
  await state.recordIntent('new', { identity: ID, plannedSha256: 'b'.repeat(64) });
  await assert.rejects(state.persistPage({ from: 7, through: 8, arrivals: [{ ...p, revision: '3-cccc' }] }), coded('pending_revision_changed'));
  assert.equal(state.snapshot.checkpoint, 7); await state.close();
});

test('state CAS failure freezes further writes instead of read-latest overwrite', async () => {
  const raw = fakeRaw(); const state = await activate(raw); raw.failPut = () => true;
  await assert.rejects(state.persistPage({ from: 5, through: 6, arrivals: [] }), coded('owner_state_write_unconfirmed'));
  raw.failPut = null;
  await assert.rejects(state.persistPage({ from: 5, through: 6, arrivals: [] }), coded('owner_state_retired'));
  assert.equal((await raw.get(STATE_ID)).checkpoint, 5); await state.close();
});

test('finite change page excludes historical edits and persists new proposals before checkpoint', async () => {
  const raw = fakeRaw([{ id: 'old', revision: '1-aaaa' }]); const state = await activate(raw);
  const f = serviceFixture(state); const p = proposalFor(f);
  raw.page = { last_seq: 7, results: [{ id: 'old', seq: 6, changes: [{ rev: '2-cccc' }] }, { id: p.id, seq: 7, changes: [{ rev: p.revision }] }] };
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator, uuid: () => ID });
  assert.deepEqual(await queue.pumpPage(), { inspected: 2, queued: 1, reviewed: 0, checkpoint: 7 });
  assert.equal(raw.changeOptions.live, false); assert.equal(raw.changeOptions.limit, STATE_LIMITS.page);
  assert.equal(state.snapshot.pending[0].proposal.id, p.id);
  assert.equal(JSON.stringify(await raw.get(STATE_ID)).includes('Synthetic text'), false);
  await queue.close(); await state.close();
});

test('durable intent precedes note write and acknowledgement follows verified bytes', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state); const p = proposalFor(f);
  await state.persistPage({ from: 5, through: 6, arrivals: [p] });
  const write = f.fileAccess.storeWithLiveBaseRevision;
  f.fileAccess.storeWithLiveBaseRevision = async (...args) => { assert.equal((await raw.get(STATE_ID)).pending[0].status, 'intent'); return write.apply(f.fileAccess, args); };
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator, uuid: () => ID });
  assert.equal((await queue.runOne()).outcome, 'enrolled');
  assert.equal(state.snapshot.pending.length, 0); assert.equal(await state.knownIdentity(PATH), ID);
  await queue.close(); await state.close();
});

test('uncertain write recovery reads only and never repeats an already dispatched write', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state); const p = proposalFor(f);
  await state.persistPage({ from: 5, through: 6, arrivals: [p] });
  const write = f.fileAccess.storeWithLiveBaseRevision;
  f.fileAccess.storeWithLiveBaseRevision = async (...args) => { await write.apply(f.fileAccess, args); throw new Error('lost receipt'); };
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator, uuid: () => ID });
  assert.equal((await queue.runOne()).outcome, 'uncertain');
  assert.equal((await queue.recoverOne()).outcome, 'recovered_matching_current_revision');
  assert.equal(f.calls.filter(c => c[0] === 'write').length, 1);
  await queue.close(); await state.close();
});

test('unmatched uncertain intent blocks for review rather than sending mutation', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state); const p = proposalFor(f);
  await state.persistPage({ from: 5, through: 6, arrivals: [p] });
  await state.recordIntent(p.id, { identity: ID, plannedSha256: 'a'.repeat(64) });
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator });
  assert.equal((await queue.recoverOne()).outcome, 'blocked');
  assert.equal(f.calls.some(c => c[0] === 'write'), false);
  await queue.close(); await state.close();
});

test('safe inspected policy exclusions are durable with checkpoint; transient DB errors hold entire page', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state);
  raw.page = { last_seq: 6, results: [{ id: `doc:${PATH}`, seq: 6, changes: [{ rev: '1-aaaa' }] }] };
  f.fileAccess.target = false;
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator });
  assert.equal((await queue.pumpPage()).reviewed, 1);
  assert.equal(state.snapshot.checkpoint, 6); assert.equal(state.snapshot.reviews[0].reason, 'not_target');
  assert.equal(state.diagnostics.reasons.not_target, 1);
  raw.page = { last_seq: 7, results: [{ id: 'newer', seq: 7, changes: [{ rev: '1-aaaa' }] }] };
  f.localDatabase.getRaw = async () => { throw new Error('temporary database failure'); };
  await assert.rejects(queue.pumpPage());
  assert.equal(state.snapshot.checkpoint, 6);
  await queue.close(); await state.close();
});

test('explicit review dismiss frees pending capacity and exact review clear is required', async () => {
  const raw = fakeRaw(); const state = await activate(raw);
  const p = { id: 'new', path: 'New.md', revision: '1-aaaa', sha256: 'a'.repeat(64) };
  await state.persistPage({ from: 5, through: 6, arrivals: [p] }); await state.block('new', 'proposal_not_admitted');
  await assert.rejects(state.dismissPending('new', '0'.repeat(64)), coded('review_changed'));
  await state.dismissPending('new', reviewDigest(state.snapshot.pending[0]));
  assert.equal(state.snapshot.pending.length, 0); assert.equal(state.snapshot.reviews[0].disposition, 'dismissed');
  const row = state.snapshot.reviews[0];
  await assert.rejects(state.clearReview(row.id, row.revision, '0'.repeat(64)), coded('review_changed'));
  await state.clearReview(row.id, row.revision, reviewDigest(row)); assert.equal(state.snapshot.reviews.length, 0);
  await state.close();
});

test('retry requires fresh exact source and separate affirmative proposal consent', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state); const p = proposalFor(f);
  await state.persistPage({ from: 5, through: 6, arrivals: [p] }); await state.recordIntent(p.id, { identity: ID, plannedSha256: 'a'.repeat(64) }); await state.block(p.id, 'write_or_readback_unconfirmed', true);
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator });
  const token = reviewDigest(state.snapshot.pending[0]);
  await assert.rejects(queue.reviewRetry(p.id, token, p, '0'.repeat(64)), coded('retry_consent_mismatch'));
  assert.equal(f.calls.some(c => c[0] === 'write'), false);
  assert.equal((await queue.reviewRetry(p.id, token, p, reviewDigest(p))).outcome, 'explicit_retry_queued');
  assert.equal(state.snapshot.pending[0].status, 'queued'); assert.equal(state.snapshot.pending[0].origin, 'reviewed');
  assert.equal(state.snapshot.reviews[0].disposition, 'retried');
  await queue.close(); await state.close();
});

test('review capacity prevents checkpoint advance and survives restart visibly', async () => {
  const raw = fakeRaw(); const state = await activate(raw);
  let from = 5;
  for (let i = 0; i < STATE_LIMITS.reviews; i += 32) {
    await state.persistPage({ from, through: from + 1, arrivals: [], reviews: Array.from({ length: 32 }, (_, k) => ({ id: `blocked${i + k}`, revision: '1-aaaa', reason: 'not_target', disposition: 'excluded' })) }); from++;
  }
  await assert.rejects(state.persistPage({ from, through: from + 1, arrivals: [], reviews: [{ id: 'overflow', revision: '1-aaaa', reason: 'not_target', disposition: 'excluded' }] }), coded('owner_state_capacity'));
  await state.close(); const reopened = await OwnerState.open(raw, { authorityId: AUTH, enabled: true });
  assert.equal(reopened.snapshot.checkpoint, from); assert.equal(reopened.diagnostics.reviews, STATE_LIMITS.reviews);
  await reopened.close();
});

test('lost acknowledgement leaves durable intent for restart recovery without second note write', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state); const p = proposalFor(f);
  await state.persistPage({ from: 5, through: 6, arrivals: [p] });
  raw.failPut = value => value.identities.length === 1;
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator, uuid: () => ID });
  await assert.rejects(queue.runOne(), coded('owner_state_write_unconfirmed'));
  await queue.close(); await state.close(); raw.failPut = null;
  const reopened = await OwnerState.open(raw, { authorityId: AUTH, enabled: true });
  assert.equal(reopened.snapshot.pending[0].status, 'intent');
  const mapper = createServiceMapper({ fileAccess: f.fileAccess, localDatabase: f.localDatabase, pathService: f.pathService, parseFilePath: path => path, identityState: reopened, isActive: () => true });
  const recovery = new EnrollmentQueue({ rawDatabase: raw, state: reopened, mapper, headerValidator: validator });
  assert.equal((await recovery.recoverOne()).outcome, 'recovered_matching_current_revision');
  assert.equal(f.calls.filter(c => c[0] === 'write').length, 1);
  await recovery.close(); await reopened.close();
});

async function renameFixture() {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state); const p = proposalFor(f);
  await state.persistPage({ from: 5, through: 6, arrivals: [p] });
  const initial = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator, uuid: () => ID });
  await initial.runOne(); await initial.close();
  const newPath = 'Notes/Renamed.md'; const newProposal = { id: `doc:${newPath}`, path: newPath, revision: '1-eeee', sha256: sha256(f.body()) };
  await state.persistPage({ from: 6, through: 7, arrivals: [newProposal] });
  const fixture = { raw, state, f, newPath, newProposal, resurrected: false, missing: false, writes: 0 };
  const mapper = {
    inspectChange: async () => null,
    knownIdentity: path => state.knownIdentity(path), identityOwner: id => state.identityOwner(id),
    readHead: async path => {
      if (path === PATH) { if (fixture.missing) throw error404(); return { revision: fixture.resurrected ? '4-ffff' : '3-dddd', deleted: !fixture.resurrected, conflicts: [] }; }
      assert.equal(path, newPath); return { revision: newProposal.revision, deleted: false, conflicts: [] };
    },
    readRevision: async (path, rev) => { assert.equal(path, newPath); return { revision: rev, deleted: false, conflicts: [], bytes: f.body(), ctime: 10, mtime: 20 }; },
    storeWithLiveBaseRevision: async () => { fixture.writes++; throw new Error('Rename must not write notes'); },
  };
  fixture.queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper, headerValidator: validator, uuid: () => AUTH });
  return fixture;
}

test('rename transfers existing UUID only after positive tombstone and no note rewrite', async () => {
  const f = await renameFixture();
  assert.equal((await f.queue.runOne()).outcome, 'identity_transferred_without_note_write');
  assert.equal(await f.state.identityOwner(ID), f.newPath); assert.equal(f.writes, 0);
  assert.equal(f.state.snapshot.pending.length, 0); assert.equal(f.state.snapshot.retiredOwners[0].path, PATH);
  // A later resurrection is visible even though the old ID would otherwise be historical/known.
  f.raw.page = { last_seq: 8, results: [{ id: `doc:${PATH}`, seq: 8, changes: [{ rev: '4-ffff' }] }] };
  await f.queue.pumpPage(); assert.equal(f.state.diagnostics.reasons.retired_owner_changed, 1);
  await f.queue.close(); await f.state.close();
});

test('missing old path is not a tombstone; concurrent resurrection retains review state', async () => {
  for (const mode of ['missing', 'resurrection']) {
    const f = await renameFixture();
    if (mode === 'missing') f.missing = true;
    else f.raw.failPut = value => { if (value.pending.some(row => row.status === 'transfer')) f.resurrected = true; return false; };
    assert.equal((await f.queue.runOne()).outcome, 'blocked'); assert.equal(f.writes, 0);
    assert.equal(f.state.snapshot.pending[0].status, 'blocked');
    assert.equal(f.state.snapshot.pending[0].reason, mode === 'missing' ? 'rename_transfer_requires_review' : 'rename_resurrection_or_conflict');
    await f.queue.close(); await f.state.close();
  }
});

test('closing a pending finite feed cancels only that handle and cannot advance checkpoint', async () => {
  const raw = fakeRaw(); const state = await activate(raw); const f = serviceFixture(state);
  let cancel;
  raw.changes = () => {
    const promise = new Promise(resolve => { cancel = () => resolve({ results: [], last_seq: 99 }); });
    promise.cancel = () => { raw.cancelled = true; cancel(); }; return promise;
  };
  const queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper: f.mapper, headerValidator: validator });
  const running = queue.pumpPage(); await new Promise(resolve => setImmediate(resolve));
  await queue.close(); await assert.rejects(running, coded('queue_retired'));
  assert.equal(raw.cancelled, true); assert.equal(state.snapshot.checkpoint, 5); await state.close();
});

test('historical UUID inventory is separate from baseline: read-only ownership guard rejects a new copy', async () => {
  const raw = fakeRaw([{ id: 'doc:Historical.md', revision: '1-aaaa' }]); const state = await activate(raw);
  // Baseline metadata deliberately contains no body/UUID and cannot prove whole-vault uniqueness.
  assert.equal(await state.identityOwner(ID), null); assert.equal(state.diagnostics.vaultUniquenessVerified, false);
  const inventory = { knownIdentity: path => state.knownIdentity(path), identityOwner: async id => id === ID ? 'Historical.md' : state.identityOwner(id) };
  const f = serviceFixture(inventory);
  // Construct the newly arriving copied note using the existing source metadata/Blob contract.
  const bytes = Buffer.from(`---\nloklm_id: ${ID}\n---\nHistorical copied body\n`);
  f.localDatabase.getRaw = async (_id, options) => ({ ...f.rawDoc(options?.rev ?? '1-aaaa'), size: bytes.length });
  f.fileAccess.fetch = async path => ({ name: 'Ordinary.md', path, stat: { type: 'file', size: bytes.length, ctime: 10, mtime: 20 }, body: new Blob([bytes]), deleted: false });
  const before = f.calls.filter(c => c[0] === 'write').length;
  await assert.rejects(enrollNote({ path: PATH, expectedRevision: '1-aaaa', expectedSha256: sha256(bytes) }, f.mapper, { enabled: true, uuid: () => AUTH }), coded('duplicate_identity'));
  assert.equal(f.calls.filter(c => c[0] === 'write').length, before);
  await state.close();
});

test('persisted/public identity contract is canonical lowercase and mixed-case duplicates cannot reopen', async () => {
  const raw = fakeRaw(); const state = await activate(raw);
  await assert.rejects(state.identityOwner(ID.toUpperCase()), coded('invalid_identity'));
  await state.close();
  raw.corrupt(saved => ({ ...saved, identities: [
    { id: 'one', path: 'One.md', identity: ID, revision: '1-aaaa', sha256: 'a'.repeat(64) },
    { id: 'two', path: 'Two.md', identity: ID.toUpperCase(), revision: '1-bbbb', sha256: 'b'.repeat(64) },
  ] }));
  await assert.rejects(OwnerState.open(raw, { authorityId: AUTH, enabled: true }), coded('invalid_identity'));
});
