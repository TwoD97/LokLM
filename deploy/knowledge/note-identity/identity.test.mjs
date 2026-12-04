import test from 'node:test';
import assert from 'node:assert/strict';
import { enrollBytes, enrollNote, EnrollmentError, LIMITS, sha256 } from './identity.mjs';

const ID = '8e10560e-ced0-43c6-a2ea-ac39eac5377a';
const OTHER = 'eb7c9c53-c3e1-4549-96cf-03f2cb43a99b';
const PATH = 'Notes/Ordinary note.md';
const options = { enabled: true, uuid: () => ID, now: () => 2000 };
function coded(code, uncertain = false) {
  return error => error instanceof EnrollmentError && error.code === code && error.writeMayHaveSucceeded === uncertain;
}
function fixture(content = '# Ordinary note\nSynthetic body.\n') {
  let current = '1-aaaa';
  let deleted = false;
  let conflicts = [];
  const saved = new Map([[current, Buffer.from(content)]]);
  const calls = [];
  const service = {
    async readRevision(path, rev) {
      calls.push(['read', path, rev]);
      return { revision: rev, bytes: saved.get(rev), deleted, conflicts: [...conflicts], ctime: 1000, mtime: 1500 };
    },
    async readHead(path) { calls.push(['head', path]); return { revision: current, deleted, conflicts: [...conflicts] }; },
    async knownIdentity() { return null; },
    async identityOwner() { return null; },
    async storeWithLiveBaseRevision(file, base, skipCheck) {
      calls.push(['write', file, base, skipCheck]);
      if (base !== current || deleted) return false;
      current = '2-bbbb';
      saved.set(current, Buffer.from(await file.body.arrayBuffer()));
      return current;
    },
  };
  return { service, calls, saved, request: { path: PATH, expectedRevision: current, expectedSha256: sha256(saved.get(current)) },
    advance() { current = '2-cccc'; saved.set(current, Buffer.from('Concurrent edit\n')); },
    delete() { current = '2-dddd'; deleted = true; },
    conflict() { conflicts = ['2-eeee']; },
  };
}

test('plain/BOM/LF/CRLF/Unicode/empty notes recover every original byte after removing insertion', () => {
  const cases = ['', 'plain', '--- explanation\nOrdinary Markdown\n', '...\nOrdinary Markdown\n', '# Header\nBody \t\n', '\ufeff# Header\r\nGrüße 📝\r\n',
    '---\n---\nbody', '---\r\n# note\r\ntitle: "Synthetic: note"\r\n---\r\nBody\r\n',
    "---\ntitle: 'It''s synthetic'\n---", '---\nflag: true\n---\n--- inside body\n'];
  for (const text of cases) {
    const original = Buffer.from(text);
    const frozen = Buffer.from(original);
    const result = enrollBytes(original, ID);
    assert.equal(result.changed, true);
    assert.equal(result.identity, ID);
    const { offset, length } = result.insertion;
    assert.deepEqual(Buffer.concat([result.bytes.subarray(0, offset), result.bytes.subarray(offset + length)]), original);
    assert.deepEqual(original, frozen);
    if (text.startsWith('\ufeff')) assert.deepEqual(result.bytes.subarray(0, 3), original.subarray(0, 3));
    if (text.includes('\r\n')) assert.equal(result.bytes.subarray(offset, offset + length).toString().replaceAll('\r\n', '').includes('\n'), false);
    assert.equal(enrollBytes(result.bytes, OTHER).changed, false);
  }
});

test('valid existing identity and original comments/format remain byte identical', () => {
  for (const id of [ID, `'${ID}'`, `"${ID.toUpperCase()}"`]) {
    const original = Buffer.from(`\ufeff---\r\n# preserve\r\nloklm_id: ${id}\r\ntitle: name\r\n---\r\nBody \t\r\n`);
    const result = enrollBytes(original, OTHER, ID);
    assert.deepEqual(result.bytes, original);
    assert.equal(result.identity, ID);
    assert.equal(result.insertion, null);
  }
});

test('malformed, duplicate, ambiguous or unsupported frontmatter fails without repairing', () => {
  const cases = ['---', '---\ntitle: x\n', '---\n---x\n',
    `---\nloklm_id: ${ID}\nloklm_id: ${ID}\n---\n`, '---\nloklm_id: broken\n---\n',
    `---\n"loklm_id": "${ID}"\n---\n`, `---\n loklm_id: ${ID}\n---\n`,
    '---\ntitle: "unterminated\n---\n', '---\ntags: [one, two]\n---\n',
    '---\ntitle: x\ntitle: y\n---\n', '---\ntext: |\n  loklm_id: text\n---\n'];
  for (const text of cases) assert.throws(() => enrollBytes(Buffer.from(text), ID), EnrollmentError);
});

test('inserted header output stays within byte bound and Rust reader end boundary; excess never writes', async () => {
  const prefix = '---\ntitle: ';
  const suffix = '\n---\n';
  const insertionLength = Buffer.byteLength(`loklm_id: ${ID}\n`);
  const filler = LIMITS.frontmatter - Buffer.byteLength(prefix + suffix) - insertionLength;
  const source = `${prefix}${'a'.repeat(filler)}${suffix}`;
  const exact = enrollBytes(Buffer.from(source), ID);
  assert.equal(exact.bytes.length, LIMITS.frontmatter);
  const readerRest = exact.bytes.subarray(4);
  assert.ok(readerRest.indexOf(Buffer.from('\n---')) < 16384);
  const f = fixture(`${prefix}${'a'.repeat(filler + 1)}${suffix}`);
  await assert.rejects(enrollNote(f.request, f.service, options), coded('frontmatter_output_too_large'));
  assert.equal(f.calls.some(c => c[0] === 'write'), false);
});

test('removed/changed prior identity cannot be reenrolled', () => {
  for (const text of ['plain', `---\nloklm_id: ${OTHER}\n---\nbody`]) {
    assert.throws(() => enrollBytes(Buffer.from(text), ID, ID), coded('identity_removed_or_changed'));
  }
});

test('strict encoding, NUL, repeated BOM, bounds and bare CR are rejected', () => {
  for (const bytes of [Buffer.from([0xff]), Buffer.from('x\0y'), Buffer.from('\ufeff\ufeffbody'), Buffer.from('a\rb'), Buffer.alloc(LIMITS.bytes + 1, 97)]) {
    assert.throws(() => enrollBytes(bytes, ID), EnrollmentError);
  }
  assert.throws(() => enrollBytes(Buffer.alloc(LIMITS.bytes, 97), ID), coded('output_too_large'));
  assert.throws(() => enrollBytes(Buffer.from(`---\ntitle: ${'a'.repeat(LIMITS.frontmatter)}\n---\n`), ID), coded('malformed_frontmatter'));
  const nearLimit = Buffer.from(`---\ntitle: ${'a'.repeat(LIMITS.frontmatter - 30)}\n---\n`);
  assert.throws(() => enrollBytes(nearLimit, ID), coded('frontmatter_output_too_large'));
});

test('complex YAML including already enrolled notes is explicitly unsupported and never rewritten', async () => {
  for (const properties of ['tags: [one, two]', 'tags:\n  - one', 'summary: |\n  text', '<<: *defaults']) {
    const f = fixture(`---\nloklm_id: ${ID}\n${properties}\n---\nBody\n`);
    await assert.rejects(enrollNote(f.request, f.service, options), coded('unsupported_frontmatter'));
    assert.equal(f.calls.some(c => c[0] === 'write'), false);
  }
});

test('ordinary new note uses exact expected revision and verifies committed bytes before success', async () => {
  const f = fixture('\ufeff# Ordinary note\r\nSynthetic body\r\n');
  const result = await enrollNote(f.request, f.service, options);
  assert.equal(result.outcome, 'enrolled');
  assert.equal(result.revision, '2-bbbb');
  const writes = f.calls.filter(c => c[0] === 'write');
  assert.equal(writes.length, 1);
  const [, file, base, skip] = writes[0];
  assert.equal(base, '1-aaaa');
  assert.equal(skip, false);
  assert.equal(file.path, PATH);
  assert.equal(file.name, 'Ordinary note.md');
  assert.deepEqual(file.stat, { type: 'file', ctime: 1000, mtime: 2000, size: result.enrolledBytes });
  assert.equal(result.enrolledSha256, sha256(f.saved.get('2-bbbb')));
  assert.equal(JSON.stringify(result).includes('Synthetic body'), false);
  assert.equal(JSON.stringify(result).includes(PATH), false);
  assert.deepEqual(f.calls.slice(-2).map(c => c[0]), ['read', 'head']);
});

test('disabled enrollment performs no reads or writes', async () => {
  const f = fixture();
  await assert.rejects(enrollNote(f.request, f.service), coded('enrollment_disabled'));
  assert.deepEqual(f.calls, []);
});

test('invalid paths/revision/hash rejected before source read', async () => {
  for (const path of ['../x.md', '/x.md', 'C:/x.md', '.private/x.md', 'x\\y.md', 'a//b.md', 'x.txt', 'a\nx.md', 'a'.repeat(LIMITS.path) + '.md']) {
    const f = fixture();
    await assert.rejects(enrollNote({ ...f.request, path }, f.service, options), coded('invalid_path'));
    assert.deepEqual(f.calls, []);
  }
  for (const update of [{ expectedRevision: 'bad' }, { expectedSha256: 'bad' }]) {
    const f = fixture();
    await assert.rejects(enrollNote({ ...f.request, ...update }, f.service, options), EnrollmentError);
    assert.deepEqual(f.calls, []);
  }
});

test('hash mismatch, preexisting conflict and removed ID never write', async () => {
  for (const mode of ['hash', 'conflict', 'removed', 'duplicate']) {
    const f = fixture();
    if (mode === 'hash') f.request.expectedSha256 = '0'.repeat(64);
    if (mode === 'conflict') f.conflict();
    if (mode === 'removed') f.service.knownIdentity = async () => ID;
    if (mode === 'duplicate') f.service.identityOwner = async () => 'Different note.md';
    await assert.rejects(enrollNote(f.request, f.service, options), EnrollmentError);
    assert.equal(f.calls.some(c => c[0] === 'write'), false);
  }
});

test('edit or tombstone at CAS barrier produces one failed proposal, never retries or resurrects', async () => {
  for (const mode of ['advance', 'delete']) {
    const f = fixture();
    const write = f.service.storeWithLiveBaseRevision;
    f.service.storeWithLiveBaseRevision = async (...args) => { f[mode](); return write(...args); };
    await assert.rejects(enrollNote(f.request, f.service, options), coded('revision_not_written'));
    assert.equal(f.calls.filter(c => c[0] === 'write').length, 1);
    assert.equal(f.saved.has('2-bbbb'), false);
  }
});

test('head changed before CAS writes nothing', async () => {
  const f = fixture();
  f.service.knownIdentity = async () => { f.advance(); return null; };
  await assert.rejects(enrollNote(f.request, f.service, options), coded('changed_or_deleted'));
  assert.equal(f.calls.some(c => c[0] === 'write'), false);
});

test('ambiguous write exceptions redact details and preserve possibly-written outcome', async () => {
  const f = fixture();
  f.service.storeWithLiveBaseRevision = async () => { throw new Error('PRIVATE provider details'); };
  await assert.rejects(enrollNote(f.request, f.service, options), error => coded('write_unconfirmed', true)(error) && !String(error).includes('PRIVATE'));
});

test('invalid write receipt never becomes success', async () => {
  for (const receipt of [true, undefined, 'bad', '1-aaaa']) {
    const f = fixture();
    f.service.storeWithLiveBaseRevision = async () => receipt;
    await assert.rejects(enrollNote(f.request, f.service, options), coded('write_unconfirmed', true));
  }
});

test('readback mismatch, error, conflict or later edit never report successful confirmed enrollment', async () => {
  for (const mode of ['bytes', 'error', 'conflict', 'advance']) {
    const f = fixture();
    const read = f.service.readRevision;
    f.service.readRevision = async (path, rev) => {
      if (rev === '2-bbbb') {
        if (mode === 'error') throw new Error('private');
        if (mode === 'conflict') f.conflict();
        if (mode === 'advance') f.advance();
        const result = await read(path, rev);
        if (mode === 'bytes') result.bytes = Buffer.from('Different bytes');
        return result;
      }
      return read(path, rev);
    };
    await assert.rejects(enrollNote(f.request, f.service, options), coded('readback_unconfirmed', true));
    assert.equal(f.calls.filter(c => c[0] === 'write').length, 1);
  }
});

test('replay after lost acknowledgement observes existing ID without writing a second time', async () => {
  const f = fixture();
  await enrollNote(f.request, f.service, options);
  const result = await enrollNote({ ...f.request, expectedRevision: '2-bbbb', expectedSha256: sha256(f.saved.get('2-bbbb')) }, f.service, { ...options, uuid: () => OTHER });
  assert.equal(result.outcome, 'already_enrolled');
  assert.equal(result.identity, ID);
  assert.equal(f.calls.filter(c => c[0] === 'write').length, 1);
});

test('read errors and invalid timestamps prevent mutation and expose no private details', async () => {
  const f = fixture();
  f.service.readRevision = async () => { throw new Error('private'); };
  await assert.rejects(enrollNote(f.request, f.service, options), coded('read_failed'));
  const g = fixture();
  await assert.rejects(enrollNote(g.request, g.service, { ...options, now: () => Infinity }), coded('invalid_timestamp'));
  assert.equal(g.calls.some(c => c[0] === 'write'), false);
});
