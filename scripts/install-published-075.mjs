import { chromium } from '@playwright/test'
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createWriteStream } from 'node:fs'
import { readFile, mkdtemp, copyFile, readdir } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { setTimeout as delay } from 'node:timers/promises'

// Use the original release's own WebView bridge on a GPU-less hosted runner.
// The same Lite install call runs in both published setup binaries.
const begin = `dir => {
  window.installer.install({installDir:dir,createDesktopShortcut:false,
    createStartMenuShortcut:false,enableAutostart:false,tier:'lite',downloadCuda:false,
    enableOllamaConnector:false}).then(()=>window.result='ok',error=>window.result='failed: '+String(error))
}`

async function waitFor(probe, processHandle, seconds = 90) {
  const until = Date.now() + seconds * 1000
  while (Date.now() < until) {
    if (processHandle.exitCode !== null) throw new Error('Published setup or driver exited early')
    const result = await probe()
    if (result) return result
    await delay(500)
  }
  throw new Error('Timed out waiting for the published setup')
}

async function windowsInstall(file, install, sha) {
  // Keep the NSIS bootstrap and WebView2 profile on short local paths,
  // as in the Windows Server 2022 native coexistence test.
  const work = await mkdtemp('C:/lc-')
  const profile = join(work, 'web')
  const bootstrap = join(work, 'LokLM-x64.exe')
  await copyFile(file, bootstrap)
  if (
    createHash('sha256')
      .update(await readFile(bootstrap))
      .digest('hex') !== sha
  )
    throw new Error('Bootstrap copy mismatch')
  const child = spawn(bootstrap, [], {
    cwd: work,
    stdio: 'inherit',
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: profile,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        '--disable-gpu --remote-debugging-address=127.0.0.1 --remote-debugging-port=0',
    },
  })
  let browser
  try {
    const port = await waitFor(
      async () => {
        const contents = await readFile(
          join(profile, 'EBWebView', 'DevToolsActivePort'),
          'utf8',
        ).catch(() => '')
        return Number(contents.split('\n')[0])
      },
      child,
      180,
    ).catch(async (error) => {
      console.error('WebView2 diagnostic', {
        webviewFiles: await readdir(profile).catch(() => []),
        nsisFiles: await readdir(join(process.env.TEMP, 'LokLM-Boot')).catch(() => []),
        wizardFiles: await readdir(join(process.env.TEMP, 'LokLM-Boot', 'app')).catch(() => []),
      })
      throw error
    })
    browser = await chromium.connectOverCDP('http://127.0.0.1:' + port)
    const page = await waitFor(() => browser.contexts().flatMap((c) => c.pages())[0], child)
    await page.waitForFunction('!!window.installer?.install')
    await page.evaluate('(' + begin + ')(' + JSON.stringify(install) + ')')
    return await waitFor(() => page.evaluate('window.result'), child, 1200)
  } finally {
    await browser?.close()
    if (child.exitCode === null) child.kill()
  }
}

async function linuxInstall(root, file, install, config) {
  const extracted = join(root, 'published')
  execFileSync('sh', [file, '--noexec', '--target', extracted], { stdio: 'inherit' })
  const binary = join(extracted, 'installer', 'loklm')
  const driver = spawn('WebKitWebDriver', ['--port=9515'], {
    stdio: 'inherit',
    env: {
      ...process.env,
      XDG_CONFIG_HOME: config,
      TAURI_WEBVIEW_AUTOMATION: 'true',
      WEBKIT_DISABLE_DMABUF_RENDERER: '1',
    },
  })
  const url = 'http://127.0.0.1:9515'
  async function post(path, body) {
    const res = await fetch(url + path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
    const { value } = await res.json()
    if (!res.ok) throw new Error('WebKit driver: ' + value.message)
    return value
  }
  let session
  try {
    await waitFor(
      () =>
        fetch(url + '/status')
          .then((r) => r.ok)
          .catch(() => false),
      driver,
    )
    const info = await post('/session', {
      capabilities: { alwaysMatch: { 'webkitgtk:browserOptions': { binary, args: [] } } },
    })
    session = '/session/' + info.sessionId
    const evaluate = (script, args = []) => post(session + '/execute/sync', { script, args })
    await waitFor(() => evaluate('return !!window.installer?.install'), driver)
    await evaluate('(' + begin + ')(arguments[0])', [install])
    return await waitFor(() => evaluate('return window.result || null'), driver, 1200)
  } finally {
    if (session) await fetch(url + session, { method: 'DELETE' }).catch(() => {})
    driver.kill()
  }
}

export async function installPublished(root, install, config) {
  if (
    process.env.GITHUB_ACTIONS !== 'true' ||
    process.env.RUNNER_ENVIRONMENT !== 'github-hosted' ||
    dirname(resolve(root)) !== resolve(process.env.RUNNER_TEMP) ||
    install !== join(root, 'Test install')
  )
    throw new Error('Requires disposable hosted installation directory')
  const windows = process.platform === 'win32'
  const [name, size, sha] = windows
    ? [
        'LokLM-x64.exe',
        420466312,
        '5ca85422c1acbb3a73d9925799c4cfb9a0c76298320d5f851fccc1217b22a34a',
      ]
    : [
        'LokLM-Setup-linux-x64.run',
        383223315,
        'c478d89f61b9691a8eff3a055affcb9f7a05f9ba9ea7fb826f37a22b213fbd8d',
      ]
  const file = join(root, name)
  const res = await fetch('https://github.com/TwoD97/LokLM/releases/download/v0.7.5/' + name)
  if (!res.ok) throw new Error('Published installer HTTP ' + res.status)
  const hash = createHash('sha256')
  const output = createWriteStream(file, { flags: 'wx' })
  await pipeline(
    res.body,
    async function* (stream) {
      for await (const chunk of stream) {
        hash.update(chunk)
        yield chunk
      }
    },
    output,
  )
  if (output.bytesWritten !== size || hash.digest('hex') !== sha)
    throw new Error('Published installer mismatch')
  console.log('Verified published 0.7.5', name, size, sha)
  const result = windows
    ? await windowsInstall(file, install, sha)
    : await linuxInstall(root, file, install, config)
  if (result !== 'ok') throw new Error(result)
}
