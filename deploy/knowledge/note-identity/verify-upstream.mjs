import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import assert from 'node:assert/strict';
import { sha256 } from './identity.mjs';

// Read only explicitly supplied, already extracted source. No download, module execution or secrets.
const [packageRoot, installedLock] = process.argv.slice(2);
assert.ok(packageRoot && installedLock && process.argv.length === 4, 'usage: node verify-upstream.mjs PACKAGE_ROOT INSTALLED_LOCK');
const contract = JSON.parse(readFileSync(new URL('./upstream-contract.json', import.meta.url), 'utf8'));
function boundedRead(path, bound) {
  assert.ok(statSync(path).size <= bound, 'source exceeds bound');
  return readFileSync(path);
}
const lockBytes = boundedRead(installedLock, 8 * 1024 * 1024);
assert.equal(sha256(lockBytes), contract.installedLockSha256);
const lock = JSON.parse(lockBytes);
const entry = lock.packages[`node_modules/${contract.package}`];
assert.equal(entry.version, contract.packageVersion);
assert.equal(entry.integrity, contract.declaredArchiveIntegrity);
const pkg = JSON.parse(boundedRead(join(packageRoot, 'package.json'), 1024 * 1024));
assert.equal(pkg.version, contract.packageVersion);
assert.equal(pkg.name, contract.package);
for (const [path, expected] of Object.entries(contract.files)) {
  assert.equal(sha256(boundedRead(join(packageRoot, path), 1024 * 1024)), expected, path);
}
console.log(JSON.stringify({ package: pkg.name, version: pkg.version, sourceFilesVerified: Object.keys(contract.files).length, installedLockVerified: true, archiveIntegrityIndependentlyVerified: false, upstreamCodeExecuted: false }));
