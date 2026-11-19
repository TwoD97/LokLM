// SUPERSEDED CPU preparation: do not run under the binding GPU inference gate.
// Adapt to verified GPU load evidence after scoped implementation approval.
// Explicitly scheduled real CPU-model acceptance. Synthetic data only; never
// discovers model paths, modifies an existing vault, or contacts model services.
import {chromium,expect} from '@playwright/test'
import {spawn} from 'node:child_process'
import {createHash} from 'node:crypto'
import {mkdir,mkdtemp,readFile,writeFile} from 'node:fs/promises'
import {resolve,join} from 'node:path'
import assert from 'node:assert/strict'

assert.equal(process.env.LOKLM_TEST_GENERATION,'1','Separate model/native slot required; explicitly set LOKLM_TEST_GENERATION=1')
assert.ok(process.env.LOKLM_TEST_MODELS_DIR,'Explicit existing model directory required; no discovery')
const manifestPath=process.env.LOKLM_NATIVE_BUILD_MANIFEST??'docs/migration/evidence/windows-integrated-executable.json'
const build=JSON.parse(await readFile(manifestPath,'utf8'))
const exe=resolve(build.uiTestExecutable)
const digest=bytes=>createHash('sha256').update(bytes).digest('hex')
assert.equal(digest(await readFile(exe)),build.uiTestSha256,'Picker-adapter executable differs from manifest')
const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'native-ui-checked-model-'))
const source=join(profile,'Synthetic-library.md')
const sourceBytes=Buffer.from('# Synthetic library / Synthetische Bibliothek\n\nLIBRARYCODE47: The synthetic library access code is ALPHA-47. Der synthetische Bibliothekscode lautet ALPHA-47. The library opens at 09:00. Die Bibliothek öffnet um 09:00.\n')
await writeFile(source,sourceBytes)
const password='Synthetic-model-acceptance-47!'
const child=spawn(exe,[],{windowsHide:true,stdio:'ignore',env:{...process.env,
  LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),LOKLM_NATIVE_TEST_PICK_FILE:source,
  LOKLM_NATIVE_TEST_MODELS_DIR:process.env.LOKLM_TEST_MODELS_DIR,
  WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}})
let browser,page,failure
const phases=[],errors=[],external=[],answers=[]
const sleep=ms=>new Promise(r=>setTimeout(r,ms))
const button=name=>page.getByRole('button',{name,exact:true})
const ipc=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
const idle=()=>expect(page.locator('.native-feedback')).not.toContainText('Working…',{timeout:600000})
const fresh=async()=>{await button('New chat').click();await expect(page.locator('.native-message-content')).toHaveCount(0)}
async function send(query,language='en'){
  await page.getByLabel('Answer language').selectOption(language)
  await page.getByLabel('Message',{exact:true}).fill(query)
  await button('Send').click()
}
async function completed(count){
  await idle()
  await expect(page.locator('.native-message-content')).toHaveCount(count,{timeout:600000})
  await expect(page.locator('.native-message-content').last()).toContainText('ALPHA-47')
  const value=await ipc({action:'refresh_workspace',workspace:1})
  const saved=value.conversation_page.messages.at(-1)
  assert.equal(saved.role,'assistant');assert.ok(saved.citations.length>0)
  assert.ok(saved.hits.length>0);assert.ok(!saved.content.includes('<think>'))
  answers.push({content:saved.content,citations:saved.citations})
  return value
}
try{
  let port;const deadline=Date.now()+45000
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await sleep(100)}
  assert.ok(port,'No WebView debug endpoint')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0]
  page.on('pageerror',e=>errors.push(e.message))
  page.on('request',r=>{if(/^https?:/.test(r.url())&&!r.url().includes('tauri.localhost')&&!r.url().includes('ipc.localhost'))external.push(r.url())})
  await page.getByLabel('Display name').fill('Synthetic model acceptance')
  await page.getByLabel('Password',{exact:true}).fill(password)
  await button('Create encrypted vault').click();await button('I saved the phrase').click({timeout:30000})
  await page.getByText('New workspace',{exact:true}).click()
  await page.getByLabel('New workspace name').fill('Synthetic model sources')
  await button('Create workspace').click();await button('Import document').click()
  await expect(page.locator('.native-document-link')).toHaveCount(1,{timeout:30000})
  await button('Settings').click();await button('System').click()
  await button('Load Qwen3.5-4B').click()
  await expect(page.getByRole('dialog',{name:'Settings',exact:true})).toContainText('Model ready on CPU',{timeout:300000})
  await page.keyboard.press('Escape')
  const status=await ipc({action:'status'})
  assert.equal(status.models.generator,true)
  assert.equal(status.models.embedding,false);assert.equal(status.models.reranker,false)
  phases.push('hash-admitted-Qwen4B-CPU-only-no-embedding-or-reranker')

  await button('Chat').click();await fresh()
  await send('What is the LIBRARYCODE47 library access code?')
  await completed(2)
  await page.locator('.citation').first().click()
  await expect(page.locator('.cited-passage')).toContainText('ALPHA-47')
  await page.keyboard.press('Escape')
  phases.push('first-turn-UI-cited-answer-and-source-reader')
  await send('Repeat the LIBRARYCODE47 access code in one short sentence.')
  await completed(4)
  phases.push('history-turn-UI-cited-answer-persisted')
  await page.screenshot({path:join(out,'checked-model-chat.png'),fullPage:true,animations:'disabled'})

  // A separate synthetic conversation observes the actual public IPC route and
  // channel payloads. No hooks into private inference state or test-only provider.
  const checked=await page.evaluate(async()=>{
    const invoke=input=>window.__TAURI__.core.invoke('dispatch',{input})
    const fresh=await invoke({action:'create_conversation',workspace:1,name:'Checked German IPC'})
    const stream=new window.__TAURI__.core.Channel();const parts=[]
    stream.onmessage=part=>parts.push(part)
    const value=await invoke({action:'ask',workspace:1,conversation:fresh.conversation_page.conversation.id,
      query:'Wie lautet der LIBRARYCODE47 Bibliothekscode?',language:'de',stream})
    return {value,parts}
  })
  assert.equal(checked.value.answer_route,'checked-native-bounded128')
  assert.ok(checked.value.answer.includes('ALPHA-47'))
  assert.ok(checked.value.citations.length>0)
  assert.deepEqual(checked.parts,[checked.value.answer],'Checked channel must publish only the final validated answer once')
  answers.push({content:checked.value.answer,citations:checked.value.citations,route:checked.value.answer_route,publicChannelParts:checked.parts.length})
  phases.push('actual-checked-DE-IPC-route-final-only-single-public-emission')
  // Restore UI selection after direct IPC, then prove a clean ordinary UI turn.
  await fresh();await send('What is the LIBRARYCODE47 library access code?')
  await completed(2)
  phases.push('clean-request-after-checked-IPC')

  await fresh();await send('Explain the LIBRARYCODE47 access code and opening time with sources.')
  await expect(button('Cancel')).toBeVisible()
  await sleep(150)
  await expect(page.getByLabel('Workspace',{exact:true})).toBeDisabled()
  await button('Library').click();await expect(page.locator('.native-document-link')).toBeDisabled()
  await button('Cancel').click();await idle();await button('Chat').click()
  await expect(page.locator('.native-message-content').last()).toContainText('Answer interrupted.',{timeout:120000})
  const cancelled=await ipc({action:'refresh_workspace',workspace:1})
  assert.equal(cancelled.conversation_page.messages.at(-1).content,'_[Answer interrupted.]_')
  phases.push('cancel-inflight-request-empty-checked-partial-persisted-note-workspace-and-source-actions-disabled')

  await fresh();await send('Explain the LIBRARYCODE47 access code and opening time with sources.')
  await expect(button('Cancel')).toBeVisible();await sleep(150)
  await button('Lock').click();await expect(page.getByLabel('Password',{exact:true})).toBeVisible({timeout:120000})
  const denied=await ipc({action:'source',workspace:1,chunk_id:1}).then(()=>false,()=>true)
  assert.equal(denied,true)
  await sleep(2000);assert.ok(!(await page.locator('body').innerText()).includes('ALPHA-47'))
  await page.getByLabel('Password',{exact:true}).fill(password);await button('Unlock').click()
  await expect(page.getByLabel('Workspace',{exact:true})).toBeVisible({timeout:30000})
  await page.getByLabel('Workspace',{exact:true}).selectOption('1')
  const unlocked=await ipc({action:'status'});assert.equal(unlocked.models.generator,false)
  const histories=await ipc({action:'list_conversations',workspace:1,offset:0})
  const newest=histories.conversations.items[0]
  const lockedTurn=await ipc({action:'select_conversation',workspace:1,id:newest.id})
  assert.deepEqual(lockedTurn.conversation_page.messages.map(m=>m.role),['user'],'Revoked generation must not persist a late assistant')
  phases.push('lock-inflight-clears-UI-revokes-source-no-late-assistant-and-unloads-owned-model')

  // Removal happens only through the visible confirmation after generation has
  // settled; library guards above prevent the normal UI racing a generation.
  await button('Library').click();await page.locator('.native-document-link').click()
  await button('Remove from library').click();await button('Keep document').click()
  await button('Remove from library').click();await button('Confirm removal').click()
  await expect(page.locator('.native-document-link')).toHaveCount(0)
  assert.deepEqual(await readFile(source),sourceBytes)
  assert.equal(errors.length,0);assert.equal(external.length,0)
  phases.push('confirmed-removal-after-revocation-preserves-original-file')
}catch(error){failure=error}
finally{
  if(page&&!page.isClosed())await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})).catch(()=>{})
  if(child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),sleep(15000)])
  await browser?.close().catch(()=>{})
  if(child.exitCode===null){child.kill();failure??=new Error('Native process did not close gracefully')}
  await writeFile(join(out,'checked-model-ui-result.json'),JSON.stringify({passed:!failure,synthetic:true,pickerAdapter:true,
    source:build.uiTestSourceCommit,sha256:build.uiTestSha256,harnessSha256:digest(await readFile(new URL(import.meta.url))),
    sourceSha256:digest(sourceBytes),phases,answers,errors,external,
    failure:failure?.message,processExited:child.exitCode!==null,
    scope:'Real Qwen4B CPU with lexical retrieval and synthetic sources. UI first/history turns plus checked DE public IPC emission. Timed cancellation/lock phase is unclassified and may be prefill; does not prove every private/final decoder phase, dense/reranker parity, normal OS picker, performance or complete QA routing.'},null,2))
}
if(failure)throw failure
