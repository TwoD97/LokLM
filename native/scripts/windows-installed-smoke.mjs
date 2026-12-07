import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { mkdir, readFile, stat, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [directory, manifestPath, playwright, output] = process.argv.slice(2).map(p => resolve(p))
const { chromium, expect } = await import(pathToFileURL(playwright))
const manifest = JSON.parse((await readFile(manifestPath, 'utf8')).replace(/^\uFEFF/, ''))
await mkdir(output)
const digest = async path => {
  const sha = createHash('sha256')
  for await (const bytes of createReadStream(path)) sha.update(bytes)
  return sha.digest('hex')
}
for (const row of manifest.files) {
  const file = join(directory, row.path)
  assert.equal((await stat(file)).size, row.bytes, row.path)
  assert.equal(await digest(file), row.sha256, row.path)
}
const runtime = join(directory, 'ocr')
const input = join(output, 'fixture.png')
const request = join(output, 'ocr-request.json')
const response = join(output, 'ocr-response.json')
const node = join(runtime, 'node.exe')
execFileSync(node, ['-e',
  'require("sharp")(Buffer.from(\'<svg width="1000" height="180"><rect width="100%" height="100%" fill="white"/><text x="35" y="115" font-family="Arial" font-size="75">VIOLET LANTERN</text></svg>\')).png().toFile(process.argv[1])',
  input], { cwd: runtime, timeout: 30000 })
await writeFile(request, JSON.stringify({ root: runtime, input, output: response, format: 'image' }))
execFileSync(node, [resolve('native/desktop/src/ocr_worker.cjs'), request],
  { cwd: runtime, timeout: 180000, windowsHide: true })
assert.match(await readFile(response, 'utf8'), /VIOLET LANTERN/i)
const webview = join(output, 'webview')
const guest = join(output, 'profile')
const exe = join(directory, 'loklm-native.exe')
const child = spawn(exe, [], { cwd: directory, windowsHide: true, stdio: 'ignore', env: {
  ...process.env,
  LOKLM_NATIVE_DATA_DIR: guest,
  WEBVIEW2_USER_DATA_FOLDER: webview,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--disable-gpu --remote-debugging-port=0 --remote-debugging-address=127.0.0.1',
} })
let browser
try {
  let port
  const deadline = Date.now() + 45000
  while (!port && Date.now() < deadline) {
    assert.equal(child.exitCode, null, 'Installed application exited before WebView initialization')
    const address = await readFile(join(webview, 'EBWebView', 'DevToolsActivePort'), 'utf8').catch(() => '')
    port = Number(address.split('\n')[0])
    if (!port) await new Promise(resolve => setTimeout(resolve, 100))
  }
  assert(port, 'Installed WebView did not publish its DevTools port')
  browser = await chromium.connectOverCDP('http://127.0.0.1:' + port)
  const page = browser.contexts()[0].pages()[0]
  await expect(page.getByLabel('Display name', { exact: true })).toBeVisible()
  const status = await page.evaluate(() => window.__TAURI__.core.invoke('dispatch', { input: { action: 'status' } }))
  assert.equal(status.registered, false)
  assert.equal(status.unlocked, false)
  await page.screenshot({ path: join(output, 'fresh-profile.png') })
  await page.evaluate(() => window.__TAURI__.core.invoke('dispatch', { input: { action: 'close' } })).catch(() => {})
  await writeFile(join(output, 'installer-smoke.json'), JSON.stringify({
    installedExecutableSha256: await digest(exe),
    sidecarHashesVerified: manifest.files.length,
    ocrFixtureRecognized: true,
    freshProfile: true,
  }, null, 2))
} finally {
  if (child.exitCode === null) child.kill()
  await browser?.close().catch(() => {})
}
