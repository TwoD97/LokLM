import test from 'node:test';
import assert from 'node:assert/strict';
import { enrollBytes, enrollNote, EnrollmentError, sha256 } from './identity.mjs';
import { loadYamlHeaderValidator, YAML_LIMITS } from './yaml-header.mjs';

// Explicit cache path from the supervised stopped-image extraction, never host package discovery.
assert.ok(process.env.LOKLM_NOTE_IDENTITY_YAML_ROOT, 'Set LOKLM_NOTE_IDENTITY_YAML_ROOT to the verified extracted yaml 2.9.0 package');
const validate = await loadYamlHeaderValidator(process.env.LOKLM_NOTE_IDENTITY_YAML_ROOT);
const ID = '8e10560e-ced0-43c6-a2ea-ac39eac5377a';
const OTHER = 'eb7c9c53-c3e1-4549-96cf-03f2cb43a99b';
const code = expected => error => error instanceof EnrollmentError && error.code === expected;

test('actual pinned parser accepts ordinary Obsidian arrays, nested properties, quoted keys and block strings', () => {
  const headers = [
    'tags: [research, "two words"]\naliases: []\n',
    'tags:\n  - research\n  - draft\n',
    'properties:\n  nested:\n    priority: 2\n    done: false\n',
    '"quoted key": "value: with colon" # kept\n',
    "'single quoted key': 'it''s preserved'\n",
    'summary: |\n  Multi-line text.\n  loklm_id: this is body-like property text\n',
    'summary: >-\n  Folded line one\n  line two\n',
    'list: [{name: one, values: [1, true, null]}, {name: two}]\n',
    '# comments only\n', '',
  ];
  for (const header of headers) {
    for (const newline of ['\n', '\r\n']) {
      const source = Buffer.from(`\ufeff---\n${header}---\n# Note\nBody 📝  \n`.replaceAll('\n', newline));
      const result = enrollBytes(source, ID, null, validate);
      assert.equal(result.changed, true);
      assert.equal(result.identity, ID);
      const { offset, length } = result.insertion;
      assert.deepEqual(Buffer.concat([result.bytes.subarray(0, offset), result.bytes.subarray(offset + length)]), source);
      const replay = enrollBytes(result.bytes, OTHER, ID, validate);
      assert.equal(replay.changed, false);
      assert.deepEqual(replay.bytes, result.bytes);
    }
  }
});

test('existing canonical UUID plus complex unrelated properties is an exact no-op', () => {
  const source = Buffer.from(`---\nloklm_id: '${ID.toUpperCase()}'\ntags: [one, two]\n"nested property":\n  text: |\n    Content remains unchanged.\n---\nBody\n`);
  const result = enrollBytes(source, OTHER, ID, validate);
  assert.equal(result.identity, ID);
  assert.equal(result.changed, false);
  assert.deepEqual(result.bytes, source);
});

test('quoted identity keys and inline-commented IDs remain explicit Rust-reader incompatibilities', () => {
  const headers = [`"loklm_id": ${ID}\n`, `'loklm_id': ${ID}\n`, `loklm_id: ${ID} # comment\n`, `loklm_id : ${ID}\n`, `  loklm_id: ${ID}\n`];
  for (const header of headers) assert.throws(() => enrollBytes(Buffer.from(`---\n${header}---\n`), OTHER, null, validate), code('identity_reader_incompatible'));
});

test('duplicate semantic keys, escaped duplicate identity keys, malformed YAML and multiple docs reject', () => {
  const headers = [
    `loklm_id: ${ID}\n"loklm_id": ${OTHER}\n`,
    `loklm_id: ${ID}\n"loklm\\u005fid": ${OTHER}\n`,
    'tags: [one\n', 'title: "unterminated\n', 'a: 1\na: 2\n',
    'nested: {a: 1, a: 2}\n', '---\na: 1\n---\nb: 2\n',
  ];
  for (const header of headers) assert.throws(() => validate(header), EnrollmentError);
});

test('aliases, anchors, merge keys and custom tags are rejected without expansion', () => {
  for (const header of ['a: &a {x: 1}\nb: *a\n', 'a: &a value\n', 'a: *missing\n', '<<: {x: 1}\n', '"<<": {x: 1}\n', 'a: !custom value\n', 'a: !!str value\n']) {
    assert.throws(() => validate(header), EnrollmentError);
  }
});

test('top-level shape and map keys must be unambiguous string mappings', () => {
  for (const header of ['[one, two]\n', 'plain string\n', '- one\n', '1: number key\n', 'nested: {true: bool key}\n', '? [one, two]\n: complex key\n']) {
    assert.throws(() => validate(header), EnrollmentError);
  }
});

test('identity must be a direct scalar UUID, never nested, array or block masquerade', () => {
  for (const header of [`loklm_id: [${ID}]\n`, 'loklm_id: null\n', 'loklm_id: 42\n', `loklm_id:\n  value: ${ID}\n`, 'loklm_id: invalid\n']) {
    assert.throws(() => validate(header), code('invalid_identity'));
  }
  assert.throws(() => validate(`loklm_id: |-\n  ${ID}\n`), code('identity_reader_incompatible'));
  assert.equal(validate(`nested:\n  loklm_id: ${ID}\n`), null);
});

test('node/depth/header limits fail closed using actual parser', () => {
  assert.throws(() => validate(`tags: [${Array.from({ length: YAML_LIMITS.nodes + 1 }, () => 'x').join(',')}]\n`), code('frontmatter_complexity_limit'));
  assert.throws(() => validate(`nested: ${'['.repeat(YAML_LIMITS.depth + 2)}x${']'.repeat(YAML_LIMITS.depth + 2)}\n`), code('frontmatter_complexity_limit'));
  assert.throws(() => validate(`title: ${'x'.repeat(16384)}\n`), code('malformed_frontmatter'));
});

test('real parser participates in ordinary new-note CAS/readback path without preseeded ID', async () => {
  const path = 'Everyday/Ordinary new note.md';
  const original = Buffer.from('---\ntags: [work, personal]\nsummary: |\n  Synthetic description.\n---\nBody\n');
  let current = '1-aaaa';
  let stored = original;
  let writes = 0;
  const service = {
    readRevision: async (_path, rev) => ({ revision: rev, bytes: stored, deleted: false, conflicts: [], ctime: 1, mtime: 1 }),
    readHead: async () => ({ revision: current, deleted: false, conflicts: [] }),
    knownIdentity: async () => null,
    identityOwner: async () => null,
    storeWithLiveBaseRevision: async (file, base, skip) => {
      assert.equal(base, current); assert.equal(skip, false); assert.equal(file.path, path);
      writes++;
      stored = Buffer.from(await file.body.arrayBuffer());
      current = '2-bbbb';
      return current;
    },
  };
  const result = await enrollNote({ path, expectedRevision: current, expectedSha256: sha256(original) }, service, { enabled: true, headerValidator: validate, uuid: () => ID, now: () => 2 });
  assert.equal(result.outcome, 'enrolled');
  assert.equal(writes, 1);
  assert.equal(validate(stored.toString('utf8').split('---\n')[1]), ID);
});
