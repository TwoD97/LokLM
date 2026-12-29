import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { createReadStream, existsSync, mkdtempSync, readFileSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { pipeline } from 'node:stream/promises'

if (process.env.GITHUB_ACTIONS !== 'true' || process.env.RUNNER_ENVIRONMENT !== 'github-hosted')
  throw new Error('Installation writes OS settings. Use a disposable GitHub runner.')

const root = mkdtempSync(join(process.env.RUNNER_TEMP, 'loklm-test-'))
const install = join(root, 'Test install')
const mac = process.platform === 'darwin'
const windows = process.platform === 'win32'
const support = mac ? join(homedir(), 'Library', 'Application Support', 'LokLM') : install
const exe = mac
  ? join(install, 'LokLM.app/Contents/MacOS/LokLM')
  : join(install, windows ? 'LokLM.exe' : 'loklm')
const marker = join(support, 'loklm-tier.json')
if (existsSync(marker) || existsSync(join(support, 'models')))
  throw new Error('Expected a fresh runner without installed models')
const manifest = JSON.parse(readFileSync('installer-wizard/payload-manifest.json', 'utf8'))
const platform = { win32: 'win', linux: 'linux', darwin: 'mac' }[process.platform]
const bundle = manifest.platforms[platform + '-' + process.arch]
const archives = Object.values(bundle)
const served = new Set()
const server = createServer(async (req, res) => {
  const entry = archives.find((item) => req.url === '/' + item.filename)
  if (!entry || !entry.sizeBytes) return res.writeHead(404).end()
  res.writeHead(200, { 'Content-Length': entry.sizeBytes })
  try {
    await pipeline(createReadStream('release/' + entry.filename), res)
    served.add(entry.filename)
  } catch (error) {
    console.error(error)
    res.destroy()
  }
})
server.listen(0, '127.0.0.1')
await once(server, 'listening')
try {
  const child = spawn(
    'cargo',
    [
      'test',
      '--manifest-path',
      'installer-wizard/src-tauri/Cargo.toml',
      '--locked',
      'install_release_archives',
      '--',
      '--ignored',
      '--nocapture',
    ],
    {
      env: {
        ...process.env,
        LOKLM_TEST_ROOT: root,
        LOKLM_TEST_PORT: String(server.address().port),
      },
      stdio: 'inherit',
    },
  )
  const [code] = await once(child, 'exit')
  if (code !== 0 || served.size !== archives.length)
    throw new Error('Installation did not fetch and install every expected archive')
} finally {
  server.close()
}

const metadata = JSON.parse(readFileSync(marker, 'utf8'))
const models = JSON.parse(readFileSync('installer-wizard/model-manifest.json', 'utf8'))
if (metadata.tier !== 'lite' || metadata.installerVersion !== manifest.version)
  throw new Error('Incorrect installation marker')
for (const model of [...models.common, ...models.tiers.lite.models]) {
  const file = join(support, 'models', model.filename)
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(file)) hash.update(chunk)
  if (
    statSync(file).size !== model.sizeBytes ||
    hash.digest('hex') !== model.sha256 ||
    !metadata.models.some((m) => m.id === model.id && m.sha256 === model.sha256)
  )
    throw new Error('Installed model differs from manifest: ' + model.filename)
  console.log('Verified installed model', model.filename, model.sizeBytes, model.sha256)
}
console.log('Installed Lite, verified archives', [...served])
// Use the very same packaged-app test on the installed executable, with a fresh vault.
const playwright = resolve('node_modules/@playwright/test/cli.js')
execFileSync(
  process.execPath,
  [
    playwright,
    'test',
    '--config',
    'tests/e2e/playwright.config.ts',
    'tests/e2e/packaged-windows.spec.ts',
    '--retries=0',
    '--reporter=list',
  ],
  {
    stdio: 'inherit',
    env: { ...process.env, LOKLM_PACKAGED_EXE: exe, LOKLM_TEST_INSTALLED_LITE: '1' },
  },
)
console.log('First start, restart, persistence and shutdown passed for', exe)
if (windows) {
  execFileSync(
    'powershell.exe',
    [
      '-NoProfile',
      '-NonInteractive',
      '-ExecutionPolicy',
      'Bypass',
      '-File',
      join(install, 'Uninstall LokLM.ps1'),
    ],
    { stdio: 'inherit' },
  )
} else {
  execFileSync(join(support, 'uninstall.sh'), [], { stdio: 'inherit' })
}
for (let n = 0; n < 60 && existsSync(support); n++) await delay(500)
if (existsSync(exe) || existsSync(support) || (mac && existsSync(join(install, 'LokLM.app'))))
  throw new Error('Uninstaller left application or model files behind')
console.log('Uninstall passed')
