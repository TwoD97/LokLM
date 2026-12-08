import assert from 'node:assert/strict'
import { execFile, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { access, copyFile, mkdir, open, readFile, rename, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { freemem } from 'node:os'
import { pathToFileURL } from 'node:url'
import { promisify } from 'node:util'

const [binary, artifactDir, playwright, modelConfig] = process.argv.slice(2)
assert(binary && artifactDir && playwright, 'Usage: node native/scripts/native-integration.mjs <exe> <new-output-directory> <@playwright/test/index.mjs> [cuda-model-config.json]')
const { chromium, expect } = await import(pathToFileURL(resolve(playwright)))
const models = modelConfig ? JSON.parse(await readFile(modelConfig, 'utf8')) : null
const baseline = process.env.LOKLM_INTEGRATION_BASELINE === '1'
const libraryParity = process.env.LOKLM_LIBRARY_PARITY === '1'
const speechFixture = process.env.LOKLM_SPEECH_FIXTURE
const microphoneFixture = process.env.LOKLM_MIC_FIXTURE
const output = resolve(artifactDir)
await mkdir(output)
const fixture = resolve('native/crates/core/tests/fixtures')
const legacyVault = process.env.LOKLM_LEGACY_VAULT
assert(!legacyVault || !baseline, 'The historical baseline did not support copying a v5 vault')
const codebaseVault = process.env.LOKLM_CODEBASE_VAULT
const originalVault = legacyVault || codebaseVault
  ? resolve(legacyVault || codebaseVault)
  : join(fixture, 'original-v6.vault')
const credentials = JSON.parse(await readFile(join(fixture, 'synthetic-credentials.json'), 'utf8'))
let unlockPassword = credentials.password
const writing = JSON.parse(await readFile('native/crates/ui/tests/fixtures/writing-dictionary.json', 'utf8')).dictionary
const vault = join(output, 'vault')
const original = join(output, 'original')
const workspace = join(original, 'workspaces', 'ws-' + credentials.workspaceId)
await mkdir(workspace, { recursive: true })
await copyFile(originalVault, join(original, 'loklm.vault'))
await copyFile(join(fixture, 'original-meta.db'), join(workspace, 'meta.db'))
await writeFile(join(original, 'unrelated-cache'), 'Synthetic browser cache')
if (baseline) {
  const nativeWorkspace = join(vault, 'workspaces', 'ws-' + credentials.workspaceId)
  await mkdir(nativeWorkspace, { recursive: true })
  await copyFile(join(original, 'loklm.vault'), join(vault, 'loklm.vault'))
  await copyFile(join(workspace, 'meta.db'), join(nativeWorkspace, 'meta.db'))
}

const exe = resolve(binary)
const sha256 = createHash('sha256').update(await readFile(exe)).digest('hex')
const errors = [], external = [], phases = []
let child, browser, page
const localizedNames = {
  'Import document': /^Import document$|^Dokument importieren$/,
  'Search documents': /^Search documents$|^Dokumente durchsuchen$/,
  Search: /^Search$|^Suchen$/,
  'Show folder': /^Show folder$|^Ordner anzeigen$/,
  'Organize library': /^Organize library$|^Bibliothek organisieren$/,
  Library: /^Library$|^Bibliothek$/,
  Notes: /^Notes$|^Notizen$/,
  Calendar: /^Calendar$|^Kalender$/,
  Todos: /^Todos$|^Aufgaben$/,
  Writing: /^Writing$|^Schreiben$/,
  Translation: /^Translation$|^Übersetzung$/,
  Transcription: /^Transcription$|^Transkription$/,
  'Save settings': /^Save settings$|^Einstellungen speichern$/,
  Modules: /^Modules$|^Module$/,
  Advanced: /^Advanced$|^Erweitert$/,
  Profile: /^Profile$|^Profil$/,
  Language: /^Language$|^Sprache$/,
  'Default answer language': /^Default answer language$|^Standardsprache für Antworten$/,
  'Start of week': /^Start of week$|^Wochenbeginn$/,
  'Start view': /^Start view$|^Startansicht$/,
}
const settingsDialog = () => page.getByRole('dialog', { name: /^Settings$|^Einstellungen$/ })
const button = name => page.getByRole('button', { name: localizedNames[name] || name, exact: true })
const click = name => button(name).click()
const label = name => page.getByLabel(localizedNames[name] || name, { exact: true })
const screenshot = name => page.screenshot({ path: join(output, name + '.png'), animations: 'disabled' })
const invoke = input => page.evaluate(input => window.__TAURI__.core.invoke('dispatch', { input }), input)
const pickerReceipts = []
const modelReceipts = {}

async function pickFile(title, file) {
  const options = { cwd: resolve('native/scripts'), timeout: 35000, windowsHide: true }
  const python = promisify(execFile)
  try {
    const { stdout } = await python('python', [
      '-B', '-c',
      'import json,sys; import quiz_model_picker as p; pid=int(sys.argv[1]); p.TITLE=sys.argv[2]; print(json.dumps(p.drive(p.Win32(pid),pid,sys.argv[3],saving=p.TITLE in ["Export transcript","Export legacy PGlite archive"])))',
      String(child.pid), title, file,
    ], options)
    pickerReceipts.push(JSON.parse(stdout))
  } catch (error) {
    await python('python', ['-B', '-c',
      'import sys; import quiz_model_picker as p; pid=int(sys.argv[1]); p.TITLE=sys.argv[2]; a=p.Win32(pid); d=p.choose_dialog(a.rows(),pid); d and a.message(d,0x0010)',
      String(child.pid), title,
    ], { ...options, timeout: 4000 }).catch(() => {})
    throw error
  }
}

async function launch(name) {
  const webview = join(output, 'webview-' + name)
  const logs = []
  try {
    if (models) {
      logs.push(await open(join(output, name + '-desktop.stdout.log'), 'wx'))
      logs.push(await open(join(output, name + '-desktop.stderr.log'), 'wx'))
    }
    child = spawn(exe, [], {
      stdio: logs.length ? ['ignore', logs[0].fd, logs[1].fd] : 'ignore',
      windowsHide: true,
      env: {
        ...process.env,
        LOKLM_NATIVE_DATA_DIR: vault,
        WEBVIEW2_USER_DATA_FOLDER: webview,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--disable-gpu --remote-debugging-port=0 --remote-debugging-address=127.0.0.1' +
          (microphoneFixture ? ' --use-fake-ui-for-media-stream --use-fake-device-for-media-stream --use-file-for-fake-audio-capture="' + resolve(microphoneFixture) + '"' : ''),
      },
    })
  } finally {
    await Promise.all(logs.map(handle => handle.close()))
  }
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
  if (process.env.LOKLM_V4_FIXTURE && name === 'first') {
    const source = join(output, 'legacy-input.vault')
    await copyFile(resolve(process.env.LOKLM_V4_FIXTURE), source)
    const sourceBytes = await readFile(source)
    const archive = join(output, 'loklm-v4-pglite.tar')
    await page.getByText('Export v4 data', { exact: true }).click()
    await label('Password').fill('Deliberately incorrect legacy password')
    await click('Export v4 archive')
    await pickFile('Select the original v4 LokLM vault', source)
    await expect(page.getByRole('alert')).toBeVisible()
    await assert.rejects(access(archive), { code: 'ENOENT' })
    await label('Password').fill(credentials.password)
    await click('Export v4 archive')
    await pickFile('Select the original v4 LokLM vault', source)
    // Pick a file in the fixture output folder through the normal Save dialog.
    await pickFile('Export legacy PGlite archive', archive)
    await expect(page.getByRole('status')).toContainText('Legacy PGlite archive exported')
    assert.deepEqual(await readFile(archive), await readFile(process.env.LOKLM_V4_EXPECTED_ARCHIVE))
    assert.deepEqual(await readFile(source), sourceBytes)
    await screenshot('v4-archive-export')
    phases.push('physical v4 archive export rejects wrong password and preserves source and tar bytes')
  }
  if (!baseline && name === 'first') {
    await label('Password').fill('Deliberately incorrect synthetic password')
    await click('Copy existing LokLM account')
    await pickFile('Select the original LokLM vault', join(original, 'loklm.vault'))
    await expect(page.getByRole('alert')).toBeVisible()
    await assert.rejects(access(vault), { code: 'ENOENT' })
    await label('Password').fill(credentials.password)
    await click('Copy existing LokLM account')
    await pickFile('Select the original LokLM vault', join(original, 'loklm.vault'))
    await expect(page.getByRole('status')).toContainText('Existing account copied')
    await assert.rejects(access(join(vault, 'unrelated-cache')), { code: 'ENOENT' })
    const copied = await readFile(join(vault, 'loklm.vault'))
    const originalBytes = await readFile(join(original, 'loklm.vault'))
    if (legacyVault) {
      assert.equal(copied.subarray(0, 8).toString(), 'LOKLM06\0')
      assert.deepEqual(await readFile(join(vault, 'legacy-v5', 'loklm.vault')), originalBytes)
      const receipt = JSON.parse(await readFile(join(vault, 'native-copy-receipt.json'), 'utf8'))
      assert.equal(receipt.legacy.source_version, 5)
      assert.equal(receipt.legacy.published_vault_sha256, createHash('sha256').update(copied).digest('hex'))
      phases.push('v5 account converted in the isolated native copy and original encrypted archive preserved')
    } else {
      assert.deepEqual(copied, originalBytes)
    }
    phases.push('physical account copy, wrong-password rejection and isolation from unrelated files')
  }
  if (name === 'password-restart') {
    await label('Password').fill(credentials.password)
    await click('Unlock')
    await expect(page.getByRole('alert')).toBeVisible()
  }
  await label('Password').fill(unlockPassword)
  await click('Unlock')
  await label('Workspace').selectOption(String(credentials.workspaceId))
  if (name === 'navigation-restart' || (name === 'deletion-restart' && process.env.LOKLM_MODULE_PREFS)) {
    await expect(button('Chat')).toHaveAttribute('aria-current', 'page')
  }
  else await expect(page.locator('.library__table tbody tr').first()).toBeVisible()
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
  await expect(settingsDialog()).toContainText('Settings saved')
  await page.keyboard.press('Escape')
}

async function checkLayout(width, height) {
  await page.setViewportSize({ width, height })
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
  assert(await page.evaluate(() => document.documentElement.scrollHeight <= innerHeight))
}

async function exerciseCuda() {
  const selection = process.env.LOKLM_CUDA_WORKFLOW
  assert(!selection || ['retrieval', 'writing', 'translation', 'summary'].includes(selection),
    'LOKLM_CUDA_WORKFLOW must name retrieval, writing, translation or summary')
  const runs = workflow => !selection || selection === workflow
  const retrieval = runs('retrieval') && Boolean(models.embedding)
  const writingFindings = []
  const registryIndex = models.registryIndex
  assert(Number.isSafeInteger(registryIndex) && registryIndex >= 0)
  assert.equal(Boolean(models.embedding), Boolean(models.reranker), 'Supply both retrieval models for a cited answer')
  assert(selection !== 'retrieval' || retrieval, 'Retrieval needs the embedding and reranker pins')
  await click('Settings')
  await click('System')
  await click('Find GPUs')
  await label('GPU').selectOption('cuda:' + registryIndex, { timeout: 15000 })
  const selected = { backend: 'cuda', registry_index: registryIndex }
  await expect.poll(async () => (await invoke({ action: 'status' })).gpu.selected).toEqual(selected)
  const inventory = (await invoke({ action: 'status' })).gpu
  const device = inventory.devices.find(candidate =>
    candidate.device.backend === selected.backend && candidate.device.registry_index === selected.registry_index)
  assert(device && /RTX\s+5090/i.test(device.name + ' ' + device.description),
    'The assigned CUDA registry index must resolve to the RTX 5090 before model load')
  modelReceipts.device = device
  if (process.env.LOKLM_SHARED_GPU_PREFLIGHT === '1') {
    const run = promisify(execFile)
    const samples = []
    modelReceipts.admission = samples
    let consecutive = 0
    await expect.poll(async () => {
      const { stdout: line } = await run('nvidia-smi', ['--query-gpu=index,memory.free,utilization.gpu', '--format=csv,noheader,nounits'])
      const { stdout: processes } = await run('nvidia-smi', ['--query-compute-apps=process_name', '--format=csv,noheader'])
      const [, free, utilization] = line.trim().split(',').map(Number)
      const darner = /darner\.exe/i.test(processes)
      samples.push({ free, utilization, darner, time: new Date().toISOString() })
      consecutive = free >= 12288 && freemem() >= 8 * 1024 ** 3 && utilization <= 25 && !darner ? consecutive + 1 : 0
      return consecutive >= 3
    }, { timeout: 600000, intervals: [2000] }).toBe(true)
  }
  phases.push('normal app confirms the assigned CUDA registry index resolves to RTX 5090')
  for (const [kind, buttonName, filename] of [
    ['generator', 'Load Qwen3.5-4B', 'Qwen3.5-4B-Q4_K_M.gguf'],
    ['embedding', 'Load BGE-M3', 'bge-m3-Q4_K_M.gguf'],
    ['reranker', 'Load BGE reranker', 'bge-reranker-v2-m3-Q4_K_M.gguf'],
  ]) {
    if (kind !== 'generator' && !retrieval) continue
    const model = resolve(models[kind])
    await click(buttonName)
    await pickFile('Select ' + filename, model)
    await expect(page.getByText(new RegExp('^' + kind + ': Model loaded on '))).toBeVisible({ timeout: 120000 })
    modelReceipts[kind] = (await invoke({ action: 'status' })).gpu.loaded[kind]
  }
  if (retrieval && process.env.LOKLM_CUDA_RERANKER === '1') {
    await click('Advanced')
    const preference = settingsDialog().getByRole('checkbox', { name: 'Rerank search results' })
    await preference.uncheck()
    await click('Save settings')
    await expect(settingsDialog()).toContainText('Settings saved')
    assert.equal((await invoke({ action: 'status' })).models.reranker, false)
    await click('System')
    await expect(button('Load BGE reranker')).toBeDisabled()
    await click('Advanced')
    await preference.check()
    await click('Save settings')
    await expect(settingsDialog()).toContainText('Settings saved')
    await click('System')
    await click('Load BGE reranker')
    await pickFile('Select bge-reranker-v2-m3-Q4_K_M.gguf', resolve(models.reranker))
    await expect(page.getByText(/^reranker: Model loaded on /)).toBeVisible({ timeout: 120000 })
    phases.push('real reranker retires when disabled and reloads after re-enabling')
  }
  if (retrieval) {
    await click('Index workspace')
    await expect(settingsDialog().getByRole('status')).toContainText('Indexed', { timeout: 120000 })
  }
  await page.keyboard.press('Escape')
  if (retrieval) {
    await click('Chat')
    if (!baseline) {
      await click('New chat')
      await expect(button('New chat')).toBeEnabled()
      await expect(page.locator('.chat__message-row')).toHaveCount(0)
      await label('Answer language').selectOption('de')
    }
    await label('Message').fill('What color is stated in the replacement fixture?')
    await click('Send')
    const answer = page.locator('.chat__message-row.bubble--assistant .native-message-content').last()
    await expect(answer).toContainText(/violet/i, { timeout: 180000 })
    const citation = answer.locator('.citation').first()
    assert(await citation.count() > 0, 'Generated answer should cite the indexed fixture')
    modelReceipts.answer = await answer.innerText()
    await screenshot('cuda-cited-answer')
    await citation.click()
    await expect(page.getByRole('dialog', { name: 'Indexed source reader' })).toContainText('Violet source after replacement.')
    await click('Close source')
    if (process.env.LOKLM_CUDA_FOLLOWUP === '1') {
      await label('Message').fill('And what color was it?')
      await click('Send')
      await expect(page.locator('.chat__message-row.bubble--assistant .native-message-content')).toHaveCount(2, { timeout: 180000 })
      await expect(answer).toContainText(/violet/i, { timeout: 180000 })
      await expect(answer.locator('.citation').first()).toBeVisible()
      modelReceipts.followup = await answer.innerText()
      phases.push('real follow-up answer retains the cited document context')
    }
    phases.push('real CUDA generation, embeddings, reranker load and cited replacement answer')
  }

  const input = 'Please meet me in Berlin at 10:30 for project ALPHA-47.'
  if (runs('writing')) {
    await click('Writing')
    await label(writing.en['writing.sourceLabel']).fill(input)
    await page.getByRole('tab', { name: writing.en['writing.mode.formal'], exact: true }).click()
    await click(writing.en['writing.rewrite'])
    const rewrite = page.locator('.writing-view__output')
    await expect(rewrite).toContainText('ALPHA-47', { timeout: 180000 })
    await expect(rewrite).toContainText('Berlin')
    await expect(rewrite).toContainText('10:30')
    modelReceipts.writing = await rewrite.innerText()
    await screenshot('cuda-writing')
    phases.push('real GPU Writing with fixture identifier, place and time checks')
    if (!baseline) {
      const en = 'Hi team, please remember the ALPHA-47 meeting is on Tuesday at 10:30. Bring the project report. Thank you.'
      const de = 'Hallo zusammen, bitte denkt daran: Das Treffen ALPHA-47 findet am Dienstag um 10:30 statt. Bringt den Projektbericht mit. Vielen Dank.'
      modelReceipts.writingQuality = []
      for (const [locale, mode, source] of [
        ['en', 'concise', en], ['de', 'concise', de], ['de', 'expand', de],
      ]) {
        await page.getByRole('tab', { name: writing.en['writing.mode.' + mode], exact: true }).click()
        await label(writing.en['writing.sourceLabel']).fill(source)
        await click(writing.en['writing.rewrite'])
        await expect(rewrite).not.toContainText(writing.en['writing.outputEmpty'], { timeout: 180000 })
        const text = await rewrite.innerText()
        modelReceipts.writingQuality.push({ locale, mode, text })
        await screenshot('cuda-writing-' + locale + '-' + mode)
        const required = locale === 'en' ? ['ALPHA-47', 'Tuesday', '10:30', 'project report'] :
          ['ALPHA-47', 'Dienstag', '10:30', 'Projektbericht']
        for (const fact of required) {
          if (!text.toLowerCase().includes(fact.toLowerCase())) writingFindings.push(locale + ' ' + mode + ' omitted ' + fact)
        }
        if (mode === 'concise' && text.trim().length >= source.length) writingFindings.push(locale + ' concise did not shorten the source')
        if (locale === 'de' && /\b(Sie|Ihnen|Ihrerseits)\b/.test(text)) writingFindings.push(locale + ' ' + mode + ' changed informal register')
        if (mode === 'expand' && /Fortschritte|Herausforderungen|Maßnahmen|Entscheidungen|Diskussionen|vorliegen sind|unerlässlich|offene[nr]? Punkte|sorgfältige Vorbereitung|aktives Mitwirken/i.test(text)) {
          writingFindings.push('German expand repeated unsupported report details or the prior grammar defect')
        }
        if (mode === 'expand' && text.trim().length <= source.length) writingFindings.push('German expand did not expand the source')
      }
      modelReceipts.writingFindings = writingFindings
      phases.push(retrieval ? 'Writing EN/DE quality fixtures after a live German chat turn' : 'Writing EN/DE quality fixtures on the loaded session')
    }
  }

  if (runs('translation')) {
    await click('Translation')
    await page.getByRole('textbox', { name: 'Source text', exact: true }).fill(input)
    await page.locator('.translation-view__controls select').selectOption('de')
    await click('Translate')
    const translation = page.locator('.translation-view__output')
    await expect(translation).toContainText('ALPHA-47', { timeout: 180000 })
    await expect(translation).toContainText('Berlin')
    await expect(translation).toContainText('10:30')
    await expect(translation).toContainText(/(?:Projekt|treffen|bitte|Uhr)/i)
    modelReceipts.translation = await translation.innerText()
    await screenshot('cuda-translation')
    phases.push('real GPU EN-to-DE Translation with fixture identifier, place and time checks')
  }

  if (!baseline && runs('summary')) {
    const openSummary = async () => {
      await click('Library')
      await page.getByRole('row').filter({ has: button('replacement-fixture.md') })
        .getByRole('button', { name: 'Document actions' }).click()
      await page.getByRole('menuitem', { name: 'Summary', exact: true }).click()
      return page.getByRole('dialog', { name: /Summary — replacement-fixture/ })
        .locator('.source-viewer__body p').filter({ hasText: /violet/i })
    }
    const summary = await openSummary()
    await expect(summary).toBeVisible({ timeout: 180000 })
    modelReceipts.summary = await summary.innerText()
    await screenshot('cuda-document-summary')
    await page.keyboard.press('Escape')
    await stop()
    await launch('summary-cache-restart')
    const cached = await openSummary()
    await expect(cached).toHaveText(modelReceipts.summary)
    await page.keyboard.press('Escape')
    phases.push('real GPU document summary and cached text after restart without a loaded model')
  }
  if (process.env.LOKLM_CUDA_ON_DEMAND === '1') {
    // The full suite restarts after reading the cached summary, clearing the GPU inventory.
    if (!runs('summary') || baseline) throw new Error('On-demand check requires the full native suite')
    await click('Settings')
    await click('System')
    await click('Find GPUs')
    await label('GPU').selectOption('cuda:' + registryIndex, { timeout: 15000 })
    await click('Load Qwen3.5-4B')
    await pickFile('Select Qwen3.5-4B-Q4_K_M.gguf', resolve(models.generator))
    await expect(page.getByText(/^generator: Model loaded on /)).toBeVisible({ timeout: 120000 })
    await settingsDialog().getByRole('checkbox', { name: 'Keep generation model available on demand' }).check()
    await expect(settingsDialog()).toContainText('Model preference saved')
    await page.keyboard.press('Escape')
    await stop()
    await launch('generator-on-demand-restart')
    await click('Settings')
    await click('System')
    await expect(settingsDialog().getByText('Generation model prepared for on-demand use.')).toBeVisible()
    await click('Find GPUs')
    await label('GPU').selectOption('cuda:' + registryIndex, { timeout: 15000 })
    await page.keyboard.press('Escape')
    const prepared = await invoke({ action: 'status' })
    assert.equal(prepared.generation.ready, true)
    assert.equal(prepared.models.generator, false)
    await click('Writing')
    await label(writing.en['writing.sourceLabel']).fill(input)
    await page.getByRole('tab', { name: writing.en['writing.mode.formal'], exact: true }).click()
    await click(writing.en['writing.rewrite'])
    await expect(page.locator('.writing-view__output')).toContainText('ALPHA-47', { timeout: 180000 })
    assert.equal((await invoke({ action: 'status' })).models.generator, true)
    phases.push('saved generator remains nonresident across restart until real Writing loads it on demand')
  }
  assert.deepEqual(writingFindings, [], 'Writing regression checks')
}

let failure
let savedTranscript
let savedMicrophone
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
  const replacementRow = () => page.getByRole('row').filter({ has: button('replacement-fixture.md') })
  await expect(replacementRow()).toBeVisible()
  await replacementRow().getByRole('button', { name: 'Document actions' }).click()
  await page.getByRole('menuitem', { name: 'Reindex' }).click()
  await expect(page.locator('.native-feedback')).toContainText('Passages rebuilt')
  await label('Search documents').fill('Violet')
  await click('Search')
  await page.locator('.native-search-results .hit').filter({ hasText: 'Violet source' }).click()
  await expect(reader()).toContainText('Violet source after replacement.')
  await click('Close source')
  const clearLibrarySearch = page.getByRole('button', { name: /^(Clear search|Suche leeren)$/ })
  if (await clearLibrarySearch.count()) await clearLibrarySearch.click()
  phases.push('physical Markdown import, refresh, replacement, reindex and search-to-source')
  if (!baseline) {
    const menu = replacementRow().getByRole('button', { name: 'Document actions' })
    await menu.click()
    await page.getByRole('menuitem', { name: 'Summary', exact: true }).click()
    await expect(page.getByRole('dialog', { name: /Summary — replacement-fixture/ }).getByRole('alert'))
      .toContainText('Load a language model first')
    await screenshot('summary-model-unavailable')
    await page.keyboard.press('Escape')
    await expect(menu).toBeFocused()
    phases.push('document summary model readiness and focus return')

    await click('Chat')
    await click('New chat')
    await click('Rename')
    await label('Conversation title').fill('Scoped fixture conversation')
    await click('Save title')
    await click('Sources: all documents')
    await page.getByRole('checkbox', { name: 'replacement-fixture.md' }).check()
    await expect(button('Sources: 1 selected')).toBeVisible()
    await screenshot('conversation-sources')
    phases.push('conversation source scoping and rename through encrypted storage')
    if (process.env.LOKLM_ROUTE_PARITY) {
      const composer = label('Message')
      await composer.fill('How many documents do I have?')
      if (process.env.LOKLM_CHAT_KEYS) {
        await composer.press('Shift+Enter')
        await expect(composer).toHaveValue('How many documents do I have?\n')
        await composer.press('Backspace')
        await composer.press('Enter')
      } else {
        await click('Send')
      }
      await expect(page.locator('.native-message-content').last()).toContainText('You have 1 document in your current source selection')
      await expect(page.locator('.native-message-content .citation').last()).toBeVisible()
      await screenshot('conversation-scoped-corpus-count')
      phases.push('scoped corpus count answered without a generation model')
      await click('Regenerate')
      await expect(button('Regenerate')).toBeEnabled()
      await expect(page.locator('.native-message-content').last()).toContainText('You have 1 document in your current source selection')
      await expect(page.locator('.chat__message-row')).toHaveCount(2)
      phases.push('regenerate replaces the latest scoped turn without duplicate messages')
      if (process.env.LOKLM_CHAT_KEYS) phases.push('Shift+Enter inserts a newline and Enter sends the scoped message')
    }

    await click('Settings')
    await label('Default answer language').selectOption('de')
    await label('Start of week').selectOption('0')
    await click('Save settings')
    await expect(settingsDialog()).toContainText('Settings saved')
    await page.keyboard.press('Escape')
  }
  if (libraryParity) {
    await click('Library')
    await click('Organize library')
    const organizer = page.getByRole('region', { name: localizedNames['Organize library'] })
    await label('Folder name').fill('Course')
    await click('Create folder')
    await expect(organizer.getByRole('status')).toHaveText('Folder created')
    await label('Parent folder').selectOption({ label: 'Course' })
    await label('Folder name').fill('Notes')
    await click('Create folder')
    await label('Destination folder').selectOption({ label: 'Course / Notes' })
    await organizer.getByRole('checkbox', { name: 'replacement-fixture.md' }).check()
    await click('Move selected documents')
    await expect(organizer.getByRole('status')).toHaveText('Documents filed')
    await label('Document to organize').selectOption({ label: 'replacement-fixture.md' })
    await click('Pin document')
    await label('Tags, one per line').fill('fixture\nreview')
    await click('Save tags')
    await expect(organizer.getByRole('status')).toHaveText('Tags saved')
    await screenshot('library-organization')
    await click('Organize library')
    await label('Show folder').selectOption({ label: 'Tag: review' })
    await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
    await label('Show folder').selectOption('all')
    phases.push('nested folder assignment, pin, tag and tag filter')

    const sync = join(output, 'watched')
    const watched = join(sync, 'watched.md')
    await mkdir(join(sync, 'node_modules'), { recursive: true })
    await writeFile(join(sync, 'node_modules', 'ignored.md'), '# Ignored')
    await writeFile(watched, '# Watched fixture\n\nAmber watch content.')
    await page.getByText('Synced folders', { exact: true }).click()
    await click('Connect folder')
    await pickFile('Select a folder to sync', sync)
    await click('Sync now')
    await expect(page.getByRole('status').filter({ hasText: '1 imported' })).toBeVisible()
    await expect(button('watched.md')).toBeVisible()
    await expect(button('ignored.md')).toHaveCount(0)
    await writeFile(watched, '# Watched fixture\n\nCobalt watch content.')
    await click('Sync now')
    await expect(page.getByRole('status').filter({ hasText: '1 refreshed' })).toBeVisible()
    await rename(watched, join(output, 'moved.md'))
    await click('Sync now')
    await expect(page.getByRole('status').filter({ hasText: '1 newly missing' })).toBeVisible()
    await click('watched.md')
    await expect(reader()).toContainText('Cobalt watch content.')
    await expect(reader()).toContainText('Source file missing')
    await screenshot('folder-sync-missing-source')
    await click('Close source')
    await rename(join(output, 'moved.md'), watched)
    await click('Sync now')
    await expect(page.getByRole('status').filter({ hasText: '1 unchanged' })).toBeVisible()
    phases.push('folder sync imports, refreshes, retains missing sources and recognizes restored files')
    if (process.env.LOKLM_AUTO_SYNC) {
      const background = join(sync, 'background.md')
      await writeFile(background, '# Background source\n\nAutomatic violet sync.')
      await expect(button('background.md')).toBeVisible({ timeout: 20000 })
      await click('background.md')
      await expect(reader()).toContainText('Automatic violet sync.')
      await click('Close source')
      await screenshot('folder-sync-automatic')
      await writeFile(background, '# Background source\n\nAutomatic cobalt sync with changed length.')
      await expect.poll(async () => {
        await click('background.md')
        const text = await reader().textContent()
        await click('Close source')
        return text
      }, { timeout: 20000, intervals: [1500] }).toContain('Automatic cobalt sync')
      phases.push('connected folder imports edits automatically while the app is idle')
    }
  }

  if (process.env.LOKLM_OCR_FIXTURES) {
    await click('Library')
    const invalid = join(output, 'invalid.png')
    await writeFile(invalid, 'This file is intentionally not an image.')
    await click('Import document')
    await pickFile('Import document', invalid)
    await expect(page.getByRole('alert').filter({ hasText: 'Offline OCR failed' })).toBeVisible()
    const ocrFiles = ['lantern.png', 'lantern.pdf']
    if (process.env.LOKLM_DOCX_OCR) ocrFiles.push('lantern.docx')
    for (const filename of ocrFiles) {
      const fixture = join(output, filename)
      await copyFile(join(process.env.LOKLM_OCR_FIXTURES, filename), fixture)
      await click('Import document')
      await pickFile('Import document', fixture)
      await click(filename)
      await expect(reader()).toContainText('Garden lantern document')
      await expect(reader()).toContainText('Berlin station fixture')
      if (filename.endsWith('.docx')) {
        await expect(reader()).toContainText('Reisen')
        assert.equal(await page.evaluate(() => Boolean(window.__documentExecuted)), false)
      }
      await screenshot('ocr-' + filename.split('.').at(-1))
      await click('Close source')
    }
    phases.push('offline OCR via physical raster and scanned PDF import with invalid-image error')
    if (process.env.LOKLM_PDF_FORMS === '1') {
      const fixture = join(output, 'form-outline.pdf')
      await copyFile(join(process.env.LOKLM_OCR_FIXTURES, 'form-outline.pdf'), fixture)
      await click('Import document')
      await pickFile('Import document', fixture)
      await click('form-outline.pdf')
      await expect(reader()).toContainText('Reading room bookmark')
      await expect(reader()).toContainText('Permit code: OAK-581')
      await screenshot('pdf-form-outline')
      await click('Close source')
    }
    if (process.env.LOKLM_DOCX_OCR) phases.push('DOCX embedded-image OCR preserves its heading with inert imported content')
  }

  if (codebaseVault) {
    const root = join(output, 'codebase')
    await mkdir(join(root, 'nested'), { recursive: true })
    await mkdir(join(root, 'dist'), { recursive: true })
    await writeFile(join(root, '.gitignore'), '*.ts\n')
    await writeFile(join(root, 'excluded-root.ts'), 'export const excluded = true')
    await writeFile(join(root, 'readme.md'), '# Included documentation\n\nThe shared library opens at seven.')
    await writeFile(join(root, 'payload.json'), '{"excluded":"non-code data"}')
    await writeFile(join(root, 'dist', 'build-output.md'), '# Excluded output')
    await writeFile(join(root, 'nested', '.gitignore'), '!included-source.ts\n')
    await writeFile(join(root, 'nested', 'included-source.ts'), 'export const lantern = "green"')
    await writeFile(join(root, 'nested', 'excluded-nested.ts'), 'export const excluded = true')
    await click('Library')
    await page.getByText('Synced folders', { exact: true }).click()
    await click('Connect folder')
    await pickFile('Select a folder to sync', root)
    await click('Sync now')
    await expect(button('readme.md')).toBeVisible()
    await expect(button('included-source.ts')).toBeVisible()
    for (const name of ['excluded-root.ts', 'excluded-nested.ts', 'payload.json', 'build-output.md']) {
      await expect(button(name)).toHaveCount(0)
    }
    await screenshot('codebase-folder-rules')
    phases.push('codebase folder respects nested ignore overrides, data file exclusions and build output defaults')
  }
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

  if (speechFixture) {
    await click('Library')
    const richerSource = join(output, 'synthetic-settings.toml')
    await writeFile(richerSource, 'fixture_name = "ALPHA-47"\nfixture_city = "Berlin"\n')
    await click('Import document')
    await pickFile('Import document', richerSource)
    await click('synthetic-settings.toml')
    await expect(reader()).toContainText('fixture_city = "Berlin"')
    await click('Close source')
    phases.push('physical import and reading of an original-supported TOML source')
    await click('Transcription')
    const invalid = join(output, 'invalid-audio.wav')
    await writeFile(invalid, 'This file is intentionally not an audio container.')
    await click('Choose audio file')
    await pickFile('Select audio to transcribe', invalid)
    await expect(page.locator('.transcription [role=alert]')).toContainText('Audio decoder failed')
    await page.getByRole('combobox', { name: /^Audio language/ }).selectOption('en')
    await label('Identify speakers').check()
    await label('Speaker count (0 = automatic)').fill('2')
    const audio = join(output, 'speech-fixture.wav')
    await copyFile(resolve(speechFixture), audio)
    await click('Choose audio file')
    await pickFile('Select audio to transcribe', audio)
    const transcript = page.locator('.transcription__segments')
    await expect(transcript).toContainText(/blue train/i, { timeout: 90000 })
    await expect(transcript).toContainText(/red train/i)
    await expect(transcript).toContainText('Speaker 1:')
    await expect(transcript).toContainText('Speaker 2:')
    await screenshot('speech-transcript-diarized')
    if (process.env.LOKLM_SPEAKER_NAMES) {
      await label('Speaker 1').fill('Station host')
      await expect(transcript).toContainText('Station host:')
      await expect(transcript).not.toContainText('Speaker 1:')
      await screenshot('speech-renamed-speaker')
    }
    const subtitles = join(output, 'transcript.srt')
    await click('SRT')
    await pickFile('Export transcript', subtitles)
    await expect.poll(async () => readFile(subtitles, 'utf8').catch(() => '')).toContain(' --> ')
    assert.match(await readFile(subtitles, 'utf8'), process.env.LOKLM_SPEAKER_NAMES ? /Station host:.*train/i : /Speaker [12]:.*train/i)
    await click('Save to library')
    await expect(button('Saved')).toBeDisabled()
    await click('Library')
    const saved = page.getByRole('button', { name: /^transcript-\d+\.md$/ })
    await expect(saved).toBeVisible()
    savedTranscript = await saved.innerText()
    phases.push('CPU transcription and speaker alignment, invalid media, subtitle export and encrypted library save')
    if (process.env.LOKLM_SPEECH_QUEUE === '1') {
      await click('Transcription')
      await click('Queue audio files')
      await pickFile('Select audio files to queue', '"' + audio + '" "' + invalid + '"')
      const entries = page.getByRole('combobox', { name: 'Queued recording', exact: true })
      await expect(entries.locator('option')).toHaveCount(2, { timeout: 90000 })
      await entries.selectOption({ label: 'speech-fixture.wav' })
      await expect(transcript).toContainText(/blue train/i)
      await screenshot('transcription-queue')
      await entries.selectOption({ label: 'invalid-audio.wav' })
      await expect(page.locator('.transcription [role=alert]')).toContainText('Audio decoder failed')
      await entries.selectOption({ label: 'speech-fixture.wav' })
      await expect(transcript).toContainText(/red train/i)
      phases.push('physical audio multiselect keeps successful transcript selectable after another file fails')
    }
  }

  if (microphoneFixture) {
    await click('Transcription')
    await page.getByRole('combobox', { name: 'Audio language', exact: true }).selectOption('en')
    await label('Identify speakers').uncheck()
    await click('Record audio')
    await expect(button('Stop recording')).toBeVisible()
    await screenshot('microphone-recording')
    await new Promise(resolve => setTimeout(resolve, 6000))
    await click('Stop recording')
    await expect(page.locator('.transcription__segments')).toContainText(/blue train/i, { timeout: 90000 })
    await screenshot('microphone-transcript')
    await click('Save to library')
    await expect(button('Saved')).toBeDisabled()
    await click('Library')
    const saved = page.getByRole('button', { name: /^transcript-\d+\.txt$/ })
    await expect(saved).toBeVisible()
    savedMicrophone = await saved.innerText()
    phases.push('normal microphone capture and CPU transcription from a WebView synthetic audio device')
  }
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
  if (speechFixture) {
    await click('Transcription')
    await expect(page.getByRole('heading', { name: 'Transkription', exact: true })).toBeVisible()
    await screenshot('speech-de-900')
  }
  await stop()

  await launch('restart')
  if (codebaseVault) {
    await expect(button('included-source.ts')).toBeVisible()
    await expect(button('excluded-root.ts')).toHaveCount(0)
    phases.push('filtered codebase index remains available after restart')
  }
  if (savedMicrophone) {
    await click(savedMicrophone)
    await expect(reader()).toContainText(/blue train/i)
    await click('Close source')
    phases.push('recorded microphone transcript remains readable after restart')
  }
  if (process.env.LOKLM_OCR_FIXTURES) {
    await click('lantern.pdf')
    await expect(reader()).toContainText('Garden lantern document')
    await click('Close source')
    if (process.env.LOKLM_DOCX_OCR) {
      await click('lantern.docx')
      await expect(reader()).toContainText('Garden lantern document')
      await click('Close source')
    }
    phases.push('recognized PDF text available after restart')
    if (process.env.LOKLM_PDF_FORMS === '1') {
      await click('form-outline.pdf')
      await expect(reader()).toContainText('Reading room bookmark')
      await expect(reader()).toContainText('Permit code: OAK-581')
      await click('Close source')
      phases.push('PDF bookmark and inert form value persist across restart')
    }
  }
  if (savedTranscript) {
    await click(savedTranscript)
    await expect(reader()).toContainText(/blue train/i)
    if (process.env.LOKLM_SPEAKER_NAMES) await expect(reader()).toContainText('Station host:')
    await click('Close source')
    phases.push('saved transcript available after restart')
    if (process.env.LOKLM_SPEAKER_NAMES) phases.push('speaker alias applied on screen, in SRT and in the saved transcript')
  }
  if (libraryParity) {
    await label('Show folder').selectOption({ label: 'Course / Notes' })
    await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
    await expect(replacementRow()).toContainText('Pinned')
    await label('Show folder').selectOption('all')
    await page.getByText('Synced folders', { exact: true }).click()
    await click('Disconnect')
    await click('Confirm disconnect')
    await expect(button('watched.md')).toHaveCount(0)
    await access(join(output, 'watched', 'watched.md'))
    phases.push('organization and folder list persist, disconnect removes only indexed copies')
  }
  if (!baseline) {
    await click('Settings')
    await expect(label('Default answer language')).toHaveValue('de')
    await expect(label('Start of week')).toHaveValue('0')
    await page.keyboard.press('Escape')
    await click('Chat')
    if (!(await page.getByRole('heading', { name: 'Scoped fixture conversation' }).isVisible())) {
      await click('History')
      await page.getByRole('button', { name: /Scoped fixture conversation/ }).click()
    }
    await expect(button('Sources: 1 selected')).toBeVisible()
    await click('Sources: 1 selected')
    await expect(page.getByRole('checkbox', { name: 'replacement-fixture.md' })).toBeChecked()
    if (process.env.LOKLM_ROUTE_PARITY) {
      await expect(page.locator('.native-message-content').last()).toContainText('You have 1 document in your current source selection')
      await page.locator('.native-message-content .citation').last().click()
      await expect(reader()).toContainText('Violet source after replacement.')
      await click('Close source')
      phases.push('scoped corpus answer and readable source citation restored after restart')
    }
    phases.push('conversation source scope and preferences restored after restart')
    if (process.env.LOKLM_CONTEXTUALIZE === '1') {
      await label('Answer language').selectOption('en')
      const send = async query => {
        await label('Message').fill(query)
        await click('Send')
      }
      const alert = page.locator('.native-feedback [role=alert]')
      await send('Violet source')
      await expect(alert).toContainText('Load the Qwen3.5-4B answer model')
      await send('And the cost?')
      await expect(alert).toContainText('Load the Qwen3.5-4B answer model')
      await send('What is Zqxvh?')
      await expect(page.locator('.chat__message-row.bubble--assistant .native-message-content').last())
        .toContainText('enough information to answer')
      phases.push('scoped contextual follow-up reaches generation readiness and standalone topic refuses cleanly')
    }
    await click('Library')
  }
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
  if (models) await exerciseCuda()
  if (process.env.LOKLM_SETTINGS_LOCALE) {
    await setLanguage('de')
    await expect(page.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('button', { name: 'Bibliothek' })).toBeVisible()
    await click('Settings')
    await expect(settingsDialog().getByRole('heading', { name: 'Einstellungen' })).toBeVisible()
    await expect(settingsDialog().getByLabel('Sprache', { exact: true })).toHaveValue('de')
    await click('Profile')
    await expect(settingsDialog().getByRole('heading', { name: 'Profil' })).toBeVisible()
    await screenshot('settings-profile-de')
    await page.keyboard.press('Escape')
    await setLanguage('en')
    await expect(page.getByRole('navigation', { name: 'Main navigation' }).getByRole('button', { name: 'Library' })).toBeVisible()
    await click('Settings')
    await expect(settingsDialog().getByRole('heading', { name: 'Settings' })).toBeVisible()
    await expect(settingsDialog().getByLabel('Language', { exact: true })).toHaveValue('en')
    await page.keyboard.press('Escape')
    phases.push('settings and Profile presentation follow the persisted German and English interface preference')
  }
  if (process.env.LOKLM_RERANKER_PREFS) {
    await click('Settings')
    await click('Advanced')
    await settingsDialog().getByRole('checkbox', { name: 'Rerank search results' }).uncheck()
    await click('Save settings')
    await expect(settingsDialog()).toContainText('Settings saved')
    await page.keyboard.press('Escape')
    await stop()
    await launch('reranker-settings-restart')
    await click('Settings')
    await click('Advanced')
    await expect(settingsDialog().getByRole('checkbox', { name: 'Rerank search results' })).not.toBeChecked()
    await page.keyboard.press('Escape')
    phases.push('disabled reranker preference persists across a clean restart')
  }
  if (process.env.LOKLM_MODULE_PREFS) {
    await click('Calendar')
    await click('Settings')
    await click('Modules')
    const modal = settingsDialog()
    await modal.getByRole('checkbox', { name: 'Calendar' }).uncheck()
    await label('Start view').selectOption({ label: 'Chat' })
    await click('Save settings')
    await expect(modal.getByRole('status')).toContainText('Settings saved')
    await screenshot('settings-module-visibility')
    await page.keyboard.press('Escape')
    await expect(button('Calendar')).toHaveCount(0)
    await expect(button('Library')).toHaveAttribute('aria-current', 'page')
    await stop()
    await launch('navigation-restart')
    await expect(button('Calendar')).toHaveCount(0)
    await expect(button('Chat')).toHaveAttribute('aria-current', 'page')
    await click('Settings')
    await click('Modules')
    await expect(label('Start view')).toHaveValue('chat')
    const reopened = settingsDialog()
    await reopened.getByRole('checkbox', { name: 'Calendar' }).check()
    await click('Save settings')
    await expect(reopened.getByRole('status')).toContainText('Settings saved')
    await page.keyboard.press('Escape')
    await click('Calendar')
    await expect(page.locator('.organizer__event').filter({ hasText: 'Integrated fixture event' })).toBeVisible()
    phases.push('module visibility and start view persist across restart, and hiding preserves calendar data')
  }
  if (process.env.LOKLM_CHAT_DELETE) {
    await click('Chat')
    await click('New chat')
    await click('Rename')
    await label('Conversation title').fill('Disposable synthetic chat')
    await click('Save title')
    await expect(page.getByRole('heading', { name: 'Disposable synthetic chat' })).toBeVisible()
    await label('Message').fill('How many documents do I have?')
    await click('Send')
    await expect(page.locator('.chat__message-row.bubble--assistant')).toBeVisible()
    await click('Delete chat')
    await click('Keep chat')
    await expect(page.getByRole('heading', { name: 'Disposable synthetic chat' })).toBeVisible()
    await click('Delete chat')
    await screenshot('conversation-delete-confirmation')
    await click('Confirm chat deletion')
    await expect(page.getByRole('heading', { name: 'Disposable synthetic chat' })).toHaveCount(0)
    await click('History')
    await expect(page.getByRole('button', { name: /Disposable synthetic chat/ })).toHaveCount(0)
    await stop()
    await launch('deletion-restart')
    await click('Library')
    await expect(button('replacement-fixture.md')).toBeVisible()
    await click('Chat')
    await click('History')
    await expect(page.getByRole('button', { name: /Disposable synthetic chat/ })).toHaveCount(0)
    await expect(page.getByRole('button', { name: /Scoped fixture conversation/ })).toBeVisible()
    phases.push('conversation deletion confirms intent, persists across restart and preserves the library and other chats')
  }
  if (process.env.LOKLM_PROFILE) {
    await click('Settings')
    await click('Profile')
    const name = label('Display name')
    await expect(name).not.toHaveValue('')
    await name.fill('   ')
    await expect(button('Save display name')).toBeDisabled()
    await name.fill('   Synthetic profile fixture   ')
    await click('Save display name')
    await expect(settingsDialog().getByRole('status')).toContainText('Display name saved')
    await page.keyboard.press('Escape')
    await setLanguage('de')
    await stop()
    await launch('profile-restart')
    await click('Settings')
    await click('Profile')
    await expect(label('Anzeigename')).toHaveValue('Synthetic profile fixture')
    await screenshot('profile-name-de-restart')
    await page.keyboard.press('Escape')
    phases.push('profile rename validates input and reopens with the trimmed name in German after restart')
  }
  if (process.env.LOKLM_PROFILE_RECOVERY === '1') {
    await click('Settings')
    await click('Profile')
    const modal = settingsDialog()
    await label('Password to confirm').fill('Deliberately incorrect')
    await click('Generate new recovery phrase')
    await expect(modal.getByRole('alert')).toContainText('Current password is incorrect')
    await label('Password to confirm').fill(credentials.password)
    await click('Generate new recovery phrase')
    const generated = modal.getByLabel('New recovery phrase', { exact: true })
    await expect(generated).toBeVisible()
    const phrase = (await generated.innerText()).trim()
    assert.equal(phrase.split(/\s+/).length, 18)
    assert.notEqual(phrase, credentials.recovery)
    await modal.getByRole('button', { name: 'I saved the phrase' }).click()
    await expect(generated).toHaveCount(0)
    await screenshot('profile-recovery-acknowledged')
    await page.keyboard.press('Escape')
    await stop()
    await launch('profile-recovery-restart')
    await click('replacement-fixture.md')
    await expect(reader()).toContainText('Violet source after replacement.')
    await click('Close source')
    phases.push('Profile recovery rejects a wrong password, rotates and dismisses the new phrase, and preserves normal restart')
  }
  if (process.env.LOKLM_PROFILE_PASSWORD === '1') {
    await click('Settings')
    await click('Profile')
    const replacement = 'Synthetic-new-native-58!'
    const modal = settingsDialog()
    const submit = async (current, confirmation) => {
      await label('Current password').fill(current)
      await label('New password').fill(replacement)
      await label('Confirm password').fill(confirmation)
      await click('Save password')
    }
    await submit(credentials.password, 'Deliberately unmatched')
    await expect(modal.getByRole('alert')).toContainText('New passwords do not match')
    await submit('Deliberately incorrect', replacement)
    await expect(modal.getByRole('alert')).toContainText('Current password is incorrect')
    await submit(credentials.password, replacement)
    await expect(modal.getByRole('status')).toContainText('Password changed')
    await expect(label('Current password')).toHaveValue('')
    await screenshot('profile-password-change')
    await page.keyboard.press('Escape')
    unlockPassword = replacement
    await stop()
    await launch('password-restart')
    await click('replacement-fixture.md')
    await expect(reader()).toContainText('Violet source after replacement.')
    await click('Close source')
    phases.push('Profile password rotation rejects invalid inputs and preserves the encrypted workspace after restart')
  }
  await stop()
  assert.deepEqual(await readFile(join(original, 'loklm.vault')), await readFile(originalVault))
  assert.deepEqual(await readFile(join(workspace, 'meta.db')), await readFile(join(fixture, 'original-meta.db')))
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
  await writeFile(join(output, 'result.json'), JSON.stringify({ sha256, phases, errors, external, pickerReceipts, modelReceipts, failure }, null, 2) + '\n')
}
