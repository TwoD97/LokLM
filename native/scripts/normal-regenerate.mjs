// Normal executable and copied original synthetic vault. No model/provider mock.
// IPC barriers delay real completed responses to exercise cancellation ordering.
import {chromium,expect} from '@playwright/test'
import assert from 'node:assert/strict'
import {spawn,execFileSync} from 'node:child_process'
import {copyFile,mkdir,mkdtemp,readFile,rm,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'native-regenerate-'))
const fixture=resolve('native/crates/core/tests/fixtures')
const credentials=JSON.parse(await readFile(join(fixture,'synthetic-credentials.json'),'utf8'))
const originals=await Promise.all(['original-v6.vault','original-meta.db'].map(name=>readFile(join(fixture,name))))
await mkdir(join(profile,'vault','workspaces','ws-1'),{recursive:true})
await copyFile(join(fixture,'original-v6.vault'),join(profile,'vault','loklm.vault'))
await copyFile(join(fixture,'original-meta.db'),join(profile,'vault','workspaces','ws-1','meta.db'))
const exe=resolve('native/target/release/loklm-native.exe'),bytes=await readFile(exe)
const hash=buffer=>createHash('sha256').update(buffer).digest('hex')
const manifest=process.env.LOKLM_NATIVE_BUILD_MANIFEST
if(!manifest)throw new Error('Set LOKLM_NATIVE_BUILD_MANIFEST to the newly built normal executable manifest')
const build=JSON.parse(await readFile(manifest,'utf8'))
assert.equal(build.normalExecutable,true);assert.equal(hash(bytes),build.sha256)
let child,browser,page;const errors=[],phases=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
const state=async()=> (await invoke({action:'refresh_workspace',workspace:credentials.workspaceId})).conversation_page
const rows=()=>page.locator('.native-message-content')
const regen=()=>page.getByRole('button',{name:'Regenerate',exact:true})
async function unlock(){
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await expect(page.getByLabel('Workspace',{exact:true})).toBeVisible({timeout:30000})
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  await page.getByRole('button',{name:'Chat',exact:true}).click()
}
async function launch(){
  await rm(join(profile,'webview','EBWebView','DevToolsActivePort'),{force:true})
  child=spawn(exe,[],{windowsHide:true,env:{...process.env,LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'},stdio:'ignore'})
  let port;const deadline=Date.now()+45000
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await new Promise(r=>setTimeout(r,100))}
  if(!port)throw new Error('No WebView2 debug endpoint')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>errors.push(e.message))
  await page.getByLabel('Password',{exact:true}).waitFor({timeout:30000});await unlock()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  if(child&&child.exitCode===null){child.kill();throw new Error('Native process did not close gracefully')}
}
async function send(question,count){
  await page.getByLabel('Message',{exact:true}).fill(question)
  await page.getByRole('button',{name:'Send',exact:true}).click()
  await expect(rows()).toHaveCount(count);await expect(regen()).toBeEnabled()
}
async function selectChat(name){
  await page.getByRole('button',{name:'History',exact:true}).click()
  await page.getByLabel('Conversation history').getByRole('button',{name:new RegExp(name)}).click()
  await expect(page.locator('.chat__header-title')).toHaveText(name)
}
async function gate(action){
  await page.evaluate(action=>{
    if(!window.__regenerationProbe){
      // Tauri's invoke property is deliberately immutable. Delay the real
      // custom-protocol fetch response, preserving its body/status/callbacks.
      const real=window.fetch
      const probe={events:[],gate:null}
      const wrapped=async function(resource,options){
        let input
        if(String(resource).endsWith('/dispatch')&&typeof options?.body==='string'){
          try{input=JSON.parse(options.body).input}catch{}
        }
        const held=input?.action===probe.gate?.action?probe.gate:null
        if(held)probe.gate=null
        if(input)probe.events.push(input.action)
        const result=await real.call(this,resource,options)
        if(held){
          held.ok=result.headers.get('Tauri-Response')==='ok'
          held.reached=true;await held.wait
        }
        return result
      }
      window.fetch=wrapped
      if(window.fetch!==wrapped)throw new Error('Real IPC timing barrier could not be installed')
      window.__regenerationProbe=probe
    }
    const held={action,reached:false};held.wait=new Promise(resolve=>held.release=resolve)
    window.__regenerationProbe.gate=held;window.__regenerationProbe.held=held
  },action)
}
const reached=async()=>{
  await page.waitForFunction(()=>window.__regenerationProbe.held.reached)
  assert.equal(await page.evaluate(()=>window.__regenerationProbe.held.ok),true,'Expected real successful IPC response at barrier')
}
const release=()=>page.evaluate(()=>window.__regenerationProbe.held.release())
const eventCounts=()=>page.evaluate(()=>{
  const events=window.__regenerationProbe?.events??[]
  return {deletes:events.filter(e=>e==='delete_latest_turn').length,asks:events.filter(e=>e==='ask').length}
})
try{
  await launch();await page.getByRole('button',{name:'New chat',exact:true}).click()
  await expect(rows()).toHaveCount(0)
  await page.getByRole('button',{name:'Rename',exact:true}).click()
  await page.getByLabel('Conversation title').fill('Regeneration acceptance')
  await page.getByRole('button',{name:'Save title',exact:true}).click()
  const first='zzzxregenerationprefix9172',second='zzzxregenerationlast8291'
  await send(first,2);await send(second,4)
  const before=await state()
  await regen().click();await expect(regen()).toBeEnabled()
  const regenerated=await state()
  assert.deepEqual(regenerated.messages.slice(0,2),before.messages.slice(0,2))
  assert.equal(regenerated.messages.length,4);assert.equal(regenerated.messages[2].content,second)
  assert.ok(regenerated.messages[2].id>before.messages[3].id)
  assert.ok(regenerated.messages[3].id>regenerated.messages[2].id)
  assert.deepEqual((await invoke({action:'status'})).models,{generator:false,embedding:false,reranker:false})
  await regen().hover();await page.screenshot({path:join(out,'regenerate-original-action.png'),fullPage:true,animations:'disabled'})
  phases.push('real-no-hit-regeneration-replaces-only-final-pair-preserves-prefix-no-model-loaded')

  // A real out-of-band backend request appends history unseen by the renderer.
  await page.evaluate(async({workspace,conversation})=>{
    const stream=new window.__TAURI__.core.Channel();stream.onmessage=()=>{}
    await window.__TAURI__.core.invoke('dispatch',{input:{action:'ask',workspace,conversation,query:'zzzxunseenexchange2219',language:'en',stream}})
  },{workspace:credentials.workspaceId,conversation:before.conversation.id})
  const unseen=await state();assert.equal(unseen.messages.length,6)
  await regen().click();await expect(page.getByRole('alert')).toContainText('Conversation changed')
  await expect(rows()).toHaveCount(6);assert.deepEqual((await state()).messages,unseen.messages)
  phases.push('unseen-later-exchange-rejected-and-durable-history-reloaded')

  // Stop while the real read response is held: no deletion/send may start.
  await gate('refresh_workspace');await regen().click();await reached()
  const readCounts=await eventCounts()
  await expect(regen()).toBeDisabled();await expect(page.getByRole('button',{name:'New chat',exact:true})).toBeDisabled()
  await page.getByRole('button',{name:'Cancel',exact:true}).click();await release()
  await expect(regen()).toBeEnabled();assert.deepEqual((await state()).messages,unseen.messages)
  assert.deepEqual(await eventCounts(),readCounts)
  phases.push('cancel-during-read-preserves-all-messages-and-blocks-new-chat')

  // Stop after real atomic deletion but before its response reaches the UI.
  await gate('delete_latest_turn');const deleteCounts=await eventCounts()
  await regen().click();await reached()
  // Programmatic duplicate click still goes through the actual disabled control.
  await regen().evaluate(element=>element.click())
  await page.getByLabel('Message',{exact:true}).fill('Concurrent draft must not send')
  await expect(page.getByRole('button',{name:'Send',exact:true})).toBeDisabled()
  await page.getByRole('button',{name:'Cancel',exact:true}).click();await release()
  await expect(rows()).toHaveCount(4);await expect(regen()).toBeEnabled()
  await expect(page.getByLabel('Message',{exact:true})).toHaveValue('zzzxunseenexchange2219')
  assert.deepEqual((await state()).messages,unseen.messages.slice(0,4))
  assert.deepEqual(await eventCounts(),{deletes:deleteCounts.deletes+1,asks:deleteCounts.asks})
  await page.screenshot({path:join(out,'regenerate-cancel-restored-question.png'),fullPage:true,animations:'disabled'})
  phases.push('cancel-after-commit-restores-question-without-resend-duplicate-and-send-blocked')

  const prefix=await state()
  const wrong=await invoke({action:'delete_latest_turn',workspace:999,conversation:prefix.conversation.id,user_message:prefix.messages[2].id,assistant_message:prefix.messages[3].id,revision:prefix.revision}).then(()=>false,()=>true)
  assert.equal(wrong,true);assert.deepEqual((await state()).messages,prefix.messages)
  await gate('refresh_workspace');const lockCounts=await eventCounts()
  await regen().click();await reached();await page.getByRole('button',{name:'Lock',exact:true}).click()
  await expect(page.getByLabel('Password',{exact:true})).toBeVisible();await release()
  await expect(rows()).toHaveCount(0);assert.deepEqual(await eventCounts(),lockCounts)
  const denied=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId}).then(()=>false,()=>true)
  assert.equal(denied,true)
  await unlock();await selectChat('Regeneration acceptance')
  await expect(page.getByLabel('Message',{exact:true})).toHaveValue('')
  assert.deepEqual((await state()).messages,prefix.messages)
  phases.push('wrong-workspace-denied-lock-retires-pending-read-and-draft-without-deletion')

  await close();await launch();await selectChat('Regeneration acceptance')
  assert.deepEqual((await state()).messages,prefix.messages)
  await selectChat('Synthetic citations');await expect(rows().last()).toHaveText('ALPHA-47 [1]')
  await expect(page.getByText('Saved sources',{exact:true})).toBeVisible()
  assert.deepEqual(await readFile(join(fixture,'original-v6.vault')),originals[0])
  assert.deepEqual(await readFile(join(fixture,'original-meta.db')),originals[1]);assert.deepEqual(errors,[])
  phases.push('restart-preserves-prefix-original-conversation-citations-and-fixture-bytes')
  await writeFile(join(out,'normal-regenerate-result.json'),JSON.stringify({passed:true,synthetic:true,normalExecutable:true,exe,bytes:bytes.length,sha256:hash(bytes),harnessSha256:hash(await readFile(new URL(import.meta.url))),source:build.sourceCommit,acceptanceCheckout:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),phases,errors,profile,scope:'Normal no-model refusal workflow plus real-backend IPC response barriers for deterministic races. No fake provider. GPU generated answers, streamed cancellation and renderer performance remain untested.'},null,2))
}catch(error){if(page&&!page.isClosed())await page.screenshot({path:join(out,'normal-regenerate-failure.png'),fullPage:true,animations:'disabled'}).catch(()=>{});throw error}finally{await close()}
