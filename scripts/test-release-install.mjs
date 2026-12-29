import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import {
  createReadStream,
  existsSync,
  mkdirSync,
  readdirSync,
  renameSync,
  writeFileSync,
  unlinkSync,
  chmodSync,
  mkdtempSync,
  readFileSync,
  statSync,
} from 'node:fs'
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
const portable = join(install, 'data', 'workspaces', 'ws-1')
const fixture = join(portable, '.fixture')
let config = join(root, 'config')
let profile = join(config, 'loklm')
const legacyCalled = join(root, 'legacy-called')
const data = join(install, 'data')
const journal = join(root, '.Test install.loklm-update')
function snapshot(folder) {
  return JSON.stringify(
    readdirSync(folder, { recursive: true })
      .sort()
      .map((name) => {
        const file = join(folder, name)
        const stat = statSync(file)
        return stat.isDirectory()
          ? [name]
          : [name, stat.size, createHash('sha256').update(readFileSync(file)).digest('hex')]
      }),
  )
}
let baseline
function checkData() {
  if (baseline && snapshot(data) !== baseline)
    throw new Error('Legacy file names, sizes or SHA-256 changed')
  if (existsSync(legacyCalled)) throw new Error('The old uninstaller was invoked')
}
const uninstall = join(support, windows ? 'Uninstall LokLM.ps1' : 'uninstall.sh')
async function runInstaller(crash = '') {
  served.clear()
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
        LOKLM_TEST_CRASH: crash,
        LOKLM_TEST_PORT: String(server.address().port),
      },
      stdio: 'inherit',
    },
  )
  const [code] = await once(child, 'exit')
  if (crash) {
    const evidence = join(root, 'crashed')
    if (!code || readFileSync(evidence, 'utf8') !== crash)
      throw new Error('Missed crash point ' + crash)
    unlinkSync(evidence)
    return
  }
  checkData()
  if (code !== 0 || served.size !== archives.length)
    throw new Error('Installation did not fetch and install every expected archive')
  const installed = JSON.parse(readFileSync(marker, 'utf8'))
  if (installed.installerVersion !== manifest.version || !existsSync(exe))
    throw new Error('Installer did not activate the new payload')
  if (
    !mac &&
    (readFileSync(fixture, 'utf8') !== 'sentinel' ||
      readFileSync(uninstall, 'utf8').includes('unsafe legacy'))
  )
    throw new Error('Installer lost data or kept the dangerous uninstaller')
}
try {
  if (!mac) {
    mkdirSync(portable, { recursive: true })
    writeFileSync(fixture, 'sentinel')
  }
  await runInstaller()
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
  function openVault(seed = false) {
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
        env: {
          ...process.env,
          LOKLM_PACKAGED_EXE: exe,
          LOKLM_TEST_INSTALLED_LITE: '1',
          LOKLM_HOSTED_PROFILE: profile,
          LOKLM_SEED_PORTABLE: seed ? '1' : '0',
          LOKLM_FIXTURE_IDS: join(root, 'fixture-ids.json'),
        },
      },
    )
    console.log('First start, restart, persistence and shutdown passed for', exe)
  }
  if (mac) openVault()
  else {
    openVault(true)
    baseline = snapshot(data)
    if (!existsSync(join(data, 'loklm.vault'))) throw new Error('Missing encrypted portable vault')
    for (const installerVersion of ['0.7.4', '0.7.5']) {
      config = join(root, installerVersion)
      profile = join(config, 'loklm')
      writeFileSync(marker, JSON.stringify({ ...metadata, installerVersion }))
      writeFileSync(
        uninstall,
        windows
          ? "# unsafe legacy\nNew-Item -Path (Join-Path $PSScriptRoot '../legacy-called') -ItemType File"
          : '#!/bin/sh\n# unsafe legacy\ntouch "$(dirname "$0")/../legacy-called"\n',
      )
      chmodSync(uninstall, 0o755)
      await runInstaller()
      console.log('Upgraded synthetic installation', installerVersion, 'to', manifest.version)
      openVault()
      checkData()
    }
    const current = join(profile, 'data')
    const before = snapshot(current)
    await runInstaller()
    mkdirSync(join(journal, 'previous'))
    renameSync(data, join(journal, 'previous', 'data'))
    writeFileSync(join(journal, 'state'), 'committed')
    await runInstaller()
    console.log('Recovered only portable copy from hidden previous directory')
    for (const point of [
      'prepared',
      'switching',
      'previous',
      'data',
      'models',
      'published',
      'active',
      'committed',
    ]) {
      await runInstaller(point)
      await runInstaller()
      if (snapshot(current) !== before) throw new Error('External profile altered during ' + point)
      console.log('Verified every file after process exit at', point, 'and setup retry')
    }
    openVault()
    checkData()
  }
  function remove(erase) {
    execFileSync(
      windows ? 'powershell.exe' : uninstall,
      windows
        ? [
            '-NoProfile',
            '-ExecutionPolicy',
            'Bypass',
            '-File',
            uninstall,
            ...(erase ? ['-DeleteData'] : []),
          ]
        : erase
          ? ['--delete-data']
          : [],
      {
        env: { ...process.env, APPDATA: config, XDG_CONFIG_HOME: config },
        input: erase ? 'DELETE\n' : '',
        stdio: ['pipe', 'inherit', 'inherit'],
      },
    )
  }
  const savedProfile = mac ? null : snapshot(join(profile, 'data'))
  remove(false)
  if (!mac && (snapshot(join(profile, 'data')) !== savedProfile || snapshot(data) !== baseline))
    throw new Error('Default uninstall altered data')
  for (let n = 0; n < 60 && existsSync(exe); n++) await delay(500)
  if (
    existsSync(exe) ||
    existsSync(join(support, 'models')) ||
    existsSync(marker) ||
    (mac && (existsSync(support) || existsSync(join(install, 'LokLM.app'))))
  )
    throw new Error('Uninstaller left application or model files behind')
  if (!mac) {
    const vault = join(profile, 'data', 'loklm.vault')
    const saved = readFileSync(vault)
    if (!saved.length || readFileSync(fixture, 'utf8') !== 'sentinel')
      throw new Error('Default uninstall lost data')
    await runInstaller()
    if (!saved.equals(readFileSync(vault))) throw new Error('Reinstall changed the profile')
    openVault()
    remove(true)
    if ([exe, fixture, vault].some((file) => existsSync(file)))
      throw new Error('Confirmed removal failed')
  }
  console.log('Uninstall passed')
} finally {
  server.close()
}
