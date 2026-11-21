/** Synthetic fixture driver; explicit invocation only, never opens a database. */
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import { createHash } from 'node:crypto';

const ROOT = '/fixture-state';
const VAULT = '/vault';
const SOCKET = '/run/loklm-note-owner/control.sock';
const HISTORY = 'Historical untouched.md';
const NOTE = 'Ordinary new note.md';
const historical = Buffer.from('# Historical fixture\nNever approved for enrollment.\n');
const original = Buffer.from('\ufeff---\r\ntags: [fixture, ordinary]\r\nproperties:\r\n  reviewed: false\r\nsummary: |\r\n  Synthetic only.\r\n---\r\n# Grüße\r\nOrdinary creation without an identity.  \r\n');
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const phase = process.argv[2];
const allowed = ['seed', 'disabled', 'initialize', 'create', 'restart', 'peer'];
const report = { phase, checks: [], scope: 'actual external CLI/socket/filesystem only', node: process.version, uv: process.versions.uv };
const deadline = Date.now() + 40000;
function check(condition, label) { assert.ok(condition, label); report.checks.push(label); }
async function absent(file) {
  try { await fs.lstat(file); return false; } catch (error) { if (error.code === 'ENOENT') return true; throw error; }
}
async function regular(file, limit = 65536) {
  const stat = await fs.lstat(file);
  assert.ok(stat.isFile() && !stat.isSymbolicLink() && stat.size <= limit, 'fixture regular bounded file');
  const bytes = await fs.readFile(file); assert.ok(bytes.length <= limit, 'fixture read bound'); return bytes;
}
async function save(name, value) {
  await fs.writeFile(`${ROOT}/${name}.json`, JSON.stringify(value, null, 2) + '\n', { flag: 'wx', mode: 0o600 });
}
async function receipt(name) { return JSON.parse((await regular(`${ROOT}/${name}.json`)).toString('utf8')); }
async function waitFor(operation, label) {
  while (Date.now() < deadline) {
    const result = await operation(); if (result) { report.checks.push(label); return result; }
    await new Promise(resolve => setTimeout(resolve, 250));
  }
  throw new Error(`fixture deadline: ${label}`);
}
let client;
async function request(input, expectError = null) {
  client ??= (await import('/app/note-owner/control-client.mjs')).sendOwnerControl;
  const response = await client(input);
  if (expectError) { assert.equal(response.ok, false); assert.equal(response.error.code, expectError); return response; }
  assert.equal(response.ok, true, `owner refused ${input.action}: ${response.error?.code}`);
  return response.result;
}
async function historyUnchanged() {
  check((await regular(`${VAULT}/${HISTORY}`)).equals(historical), 'historical note remains byte-identical and UUID-free');
}
function inspectEnrolled(bytes) {
  // Independent expectation: insertion immediately after BOM + opening CRLF marker.
  const offset = 3 + Buffer.byteLength('---\r\n');
  assert.ok(bytes.subarray(0, offset).equals(original.subarray(0, offset)), 'BOM/opening bytes unchanged');
  const match = /^loklm_id: ([0-9a-f-]{36})\r\n/.exec(bytes.subarray(offset).toString('utf8'));
  assert.ok(match && uuid.test(match[1]), 'canonical newly generated UUID line');
  const line = Buffer.from(match[0]);
  assert.ok(Buffer.concat([bytes.subarray(0, offset), bytes.subarray(offset + line.length)]).equals(original), 'only one UUID line inserted; every original byte preserved');
  return { identity: match[1], sourceSha256: hash(original), enrolledSha256: hash(bytes), sourceBytes: original.length, enrolledBytes: bytes.length };
}
async function observe(file, kind) {
  if (await absent(file)) return { bytes: null, diagnostic: { kind, reason: 'not_present' } };
  let bytes;
  try { bytes = await regular(file); }
  catch (error) {
    // A watcher may replace a file between lstat and read; other I/O failures stay failures.
    if (error.code === 'ENOENT') return { bytes: null, diagnostic: { kind, reason: 'not_present' } };
    throw error;
  }
  return { bytes, diagnostic: { kind, size: bytes.length, sha256: hash(bytes), reason: 'observed' } };
}
async function main() {
  assert.equal(process.platform, 'linux'); assert.equal(process.getuid(), 1000);
  assert.ok(allowed.includes(phase), 'known explicit fixture phase');
  assert.equal(process.env.LOKLM_NOTE_OWNER_SYNTHETIC_FIXTURE, '1', 'explicit synthetic fixture opt-in');
  for (const dir of [ROOT, VAULT]) { const stat = await fs.lstat(dir); assert.ok(stat.isDirectory() && !stat.isSymbolicLink() && stat.uid === 1000, 'owned synthetic directory'); }
  if (phase === 'seed') {
    check(await absent(SOCKET), 'seed occurs before owner listener exists');
    check((await fs.readdir(VAULT)).length === 0 && (await fs.readdir(ROOT)).length === 0, 'fresh empty fixture mounts required');
    await fs.writeFile(`${VAULT}/${HISTORY}`, historical, { flag: 'wx', mode: 0o600 });
    await save('seed', { version: 1, historicalSha256: hash(historical), sourceSha256: hash(original) });
    report.checks.push('UUID-free historical note created before activation'); return;
  }
  const seed = await receipt('seed');
  assert.equal(seed.version, 1); assert.equal(seed.historicalSha256, hash(historical)); assert.equal(seed.sourceSha256, hash(original));
  if (phase === 'disabled') {
    assert.equal(process.env.LOKLM_NOTE_OWNER_ENABLED, '0');
    check(await absent(SOCKET), 'disabled daemon exposes no owner socket at observation');
    await historyUnchanged();
    check(await absent(`${ROOT}/initialized.json`), 'fixture has not requested initialization'); return;
  }
  if (phase === 'peer') {
    const enrolled = await receipt('enrolled');
    const bytes = await waitFor(async () => {
      const note = await observe(`${VAULT}/${NOTE}`, 'note');
      const history = await observe(`${VAULT}/${HISTORY}`, 'history');
      const noteReady = note.bytes !== null && hash(note.bytes) === enrolled.enrolledSha256;
      const historyReady = history.bytes !== null && history.bytes.equals(historical);
      report.lastObservation = [
        { ...note.diagnostic, reason: noteReady ? 'exact_expected' : note.bytes === null ? 'not_present' : 'bytes_not_expected' },
        { ...history.diagnostic, reason: historyReady ? 'exact_expected' : history.bytes === null ? 'not_present' : 'bytes_not_expected' },
      ];
      return noteReady && historyReady && note.bytes;
    }, 'actual peer vault contains both exact expected files without arrival-order assumptions');
    check(inspectEnrolled(bytes).identity === enrolled.identity, 'peer retains generated identity');
    await historyUnchanged(); return;
  }
  assert.equal(process.env.LOKLM_NOTE_OWNER_ENABLED, '1');
  const status = await request({ action: 'status' });
  if (phase === 'initialize') {
    assert.equal(status.status, 'initialization_required');
    check(await absent(`${VAULT}/${NOTE}`), 'future fixture note absent before baseline');
    const preview = await waitFor(async () => {
      const value = await request({ action: 'preview' });
      assert.equal(value.counts.identities, 0);
      assert.ok(value.counts.documents <= 1 && value.counts.missing <= 1, 'isolated historical fixture inventory only');
      return value.counts.documents === 1 && value.counts.missing === 1 && value;
    }, 'real owning database inventories UUID-free historical note');
    assert.equal(preview.policy, 'newly_arriving_document_ids_after_this_baseline');
    const initialized = await request({ action: 'initialize', consentDigest: preview.consentDigest });
    assert.equal(initialized.status, 'active'); assert.equal(initialized.checkpoint, preview.baselineSequence);
    await save('initialized', { consentDigest: preview.consentDigest, baselineSequence: preview.baselineSequence, checkpoint: initialized.checkpoint });
    report.checks.push('explicit exact-preview consent initializes real owner without historical approvals');
    await historyUnchanged(); return;
  }
  const initialized = await receipt('initialized');
  assert.equal(status.status, 'active');
  if (phase === 'create') {
    assert.ok(await absent(`${ROOT}/enrolled.json`));
    await fs.writeFile(`${VAULT}/${NOTE}`, original, { flag: 'wx', mode: 0o600 });
    report.checks.push('ordinary BOM/CRLF/YAML note created after approved baseline without loklm_id');
    const bytes = await waitFor(async () => {
      const note = await observe(`${VAULT}/${NOTE}`, 'note');
      report.lastObservation = note.diagnostic;
      if (note.bytes === null) return false;
      try { inspectEnrolled(note.bytes); }
      catch (error) {
        if (error.code !== 'ERR_ASSERTION') throw error;
        report.lastObservation.reason = note.bytes.equals(original) ? 'original_not_enrolled' : 'not_complete_expected_enrollment';
        return false;
      }
      report.lastObservation.reason = 'exact_expected_enrollment';
      return note.bytes;
    }, 'real daemon reflects complete exact enrollment bytes to its own vault');
    const enrolled = inspectEnrolled(bytes);
    const settled = await waitFor(async () => {
      const value = await request({ action: 'status' });
      assert.equal(value.status, 'active'); assert.equal(value.faulted, false); assert.equal(value.reviews, 0);
      return value.pending === 0 && value.checkpoint > initialized.checkpoint && value;
    }, 'real owner reports no pending/review work and advanced checkpoint');
    const afterSettled = await regular(`${VAULT}/${NOTE}`);
    check(afterSettled.equals(bytes), 'exact enrollment bytes retained on read after owner settled');
    assert.deepEqual(inspectEnrolled(afterSettled), enrolled);
    await save('enrolled', { ...enrolled, checkpoint: settled.checkpoint });
    report.identity = enrolled.identity; report.enrolledSha256 = enrolled.enrolledSha256;
    await historyUnchanged(); return;
  }
  const enrolled = await receipt('enrolled');
  assert.ok(status.checkpoint >= enrolled.checkpoint, 'restart checkpoint does not regress');
  await request({ action: 'preview' }, 'owner_already_initialized');
  check(inspectEnrolled(await regular(`${VAULT}/${NOTE}`)).identity === enrolled.identity, 'restart keeps exact enrolled note and generated ID');
  await historyUnchanged();
  report.checks.push('restart resumes existing initialization; no new consent or baseline adoption observed');
  report.baselineIdentityDirectlyObserved = false;
}

await main().then(() => {
  report.ok = true; report.databaseReceiptsDirectlyInspected = false;
  report.settingsDrainTested = false; report.uncertainWriteTested = false;
  console.log(JSON.stringify(report));
}, error => {
  // Fixture contains only synthetic inputs, but avoid leaking dependency exceptions/settings.
  console.error(JSON.stringify({ ...report, ok: false, failure: 'actual_owner_fixture_failed', assertion: error?.code === 'ERR_ASSERTION' ? String(error.message).slice(0, 300) : null }));
  process.exitCode = 1;
});
