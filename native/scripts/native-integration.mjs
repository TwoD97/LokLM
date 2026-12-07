import assert from 'node:assert/strict'
import { execFile, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { promisify } from 'node:util'

const [binary, artifactDir, playwright] = process.argv.slice(2)
assert(binary && artifactDir && playwright, 'Usage: node native/scripts/native-integration.mjs <exe> <new-output-directory> <@playwright/test/index.mjs>')
const { chromium, expect } = await import(pathToFileURL(resolve(playwright)))
const output = resolve(artifactDir)
await mkdir(output)
const fixture = resolve('native/crates/core/tests/fixtures')
const credentials = JSON.parse(await readFile(join(fixture, 'synthetic-credentials.json'), 'utf8'))
const writing = JSON.parse(await readFile('native/crates/ui/tests/fixtures/writing-dictionary.json', 'utf8')).dictionary
const vault = join(output, 'vault')
const workspace = join(vault, 'workspaces', 'ws-' + credentials.workspaceId)
await mkdir(workspace, { recursive: true })
await copyFile(join(fixture, 'original-v6.vault'), join(vault, 'loklm.vault'))
await copyFile(join(fixture, 'original-meta.db'), join(workspace, 'meta.db'))

const exe = resolve(binary)
const sha256 = createHash('sha256').update(await readFile(exe)).digest('hex')
const errors = [], external = [], phases = []
let child, browser, page
const button = name => page.getByRole('button', { name, exact: true })
const click = name => button(name).click()
const label = name => page.getByLabel(name, { exact: true })
const screenshot = name => page.screenshot({ path: join(output, name + '.png') })
const invoke = input => page.evaluate(input => window.__TAURI__.core.invoke('dispatch', { input }), input)
const pickerReceipts = []

async function pickFile(title, file) {
  const { stdout } = await promisify(execFile)('python', [
    '-B', '-c',
    'import json,sys; import quiz_model_picker as p; pid=int(sys.argv[1]); p.TITLE=sys.argv[2]; print(json.dumps(p.drive(p.Win32(pid),pid,sys.argv[3])))',
    String(child.pid), title, file,
  ], { cwd: resolve('native/scripts'), timeout: 35000, windowsHide: true })
  pickerReceipts.push(JSON.parse(stdout))
}

async function launch(name) {
  const webview = join(output, 'webview-' + name)
  child = spawn(exe, [], {
    stdio: 'ignore', windowsHide: true,
    env: {
      ...process.env,
      LOKLM_NATIVE_DATA_DIR: vault,
      WEBVIEW2_USER_DATA_FOLDER: webview,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--disable-gpu --remote-debugging-port=0 --remote-debugging-address=127.0.0.1',
    },
  })
  let port
  const deadline = Date.now() + 45000
  while (!port && Date.now() < deadline) {
    assert.equal(child.exitCode, null, 'Desktop exited before WebView initialization')
    const address = await readFile(join(webview, 'EBWebView', 'DevToolsActivePort'), 'utf8').catch(() => '')
    port = Number(address.split('\n')[0])
    if (!port) await new Promise(resolve => setTimeout(resolve, 100))
  }
  assert(port, 'WebView did not publish its DevTools port')
  browser = await chromium.connectOverCDP('http://127.0.0.1:' + port)
  page = browser.contexts()[0].pages()[0]
  page.on('pageerror', error => errors.push(error.message))
  page.on('request', request => {
    const url = new URL(request.url())
    if (['http:', 'https:'].includes(url.protocol) && !['tauri.localhost', 'ipc.localhost'].includes(url.hostname)) external.push(url.origin)
  })
  await label('Password').fill(credentials.password)
  await click('Unlock')
  await label('Workspace').selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr').first()).toBeVisible()
}

async function stop() {
  if (!child || child.exitCode !== null) return
  await invoke({ action: 'close' }).catch(() => {})
  const deadline = Date.now() + 10000
  while (child.exitCode === null && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, 100))
  assert.equal(child.exitCode, 0, 'Desktop did not close cleanly')
  await browser.close()
}

async function setLanguage(language) {
  await click('Settings')
  await label('Language').selectOption(language)
  await click('Save settings')
  await expect(page.getByRole('dialog', { name: 'Settings' })).toContainText('Settings saved')
  await page.keyboard.press('Escape')
}

async function checkLayout(width, height) {
  await page.setViewportSize({ width, height })
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
  assert(await page.evaluate(() => document.documentElement.scrollHeight <= innerHeight))
}

let failure
try {
  await launch('first')
  await checkLayout(1200, 800)
  await setLanguage('en')
  await screenshot('library-en-1200')
  const actions = page.getByRole('button', { name: 'Document actions', exact: true }).first()
  await actions.focus()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('menuitem').first()).toBeFocused()
  await screenshot('library-keyboard-focus')
  await page.keyboard.press('Escape')
  await expect(actions).toBeFocused()
  phases.push('original encrypted library and document actions keyboard focus')

  const source = join(output, 'integrated-fixture.md')
  const replacement = join(output, 'replacement-fixture.md')
  const reader = () => page.getByRole('dialog', { name: 'Indexed source reader' })
  const documentActions = () => page.getByRole('row').filter({ has: button('integrated-fixture.md') })
    .getByRole('button', { name: 'Document actions' })
  await writeFile(source, '# Fixture\n\nAmber source revision.')
  await click('Import document')
  await pickFile('Import document', source)
  await click('integrated-fixture.md')
  await expect(reader()).toContainText('Amber source revision.')
  await click('Close source')
  await writeFile(source, '# Fixture\n\nCobalt source revision with more details.')
  await documentActions().click()
  await page.getByRole('menuitem', { name: 'Refresh' }).click()
  await click('integrated-fixture.md')
  await expect(reader()).toContainText('Cobalt source revision')
  await click('Close source')
  await writeFile(replacement, '# Replaced\n\nViolet source after replacement.')
  await documentActions().click()
  await page.getByRole('menuitem', { name: 'Replace file…' }).click()
  await pickFile('Replace document source', replacement)
  await expect(page.getByRole('row').filter({ hasText: 'replacement-fixture.md' })).toBeVisible()
  phases.push('physical Markdown import, refresh, replacement and reader')

  await click('Notes')
  await click('New note')
  await label('Title').fill('Integrated fixture note')
  await label('Content').fill('Note survives desktop restart.')
  await click('Save note')
  await expect(page.getByRole('button', { name: /Integrated fixture note/ })).toBeVisible()
  await click('Todos')
  await label('New task').fill('Integrated fixture task')
  await page.locator('[name=task-due]').fill('2028-02-29')
  await click('Add task')
  await expect(button('Edit task Integrated fixture task')).toBeVisible()
  await click('Calendar')
  await click('Add event')
  await label('Event title').fill('Integrated fixture event')
  await click('Save event')
  await expect(page.locator('.organizer__event').filter({ hasText: 'Integrated fixture event' })).toBeVisible()
  await screenshot('calendar-en-1200')
  phases.push('notes, tasks and calendar saves through real IPC')

  await click('Quiz')
  await expect(button('Quiz')).toHaveAttribute('aria-current', 'page')
  await screenshot('quiz-en-1200')
  await click('Writing')
  await label(writing.en['writing.sourceLabel']).fill('Rewrite this original synthetic sentence.')
  await click(writing.en['writing.rewrite'])
  await expect(page.locator('.writing-view [role=alert]')).toBeVisible()
  await screenshot('writing-en-model-error-1200')
  await click('Translation')
  await page.getByRole('textbox', { name: 'Source text', exact: true })
    .fill('Translate this synthetic sentence.')
  await expect(page.locator('.translation-view__install')).toBeVisible()
  await checkLayout(900, 620)
  await screenshot('translation-en-900')
  phases.push('Quiz navigation and actual model-unavailable Writing and Translation interfaces')

  await setLanguage('de')
  await click('Translation')
  await expect(page.getByRole('heading', { name: 'Übersetzung', exact: true })).toBeVisible()
  await expect(label('Zielsprache')).toHaveValue('de')
  await screenshot('translation-de-900')
  await click('Writing')
  await expect(page.getByRole('heading', { name: writing.de['writing.title'], exact: true })).toBeVisible()
  await expect(page.locator('.writing-view [role=alert]')).toContainText('Lade')
  await screenshot('writing-de-900')
  await stop()

  await launch('restart')
  await click('replacement-fixture.md')
  await expect(reader()).toContainText('Violet source after replacement.')
  await click('Close source')
  await click('Translation')
  await expect(page.getByRole('heading', { name: 'Übersetzung', exact: true })).toBeVisible()
  await click('Writing')
  await expect(label(writing.de['writing.sourceLabel'])).toHaveValue('')
  await setLanguage('en')
  await click('Notes')
  await page.getByRole('button', { name: /Integrated fixture note/ }).click()
  await expect(label('Content')).toHaveValue('Note survives desktop restart.')
  await click('Todos')
  await expect(button('Edit task Integrated fixture task')).toBeVisible()
  const organizer = (await invoke({ action: 'organizer_list' })).organizer
  assert(organizer.events.some(event => event.title === 'Integrated fixture event'))
  phases.push('encrypted locale and organizer persistence after clean restart, ephemeral Writing draft')
  await stop()
  assert.deepEqual(errors, [])
  assert.deepEqual(external, [])
} catch (error) {
  failure = String(error.stack ?? error)
  await screenshot('failure').catch(() => {})
  throw error
} finally {
  if (child?.exitCode === null) {
    await stop().catch(() => child.kill())
  }
  await writeFile(join(output, 'result.json'), JSON.stringify({ sha256, phases, errors, external, pickerReceipts, failure }, null, 2) + '\n')
}
