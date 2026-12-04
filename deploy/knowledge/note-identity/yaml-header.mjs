import { readFileSync, lstatSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { EnrollmentError, LIMITS, sha256 } from './identity.mjs';

export const YAML_LIMITS = Object.freeze({ nodes: 1024, depth: 16 });
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
function reject(code) { throw new EnrollmentError(code); }

/** Validate structure only: never stringify/toJS, expand aliases, or change existing bytes. */
export function createYamlHeaderValidator(yaml) {
  return header => {
    if (typeof header !== 'string' || Buffer.byteLength(header, 'utf8') > LIMITS.frontmatter) reject('malformed_frontmatter');
    let doc;
    try {
      doc = yaml.parseDocument(header, { strict: true, uniqueKeys: true, version: '1.2', schema: 'core', resolveKnownTags: false, prettyErrors: false });
    } catch { reject('malformed_frontmatter'); }
    if (doc.errors.length || doc.warnings.length) reject('malformed_frontmatter');
    if (doc.contents === null) return null;
    if (!yaml.isMap(doc.contents)) reject('frontmatter_must_be_mapping');
    const stack = [{ node: doc.contents, depth: 0 }];
    let count = 0;
    while (stack.length) {
      const { node, depth } = stack.pop();
      if (node === null) continue;
      if (++count > YAML_LIMITS.nodes || depth > YAML_LIMITS.depth) reject('frontmatter_complexity_limit');
      if (yaml.isAlias(node) || node.anchor || node.tag) reject('frontmatter_alias_or_tag');
      if (yaml.isMap(node)) {
        const seen = new Set();
        for (const pair of node.items) {
          if (++count > YAML_LIMITS.nodes) reject('frontmatter_complexity_limit');
          if (!yaml.isScalar(pair.key) || typeof pair.key.value !== 'string') reject('frontmatter_key_must_be_string');
          if (pair.key.value === '<<') reject('frontmatter_merge');
          if (seen.has(pair.key.value)) reject('duplicate_frontmatter_key');
          seen.add(pair.key.value);
          stack.push({ node: pair.key, depth: depth + 1 }, { node: pair.value, depth: depth + 1 });
        }
      } else if (yaml.isSeq(node)) {
        for (const item of node.items) stack.push({ node: item, depth: depth + 1 });
      } else if (!yaml.isScalar(node)) reject('unsupported_frontmatter');
    }
    const pair = doc.contents.items.find(item => item.key.value === 'loklm_id');
    if (!pair) return null;
    if (!yaml.isScalar(pair.value) || typeof pair.value.value !== 'string' || !UUID.test(pair.value.value)) reject('invalid_identity');
    // Existing Rust source_id is deliberately unchanged: key must be a literal column-zero
    // loklm_id:, and the UUID line cannot contain an inline comment or YAML escape syntax.
    const start = pair.key.range?.[0];
    if (!Number.isSafeInteger(start)) reject('identity_reader_incompatible');
    const lineStart = header.lastIndexOf('\n', start - 1) + 1;
    const end = header.indexOf('\n', start);
    const line = header.slice(lineStart, end < 0 ? header.length : end).replace(/\r$/, '');
    if (!/^loklm_id:[ \t]*(?:[0-9a-f-]+|'[0-9a-f-]+'|"[0-9a-f-]+")[ \t]*$/i.test(line)) reject('identity_reader_incompatible');
    return pair.value.value.toLowerCase();
  };
}

/** Explicit reviewed package root only; no npm resolution, download, or fallback package. */
export async function loadYamlHeaderValidator(packageRoot) {
  const provenance = JSON.parse(readFileSync(new URL('./yaml-provenance.json', import.meta.url), 'utf8'));
  for (const [path, expected] of Object.entries(provenance.files)) {
    const file = join(packageRoot, path);
    const stat = lstatSync(file);
    if (!stat.isFile() || stat.isSymbolicLink() || stat.size > 1024 * 1024) reject('yaml_package_mismatch');
    if (sha256(readFileSync(file)) !== expected) reject('yaml_package_mismatch');
  }
  const pkg = JSON.parse(readFileSync(join(packageRoot, 'package.json'), 'utf8'));
  if (pkg.name !== 'yaml' || pkg.version !== provenance.packageVersion || pkg.main !== './dist/index.js') reject('yaml_package_mismatch');
  const yaml = await import(pathToFileURL(join(packageRoot, 'dist/index.js')).href);
  return createYamlHeaderValidator(yaml);
}
