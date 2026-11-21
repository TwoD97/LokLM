import test from 'node:test';
import assert from 'node:assert/strict';
import { inventoryIdentities } from './inventory.mjs';
import { createMirrorVerifier } from './mirror.mjs';
import { createOwnerController, bindOwnerLifecycle } from './runtime.mjs';
import { createServiceMapper } from './mapper.mjs';
import { STATE_ID, reviewDigest } from './state.mjs';
import { sha256 } from '../note-identity/identity.mjs';
import { dispatchOwnerControl } from './control.mjs';
import { installSettingsBoundary } from './settings-boundary.mjs';

const AUTH = '8e10560e-ced0-43c6-a2ea-ac39eac5377a';
const UUID = 'eb7c9c53-c3e1-4549-96cf-03f2cb43a99b';
const ROOT = process.platform === 'win32' ? 'C:\\synthetic-owned-vault' : '/synthetic-owned-vault';
const coded = code => error => error?.code === code;
const validator = header => /^loklm_id: ([0-9a-f-]+)$/m.exec(header)?.[1] ?? null;
const identified = text => Buffer.from(`---\nloklm_id: ${UUID}\n---\n${text}\n`);
const clone = value => structuredClone(value);

function fixture() {
  let saved, sequence = 0;
  const docs = new Map(), disk = new Map(), events = [], changes = [];
  const f = { docs, disk, events, settings: { writeDocumentsIfConflicted: false, isConfigured: true }, suspended: false, reflect: true, headAdvance: false };
  const raw = {
    async id() { return 'synthetic-db'; },
    async info() { return { update_seq: sequence }; },
    async allDocs(options) { assert.equal(options.include_docs, false); return { update_seq: sequence, total_rows: docs.size,
      rows: [...docs].map(([id, doc]) => ({ id, key: id, value: { rev: doc._rev } })) }; },
    async get(id) { assert.equal(id, STATE_ID); if (!saved) throw Object.assign(new Error('missing'), { status: 404 }); return clone(saved); },
    async put(value, options) { assert.equal(options, undefined); if (value._rev !== saved?._rev) throw Object.assign(new Error('CAS'), { status: 409 });
      saved = clone(value); saved._rev = `0-${Number(saved._rev?.split('-')[1] ?? 0) + 1}`; events.push(['state', clone(saved)]); return { id: STATE_ID, ok: true, rev: saved._rev }; },
    changes(options) { const result = Promise.resolve({ last_seq: sequence, results: changes.filter(c => c.seq > options.since).slice(0, options.limit) }); result.cancel = () => events.push(['cancel']); return result; },
  };
  function metadata(doc) { const { bytes, ...meta } = doc; return { ...meta, size: bytes.length, ctime: 1, mtime: 2, type: doc.type ?? 'plain', _conflicts: doc._conflicts ?? [] }; }
  const localDatabase = { isReady: true, localDatabase: raw,
    async getRaw(id, options) { const doc = docs.get(id); if (!doc) throw Object.assign(new Error('missing'), { status: 404 }); if (options?.rev && options.rev !== doc._rev) throw Object.assign(new Error('missing rev'), { status: 404 }); return metadata(doc); },
    async getDBEntryMeta(p) { const doc = docs.get(`doc:${p}`); return doc ? metadata(doc) : false; },
  };
  const fileAccess = {
    async checkIsTargetFile(p) { return !p.startsWith('Excluded/'); },
    async fetch(p, rev, wait, skip) { assert.equal(skip, false); const doc = docs.get(`doc:${p}`); assert.equal(rev, doc._rev); return { path: p, name: p.split('/').at(-1), stat: { type: 'file', size: doc.bytes.length, ctime: 1, mtime: 2 }, body: new Blob([doc.bytes]), deleted: false }; },
    async storeWithLiveBaseRevision(file, revision, skip) {
      assert.equal(skip, false); const doc = docs.get(`doc:${file.path}`); if (doc._rev !== revision) return false;
      events.push(['note_write']); doc.bytes = Buffer.from(await file.body.arrayBuffer()); doc._rev = '2-bbbb'; sequence++;
      changes.push({ id: doc._id, seq: sequence, changes: [{ rev: doc._rev }] }); return doc._rev;
    },
  };
  const vaultAccess = {
    async getAbstractFileByPath(p) { return disk.has(p) ? { path: p } : null; },
    isFile(file) { return !!file && disk.has(file.path); }, getPath(file) { return file.path; },
    nativeFileToUXFileInfoStub(file) { return { path: file.path, stat: { type: 'file', size: disk.get(file.path).length, ctime: 1, mtime: 2 } }; },
    async vaultReadBinary(file) { const bytes = disk.get(file.path); return Uint8Array.from(bytes).buffer; },
  };
  const fileHandler = { async dbToStorage(p, info, force) { assert.equal(info, p); assert.equal(force, false); events.push(['reflect', saved?.pending[0]?.status]);
    if (f.reflect) disk.set(p, Buffer.from(docs.get(`doc:${p}`).bytes)); if (f.headAdvance) docs.get(`doc:${p}`)._rev = '3-cccc'; return true; } };
  const services = { database: { localDatabase }, path: { async path2id(p) { return `doc:${p}`; } }, setting: { currentSettings: () => f.settings } };
  services.appLifecycle = { isSuspended() { assert.equal(this, services.appLifecycle); return f.suspended || !f.settings.isConfigured; } };
  const modules = { databaseFileAccess: fileAccess, fileHandler };
  const args = { policy: { enabled: true, authorityId: AUTH, futureArrivals: true }, services, modules, vaultAccess, parseFilePath: p => p, headerValidator: validator, vaultRoot: ROOT };
  const mapper = createServiceMapper({ fileAccess, localDatabase, pathService: services.path, parseFilePath: p => p,
    identityState: { knownIdentity: async () => null, identityOwner: async () => null }, isActive: () => true });
  return Object.assign(f, { raw, mapper, services, args, localDatabase, vaultAccess, fileHandler, state: () => clone(saved),
    add(p, bytes = Buffer.from('# New note\n')) { sequence++; const doc = { _id: `doc:${p}`, _rev: '1-aaaa', path: p, bytes: Buffer.from(bytes) }; docs.set(doc._id, doc); changes.push({ id: doc._id, seq: sequence, changes: [{ rev: doc._rev }] }); return doc; },
    inventory: () => inventoryIdentities({ rawDatabase: raw, mapper, headerValidator: validator, isActive: () => true }),
  });
}
async function initialized(f) {
  const controller = createOwnerController(f.args);
  assert.equal((await controller.resume()).status, 'initialization_required');
  const preview = await controller.preview();
  await controller.initialize({ consentDigest: preview.consentDigest });
  return controller;
}

test('readonly inventory includes historical identities and rejects later copies without writing', async () => {
  const f = fixture(); f.add('History.md', identified('history'));
  const inventory = await f.inventory(); assert.equal(inventory.identityOwner(UUID), 'History.md');
  f.add('Copy.md', identified('copy'));
  await assert.rejects(f.inventory(), coded('duplicate_vault_identity'));
  assert.equal(f.events.length, 0);
});
test('inventory rejects moving snapshots and incomplete views; explicit non-target exclusions remain excluded', async () => {
  for (const mode of ['moving', 'incomplete']) {
    const f = fixture(); f.add('Note.md');
    if (mode === 'moving') f.raw.info = async () => ({ update_seq: 999 });
    if (mode === 'incomplete') { const original = f.raw.allDocs; f.raw.allDocs = async x => ({ ...await original(x), total_rows: 99 }); }
    await assert.rejects(f.inventory()); assert.equal(f.events.length, 0);
  }
  const excluded = fixture(); excluded.add('Excluded/Note.md'); assert.equal((await excluded.inventory()).counts.excluded, 1);
});
test('explicit initialization baseline and selected vault are retained; resume cannot re-adopt history', async () => {
  const f = fixture(); f.add('Old.md'); const c = await initialized(f);
  const baseline = f.state().baseline; await c.tick();
  assert.equal(f.events.some(e => e[0] === 'note_write'), false); await c.close();
  f.add('New.md'); const resumed = createOwnerController(f.args); await resumed.resume(); await resumed.tick();
  assert.deepEqual(f.state().baseline, baseline); assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1);
  assert.equal(f.state().deployment.vaultRoot, ROOT); await resumed.close();
});
test('ordinary new note: intent, write, mirror-pending and binary reflection precede acknowledgement', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md');
  await c.tick();
  const write = f.events.findIndex(e => e[0] === 'note_write');
  assert.equal(f.events[write - 1][1].pending[0].status, 'intent');
  const reflected = f.events.find(e => e[0] === 'reflect'); assert.equal(reflected[1], 'mirror');
  assert.equal(f.state().pending.length, 0); assert.equal(f.state().identities.length, 1);
  assert.deepEqual(f.disk.get('New.md'), f.docs.get('doc:New.md').bytes);
  assert.equal(c.status.replicationVerified, false); await c.close();
});
test('policy skip remains durable mirror pending; restart recovery never repeats reflection/write', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md'); f.reflect = false;
  await c.tick(); assert.equal(f.state().pending[0].status, 'mirror'); await c.close();
  const resumed = createOwnerController(f.args); await resumed.resume(); await resumed.tick();
  assert.equal(f.events.filter(e => e[0] === 'reflect').length, 1);
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1);
  const review = await resumed.review(); f.reflect = true;
  await assert.rejects(resumed.reviewAction({ kind: 'reflect', id: 'doc:New.md', digest: '0'.repeat(64) }), coded('review_changed'));
  await resumed.reviewAction({ kind: 'reflect', id: 'doc:New.md', digest: review.pending[0].digest });
  assert.equal(f.state().pending.length, 0); assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1); await resumed.close();
});
test('unconfirmed mirror does not starve a separate new arrival', async () => {
  const f = fixture(), c = await initialized(f); f.add('One.md'); f.reflect = false; await c.tick();
  f.add('Two.md'); f.reflect = true; await c.tick();
  assert.equal(f.state().pending[0].proposal.path, 'One.md');
  assert.equal(f.state().identities[0].path, 'Two.md'); await c.close();
});
test('changed head after generic reflection cannot be acknowledged', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md'); f.headAdvance = true; await c.tick();
  assert.equal(f.state().pending[0].status, 'mirror'); assert.equal(f.state().identities.length, 0); await c.close();
});
test('unsafe conflict-write setting refuses reflection and retains pending receipt', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md'); f.settings.writeDocumentsIfConflicted = true; await c.tick();
  assert.equal(f.events.some(e => e[0] === 'reflect'), false);
  assert.equal(f.state().pending[0].status, 'mirror'); await c.close();
});
test('binary verifier rejects changed bytes, nonbinary text and later filesystem stat changes', async () => {
  for (const mode of ['bytes', 'text', 'stat']) {
    const f = fixture(), doc = f.add('Note.md', identified('note')); f.disk.set('Note.md', Buffer.from(doc.bytes));
    const receipt = { path: 'Note.md', revision: doc._rev, sha256: sha256(doc.bytes), identity: UUID };
    if (mode === 'bytes') f.disk.set('Note.md', identified('different'));
    if (mode === 'text') f.vaultAccess.vaultReadBinary = async () => doc.bytes.toString();
    if (mode === 'stat') { let n = 0; const get = f.vaultAccess.nativeFileToUXFileInfoStub; f.vaultAccess.nativeFileToUXFileInfoStub = file => { const stub = get(file); stub.stat.mtime = n++; return stub; }; }
    const mirror = createMirrorVerifier({ mapper: f.mapper, fileHandler: f.fileHandler, vaultAccess: f.vaultAccess, settings: () => f.settings, parseFilePath: p => p, headerValidator: validator, isActive: () => true });
    await assert.rejects(mirror(receipt, { reflect: false })); assert.equal(f.events.length, 0);
  }
});
test('duplicate historical UUID prevents new-note mutations, including on resume', async () => {
  const f = fixture(); f.add('Old.md', identified('old')); const c = await initialized(f); f.add('Copy.md', identified('copy')); f.add('New.md');
  await assert.rejects(c.tick(), coded('duplicate_vault_identity')); assert.equal(f.events.some(e => e[0] === 'note_write'), false); await c.close();
  const resumed = createOwnerController(f.args); await assert.rejects(resumed.resume(), coded('duplicate_vault_identity')); await resumed.close();
});
test('changed activation snapshot and wrong vault binding fail closed without automatic initialization', async () => {
  const f = fixture(), c = createOwnerController(f.args); await c.resume(); const preview = await c.preview(); f.add('Later.md');
  await assert.rejects(c.initialize({ consentDigest: preview.consentDigest }), coded('initialization_snapshot_changed'));
  assert.equal(f.state(), undefined); await c.close();
  const actual = await initialized(f); await actual.close();
  const wrong = createOwnerController({ ...f.args, vaultRoot: `${ROOT}-other` });
  await assert.rejects(wrong.resume(), coded('deployment_binding_mismatch')); await wrong.close();
});
test('historical approval requires exact current metadata and its separate digest', async () => {
  const f = fixture(), doc = f.add('Old.md'), c = createOwnerController(f.args); await c.resume();
  const preview = await c.preview(); const proposal = { id: doc._id, path: doc.path, revision: doc._rev, sha256: sha256(doc.bytes) };
  await assert.rejects(c.initialize({ consentDigest: preview.consentDigest, historicalApprovals: [{ ...proposal, sha256: '0'.repeat(64) }], historicalConsentDigest: reviewDigest([proposal]) }), coded('historical_approval_mismatch'));
  const fresh = await c.preview(); await c.initialize({ consentDigest: fresh.consentDigest, historicalApprovals: [proposal], historicalConsentDigest: reviewDigest([proposal]) });
  await c.tick(); assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1); await c.close();
});
test('same owner uniqueness, lifecycle suspension, resume and terminal retirement are explicit', async () => {
  const f = fixture(), c = await initialized(f);
  assert.throws(() => createOwnerController(f.args), coded('duplicate_local_owner'));
  const handlers = {}, lifecycle = Object.fromEntries(['onSuspending', 'onResumed', 'onBeforeUnload', 'onUnload'].map(event => [event, { addHandler(fn) { handlers[event] = fn; return () => delete handlers[event]; } }]));
  const unregister = bindOwnerLifecycle(c, lifecycle); await handlers.onSuspending();
  await assert.rejects(c.tick(), coded('owner_not_active')); await handlers.onResumed();
  await handlers.onBeforeUnload(); await handlers.onUnload(); assert.equal(c.status.status, 'closed');
  unregister(); assert.deepEqual(handlers, {});
});
test('replaced underlying owner is rejected before any subsequent mutation', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md'); f.services.database.localDatabase = { ...f.localDatabase };
  await assert.rejects(c.tick(), coded('owner_not_active')); assert.equal(f.events.some(e => e[0] === 'note_write'), false); await c.close();
});
test('pure operator dispatcher bounds and validates requests before side effects', async () => {
  const f = fixture(), c = createOwnerController(f.args);
  for (const request of ['{', 'x'.repeat(65537), 'null', '{"action":"status","force":true}', '{"action":"__proto__"}', '{"action":"review_action","review":{"kind":"reflect","id":"x","digest":"x","force":true}}']) {
    await assert.rejects(dispatchOwnerControl(c, request));
  }
  const status = await dispatchOwnerControl(c, '{"action":"status"}'); assert.equal(status.status, 'stopped');
  assert.equal(f.events.length, 0); await c.close();
});
test('late lifecycle retirement leaves durable intent and never publishes a false acknowledgement', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md');
  const write = f.args.modules.databaseFileAccess.storeWithLiveBaseRevision;
  let pause;
  f.args.modules.databaseFileAccess.storeWithLiveBaseRevision = async (...args) => {
    const result = await write.apply(f.args.modules.databaseFileAccess, args);
    pause = c.pause(); return result;
  };
  await c.tick(); await pause;
  assert.equal(f.state().identities.length, 0);
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1);
  assert.equal(f.events.some(e => e[0] === 'reflect'), false);
  assert.equal(f.state().pending[0].status, 'uncertain'); await c.close();
});
test('unknown target identity retains bounded path/reason for operator review without note contents', async () => {
  const f = fixture(), c = await initialized(f); f.add('Malformed.md', Buffer.from('---\nunclosed synthetic header'));
  await assert.rejects(c.tick(), coded('inventory_note_requires_review'));
  const review = await c.review(); assert.equal(review.inventory.length, 1); assert.equal(review.inventory[0].path, 'Malformed.md');
  assert.equal(JSON.stringify(review).includes('unclosed synthetic header'), false);
  assert.equal(c.status.inventoryReviewCount, 1); assert.equal(JSON.stringify(c.status).includes('Malformed.md'), false); await c.close();
});
test('mixed vault positively excludes actual-shape newnote/plain attachments while admitting Markdown', async () => {
  const f = fixture();
  const pdf = f.add('Attachments/diagram.pdf', Buffer.from([0, 255, 80, 68, 70])); pdf.type = 'newnote';
  const png = f.add('Attachments/picture.png', Buffer.from([137, 80, 78, 71, 0])); png.type = 'plain';
  f.add('Old.md'); const c = await initialized(f);
  assert.equal(c.status.inventory.excluded, 2); f.add('New.md'); await c.tick();
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1);
  assert.deepEqual(pdf.bytes, Buffer.from([0, 255, 80, 68, 70])); assert.deepEqual(png.bytes, Buffer.from([137, 80, 78, 71, 0]));
  await c.close();
});
test('unsafe/unknown target paths and contradictory exclusion metadata are not treated as attachments', async () => {
  for (const mode of ['unsafe', 'unknown', 'contradictory']) {
    const f = fixture(), doc = f.add('Target.md');
    if (mode === 'unsafe') { doc.path = '../Target.md'; f.args.parseFilePath = p => { if (p.includes('..')) throw new Error('invalid'); return p; }; }
    if (mode === 'unknown') delete doc.path;
    if (mode === 'contradictory') {
      doc.path = 'Attachment.png'; const original = f.localDatabase.getRaw;
      let read = 0; f.localDatabase.getRaw = async (...args) => { const meta = await original(...args); if (++read > 1) meta._id = 'different'; return meta; };
    }
    const c = createOwnerController(f.args); await c.resume(); await assert.rejects(c.preview());
    assert.equal(f.events.some(e => e[0] === 'note_write'), false); await c.close();
  }
});
test('generation barrier retires already queued preview and resume before they can rebind', async () => {
  const f = fixture(), c = createOwnerController(f.args);
  let release, entered; const gate = new Promise(resolve => { release = resolve; }); const started = new Promise(resolve => { entered = resolve; });
  const original = f.raw.allDocs; f.raw.allDocs = async options => { entered(); await gate; return original(options); };
  const running = c.preview(); const observedRunning = assert.rejects(running, coded('owner_retired')); await started;
  const queuedPreview = assert.rejects(c.preview(), coded('owner_lifecycle_changed'));
  const queuedResume = assert.rejects(c.resume(), coded('owner_lifecycle_changed'));
  const pause = c.pause(); release(); await Promise.all([observedRunning, queuedPreview, queuedResume, pause]);
  assert.equal(c.status.status, 'paused'); assert.equal(f.state(), undefined); assert.equal(f.events.length, 0); await c.close();
});
test('settings wrapper drains even if upstream skips late suspension, suppresses intermediate resume and restores this/result', async () => {
  const f = fixture(), c = await initialized(f), marker = {};
  const control = { async applySettings(arg) {
    assert.equal(this, control); assert.equal(arg, marker); assert.equal(c.status.status, 'paused');
    // Models pinned bailFirstFailure: an earlier false skips our onSuspending callback entirely.
    await c.resume(); assert.equal(c.status.status, 'paused');
    await assert.rejects(c.preview(), coded('settings_suspended'));
    return marker;
  } };
  const original = control.applySettings, restore = installSettingsBoundary(control, c);
  assert.equal(await control.applySettings(marker), marker); assert.equal(c.status.status, 'active'); assert.equal(c.status.settingsHolds, 0);
  assert.equal(restore(), true); assert.equal(control.applySettings, original); await c.close();
});
test('upstream settings error is preserved and leaves enrollment paused', async () => {
  const f = fixture(), c = await initialized(f), failure = new Error('synthetic upstream failure');
  const control = { async applySettings() { throw failure; } }; const restore = installSettingsBoundary(control, c);
  await assert.rejects(control.applySettings(), error => error === failure); assert.equal(c.status.settingsFailed, true);
  await c.resume(); assert.equal(c.status.status, 'paused'); await assert.rejects(c.tick(), coded('owner_not_active'));
  restore(); await c.close();
});
test('overlapping settings calls cannot release each other and nested calls remain suspended', async () => {
  const f = fixture(), c = await initialized(f); const releases = [];
  const control = { async applySettings(mode) {
    if (mode === 'nested') { await control.applySettings('inner'); assert.equal(c.status.status, 'paused'); return 'outer'; }
    if (mode === 'inner') return 'inner';
    await new Promise(resolve => releases.push(resolve)); return mode;
  } }; const restore = installSettingsBoundary(control, c);
  const first = control.applySettings('first'), second = control.applySettings('second');
  while (releases.length < 2) await new Promise(resolve => setImmediate(resolve));
  assert.equal(c.status.settingsHolds, 2); releases[0](); assert.equal(await first, 'first');
  assert.equal(c.status.settingsHolds, 1); assert.equal(c.status.status, 'paused'); releases[1](); assert.equal(await second, 'second');
  assert.equal(c.status.status, 'active'); assert.equal(await control.applySettings('nested'), 'outer');
  assert.equal(c.status.status, 'active'); restore(); await c.close();
});
test('unload during original settings call prevents any completion-triggered restart', async () => {
  const f = fixture(), c = await initialized(f); let release, entered;
  const gate = new Promise(resolve => { release = resolve; }), started = new Promise(resolve => { entered = resolve; });
  const control = { async applySettings() { entered(); await gate; return 'finished'; } }; const restore = installSettingsBoundary(control, c);
  const result = control.applySettings(); await started; await c.close(); release();
  assert.equal(await result, 'finished'); assert.equal(c.status.status, 'closed'); assert.equal(c.status.settingsHolds, 0); restore();
});
test('settings wrapper refuses nonwritable/accessor methods and never restores over another owner', () => {
  const host = { holdSettings() {}, releaseSettings() {} };
  const frozen = {}; Object.defineProperty(frozen, 'applySettings', { value() {}, writable: false });
  assert.throws(() => installSettingsBoundary(frozen, host), coded('settings_boundary_unavailable'));
  const getter = { get applySettings() { return () => {}; } }; assert.throws(() => installSettingsBoundary(getter, host), coded('settings_boundary_unavailable'));
  const control = { async applySettings() {} }, restore = installSettingsBoundary(control, host), replacement = () => {};
  control.applySettings = replacement; assert.equal(restore(), false); assert.equal(control.applySettings, replacement);
});
test('concurrent close callers share completion and both await a blocked feed or dispatched write', async () => {
  for (const mode of ['feed', 'write']) {
    const f = fixture(), c = await initialized(f); f.add('New.md');
    let release, entered; const gate = new Promise(resolve => { release = resolve; }), started = new Promise(resolve => { entered = resolve; });
    if (mode === 'feed') {
      f.raw.changes = () => { entered(); const feed = gate.then(() => ({ results: [], last_seq: 1 })); feed.cancel = () => f.events.push(['feed_cancel']); return feed; };
    } else {
      const original = f.args.modules.databaseFileAccess.storeWithLiveBaseRevision;
      f.args.modules.databaseFileAccess.storeWithLiveBaseRevision = async (...args) => { entered(); await gate; return original(...args); };
    }
    const running = c.tick();
    const observed = mode === 'feed' ? assert.rejects(running, coded('queue_retired')) : running;
    await started;
    const first = c.close(), second = c.close(); assert.equal(first, second);
    let closed = false; second.then(() => { closed = true; });
    await new Promise(resolve => setImmediate(resolve)); assert.equal(closed, false);
    release(); await Promise.all([first, second, observed]);
    assert.equal(closed, true); assert.equal(c.status.status, 'closed');
    assert.equal(f.state().identities.length, 0);
    if (mode === 'write') assert.equal(f.state().pending[0].status, 'uncertain');
  }
});
test('terminal private-listener failure drains a pending enrollment and permanently blocks further admission', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md');
  let release, entered; const gate = new Promise(resolve => { release = resolve; }), started = new Promise(resolve => { entered = resolve; });
  const original = f.args.modules.databaseFileAccess.storeWithLiveBaseRevision;
  f.args.modules.databaseFileAccess.storeWithLiveBaseRevision = async (...args) => { entered(); await gate; return original(...args); };
  const running = c.tick(); await started; const failure = c.fail('control_listener_failed');
  let drained = false; failure.then(() => { drained = true; }); await new Promise(resolve => setImmediate(resolve)); assert.equal(drained, false);
  release(); await Promise.all([running, failure]); assert.equal(c.status.externalFailure, 'control_listener_failed');
  await c.resume(); assert.equal(c.status.status, 'paused'); f.add('Next.md'); await assert.rejects(c.tick(), coded('owner_not_active'));
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1); assert.equal(f.state().pending[0].status, 'uncertain'); await c.close();
});
test('normal-return suspended settings do not reopen enrollment and genuine later resume opens once', async () => {
  const f = fixture(), c = await initialized(f);
  const control = { async applySettings() { f.suspended = true; if (f.services.appLifecycle.isSuspended()) return; assert.fail('unreachable resume handlers'); } };
  const restore = installSettingsBoundary(control, c), writes = f.events.length;
  assert.equal(await control.applySettings(), undefined); assert.equal(c.status.status, 'paused');
  assert.equal(c.status.lastError, 'lifecycle_not_ready'); assert.equal(f.events.length, writes);
  await assert.rejects(c.preview(), coded('lifecycle_not_ready')); await assert.rejects(c.tick(), coded('owner_not_active'));
  f.suspended = false;
  let opens = 0; const get = f.raw.get; f.raw.get = async (...args) => { opens++; return get(...args); };
  await c.resume(); await c.resume(); assert.equal(opens, 1); assert.equal(c.status.status, 'active');
  f.add('AfterResume.md'); await c.tick(); assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1);
  restore(); await c.close();
});
test('unconfigured normal-return settings stay paused although explicit suspension flag is false', async () => {
  const f = fixture(), c = await initialized(f), marker = {};
  const control = { async applySettings() { f.settings.isConfigured = false; if (f.services.appLifecycle.isSuspended()) return marker; assert.fail('unreachable'); } };
  const restore = installSettingsBoundary(control, c); assert.equal(await control.applySettings(), marker);
  assert.equal(f.suspended, false); assert.equal(c.status.status, 'paused');
  f.add('Unconfigured.md'); await assert.rejects(c.tick(), coded('owner_not_active')); assert.equal(f.events.some(e => e[0] === 'note_write'), false);
  f.settings.isConfigured = true; await c.resume(); assert.equal(c.status.status, 'active'); restore(); await c.close();
});
test('missing, throwing or nonboolean lifecycle getter cannot resume or create a preview', async () => {
  for (const mode of ['service_missing', 'getter_missing', 'throw', 'nonboolean']) {
    const f = fixture(), c = await initialized(f), writes = f.events.length;
    if (mode === 'service_missing') delete f.services.appLifecycle;
    if (mode === 'getter_missing') delete f.services.appLifecycle.isSuspended;
    if (mode === 'throw') f.services.appLifecycle.isSuspended = () => { throw new Error('synthetic hidden lifecycle detail'); };
    if (mode === 'nonboolean') f.services.appLifecycle.isSuspended = () => 0;
    assert.equal((await c.resume()).status, 'paused'); assert.equal(f.events.length, writes);
    await assert.rejects(c.preview(), coded('lifecycle_not_ready')); await assert.rejects(c.tick(), coded('owner_not_active'));
    assert.equal(JSON.stringify(c.status).includes('synthetic hidden'), false); await c.close();
  }
});
test('unreported suspension invalidates current admission and cannot preserve a paused old queue', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md'); const writes = f.events.length;
  f.suspended = true; // No lifecycle callback was delivered.
  await assert.rejects(c.tick(), coded('owner_not_active')); assert.equal(f.events.length, writes);
  await c.resume(); assert.equal(c.status.status, 'paused');
  f.suspended = false; await c.resume(); await c.tick();
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1); await c.close();
});
test('preview consent cannot initialize after lifecycle suspension, without any state/note write', async () => {
  const f = fixture(), c = createOwnerController(f.args); await c.resume();
  const preview = await c.preview(); f.suspended = true;
  await assert.rejects(c.initialize({ consentDigest: preview.consentDigest }), coded('initialization_snapshot_changed'));
  assert.equal(f.state(), undefined); assert.equal(f.events.length, 0); await c.close();
});
test('suspension during asynchronous note inspection rejects its result before checkpoint or note commit', async () => {
  const f = fixture(), c = await initialized(f); f.add('New.md'); const writes = f.events.length;
  const fetch = f.args.modules.databaseFileAccess.fetch;
  f.args.modules.databaseFileAccess.fetch = async (...args) => { const result = await fetch(...args); f.suspended = true; return result; };
  await assert.rejects(c.tick(), coded('owner_retired'));
  assert.equal(f.events.length, writes); assert.equal(f.state().pending.length, 0); assert.equal(f.state().checkpoint, 0);
  await c.resume(); assert.equal(c.status.status, 'paused'); await c.close();
});
test('suspension while opening or previewing is observed after the awaited source operation', async () => {
  const f = fixture(), c = await initialized(f); await c.pause();
  const get = f.raw.get; f.raw.get = async (...args) => { const value = await get(...args); f.suspended = true; return value; };
  assert.equal((await c.resume()).status, 'paused'); await c.close();
  for (const method of ['info', 'id']) {
    const empty = fixture(), resumed = await initialized(empty); await resumed.pause();
    const writes = empty.events.length;
    let snapshotRead = false;
    const allDocs = empty.raw.allDocs;
    empty.raw.allDocs = async (...args) => { const value = await allDocs(...args); snapshotRead = true; return value; };
    const original = empty.raw[method];
    empty.raw[method] = async (...args) => { const value = await original(...args); if (snapshotRead) empty.suspended = true; return value; };
    assert.equal((await resumed.resume()).status, 'paused');
    assert.equal(resumed.status.lastError, 'lifecycle_not_ready'); assert.equal(resumed.status.inventory, null);
    assert.equal(empty.events.length, writes); await assert.rejects(resumed.tick(), coded('owner_not_active'));
    await resumed.close();
  }
  const g = fixture(), fresh = createOwnerController(g.args); await fresh.resume();
  const all = g.raw.allDocs; let calls = 0; g.raw.allDocs = async (...args) => { const value = await all(...args); if (++calls === 2) g.suspended = true; return value; };
  await assert.rejects(fresh.preview(), coded('owner_retired')); assert.equal(g.state(), undefined); await fresh.close();
});
test('unsuspended getter is necessary admission evidence, not proof ignored resumed handlers succeeded', async () => {
  const f = fixture(), c = await initialized(f), marker = {}; let first = 0, later = 0;
  const control = { async applySettings() {
    f.suspended = false;
    const handlers = [async () => { first++; return false; }, async () => { later++; return true; }];
    for (const handler of handlers) { if (await handler() === false) break; }
    // Pinned ControlService ignores this aggregate result and returns normally.
    return marker;
  } };
  const restore = installSettingsBoundary(control, c); assert.equal(await control.applySettings(), marker);
  assert.equal(first, 1); assert.equal(later, 0); assert.equal(c.status.status, 'active');
  assert.equal(f.events.some(e => e[0] === 'note_write'), false); restore(); await c.close();
});

test('later historical consent queues only selected exact notes without changing the original baseline', async () => {
  const f = fixture(); f.add('Old.md'); f.add('Untouched.md'); const c = await initialized(f);
  const baseline = f.state().baseline, checkpoint = f.state().checkpoint, writes = f.events.length;
  const review = await dispatchOwnerControl(c, JSON.stringify({ action: 'historical_preview', paths: ['Old.md'] }));
  assert.equal(f.events.length, writes); assert.equal(review.purpose, 'enroll_selected_historical_notes');
  assert.equal(review.proposals.length, 1); assert.equal(review.proposals[0].path, 'Old.md');
  assert.equal(JSON.stringify(review).includes('# New note'), false);
  await assert.rejects(c.approveHistorical({ consentDigest: '0'.repeat(64) }), coded('historical_consent_mismatch'));
  assert.equal(f.events.length, writes);
  await dispatchOwnerControl(c, JSON.stringify({ action: 'historical_approve', consentDigest: review.consentDigest }));
  assert.deepEqual(f.state().baseline, baseline); assert.equal(f.state().checkpoint, checkpoint);
  assert.equal(f.state().pending[0].origin, 'historical'); assert.equal(f.state().pending[0].status, 'queued');
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 0);
  await assert.rejects(c.approveHistorical({ consentDigest: review.consentDigest }), coded('historical_consent_mismatch'));
  await c.tick(); assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1);
  assert.match(f.docs.get('doc:Old.md').bytes.toString(), /loklm_id:/);
  assert.equal(f.docs.get('doc:Untouched.md').bytes.toString(), '# New note\n');
  await assert.rejects(c.previewHistorical({ paths: ['Old.md'] }), coded('historical_note_already_managed'));
  await c.close();
  const reopened = createOwnerController(f.args); await reopened.resume();
  assert.deepEqual(f.state().baseline, baseline); await reopened.tick();
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 1); await reopened.close();
});

test('historical approval rechecks every revision and byte hash before atomically queuing the batch', async () => {
  for (const change of ['revision', 'bytes']) {
    const f = fixture(); f.add('A.md'); f.add('B.md'); const c = await initialized(f);
    const review = await c.previewHistorical({ paths: ['B.md', 'A.md'] }), writes = f.events.length;
    assert.deepEqual(review.proposals.map(p => p.path), ['A.md', 'B.md']);
    if (change === 'revision') f.docs.get('doc:B.md')._rev = '2-bbbb';
    else f.docs.get('doc:B.md').bytes = Buffer.from('# Changed bytes\n');
    await assert.rejects(c.approveHistorical({ consentDigest: review.consentDigest }));
    assert.equal(f.events.length, writes); assert.equal(f.state().pending.length, 0);
    await assert.rejects(c.approveHistorical({ consentDigest: review.consentDigest }), coded('historical_consent_mismatch'));
    await c.close();
  }
});

test('historical selections cannot adopt arrivals, duplicate paths or bypass private control fields', async () => {
  const f = fixture(); f.add('Old.md'); const c = await initialized(f); f.add('New.md');
  const writes = f.events.length;
  for (const paths of [[], Array(17).fill('Old.md'), ['Old.md', 'Old.md'], ['../Old.md'], ['New.md']]) {
    await assert.rejects(c.previewHistorical({ paths }));
  }
  for (const request of [
    { action: 'historical_preview', paths: ['Old.md'], force: true },
    { action: 'historical_approve', consentDigest: '0'.repeat(64), proposals: [] },
  ]) await assert.rejects(dispatchOwnerControl(c, JSON.stringify(request)), coded('invalid_control_request'));
  assert.equal(f.events.length, writes); await c.close();
});

test('pause or suspension retires historical consent, including the final database identity await', async () => {
  const f = fixture(); f.add('Old.md'); const c = await initialized(f);
  const first = await c.previewHistorical({ paths: ['Old.md'] }); await c.pause(); await c.resume();
  await assert.rejects(c.approveHistorical({ consentDigest: first.consentDigest }), coded('historical_consent_mismatch'));
  const next = await c.previewHistorical({ paths: ['Old.md'] }), writes = f.events.length;
  const id = f.raw.id; let calls = 0;
  // Two identity reads bound refresh; the third is the state CAS preflight.
  f.raw.id = async () => { const result = await id(); if (++calls === 3) f.suspended = true; return result; };
  await assert.rejects(c.approveHistorical({ consentDigest: next.consentDigest }), coded('owner_retired'));
  assert.equal(calls, 3); assert.equal(f.events.length, writes); assert.equal(f.state().pending.length, 0);
  await c.close();
});

test('explicit historical enrollment works with future arrivals disabled and never broadens to later edits', async () => {
  const f = fixture(); f.args.policy.futureArrivals = false;
  const old = f.add('Old.md'); const c = await initialized(f);
  old._rev = '2-bbbb'; old.bytes = Buffer.from('# Edited historical note\n');
  const review = await c.previewHistorical({ paths: ['Old.md'] }); assert.equal(review.proposals[0].revision, '2-bbbb');
  const baseline = f.state().baseline, activation = f.state().activationDigest;
  await c.approveHistorical({ consentDigest: review.consentDigest });
  const approved = structuredClone(f.state().pending[0].proposal);
  old._rev = '3-cccc'; old.bytes = Buffer.from('# Later unapproved edit\n'); f.add('Future.md');
  await c.tick();
  assert.equal(f.state().pending[0].status, 'blocked'); assert.deepEqual(f.state().pending[0].proposal, approved);
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 0);
  assert.equal(f.docs.get('doc:Future.md').bytes.toString(), '# New note\n');
  assert.equal(f.state().futureArrivals, false); assert.deepEqual(f.state().baseline, baseline);
  assert.equal(f.state().activationDigest, activation); await c.close();
});

test('historical source changes after final inspection cannot silently adopt latest bytes', async () => {
  const f = fixture(); const a = f.add('A.md'); f.add('B.md'); const c = await initialized(f);
  const review = await c.previewHistorical({ paths: ['A.md', 'B.md'] });
  const id = f.raw.id; let calls = 0;
  f.raw.id = async () => {
    const result = await id();
    // Final state-commit preflight happens after all selected note inspections.
    if (++calls === 3) { a._rev = '2-bbbb'; a.bytes = Buffer.from('# Unapproved revision\n'); }
    return result;
  };
  await c.approveHistorical({ consentDigest: review.consentDigest }); assert.equal(calls, 3);
  assert.deepEqual(f.state().pending[0].proposal, review.proposals[0]);
  await c.tick(); assert.equal(f.state().pending[0].status, 'blocked');
  assert.deepEqual(f.state().pending[0].proposal, review.proposals[0]);
  assert.equal(f.state().pending[1].status, 'queued');
  assert.equal(f.events.filter(e => e[0] === 'note_write').length, 0); await c.close();
});
