// Prepared normal-executable Copy acceptance; run with node --import tsx.
// In-page clipboard adapter only: never reads or writes the OS clipboard.
import {chromium,expect} from '@playwright/test'
import assert from 'node:assert/strict'
import {spawn,execFileSync} from 'node:child_process'
import {copyFile,mkdir,mkdtemp,readFile,rm,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
import {AuthService} from '../../src/main/services/auth/AuthService.ts'

const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'native-message-copy-'))
const fixture=resolve('native/crates/core/tests/fixtures')
const credentials=JSON.parse(await readFile(join(fixture,'synthetic-credentials.json'),'utf8'))
const originals=await Promise.all(['original-v6.vault','original-meta.db'].map(name=>readFile(join(fixture,name))))
await mkdir(join(profile,'vault','workspaces','ws-1'),{recursive:true})
await copyFile(join(fixture,'original-v6.vault'),join(profile,'vault','loklm.vault'))
await copyFile(join(fixture,'original-meta.db'),join(profile,'vault','workspaces','ws-1','meta.db'))
// Add bounded synthetic messages through the original encrypted-store API.
const auth=new AuthService(join(profile,'vault'))
let raw,seedId
try{
  await auth.login(credentials.password)
  const db=await auth.getWorkspaceDb(credentials.workspaceId)
  const doc=(await db.listDocuments())[0]
  const chunk=(await db.listChunksForDocument(doc.id))[0]
  const seed=await db.createConversation('Copy acceptance',[]);seedId=seed.id
  await db.appendMessage(seed.id,'user','Synthetic copy question')
  raw=`**Grüße 🌍** [doc:${doc.id}, chunk:${chunk.id}]\n\n\`literal [2]\`\n<em>source</em>`
  const answer=await db.appendMessage(seed.id,'assistant',raw)
  await db.persistCitations(answer.id,[{chunk_id:chunk.id,score:0.75}])
  await db.appendMessage(seed.id,'assistant','')
  await db.appendMessage(seed.id,'assistant','  \n\t')
}finally{await auth.lock()}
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
async function selectChat(name){
  await page.getByRole('button',{name:'History',exact:true}).click()
  await page.getByLabel('Conversation history').getByRole('button',{name:new RegExp(name)}).click()
  await expect(page.locator('.chat__header-title')).toHaveText(name)
}
const copies=()=>page.getByRole('button',{name:'Copy',exact:true})
const failure='Could not copy. Select the message to copy it manually.'
async function mode(value){await page.evaluate(value=>window.__copyProbe.mode=value,value)}
const calls=()=>page.evaluate(()=>window.__copyProbe.calls)
const settle=()=>page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))))
async function installProbe(){
  await page.evaluate(()=>{
    const probe={mode:'resolve',calls:[],reject:null,holdAsk:false,reached:false,release:null}
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText(content){
      probe.calls.push(content)
      if(probe.mode==='throw')throw new Error('Synthetic synchronous clipboard denial')
      if(probe.mode==='reject')return Promise.reject(new Error('Synthetic clipboard denial'))
      if(probe.mode==='pending')return new Promise((_,reject)=>{probe.reject=reject})
      return Promise.resolve()
    }}})
    const real=window.fetch
    window.fetch=async function(resource,options){
      let action
      if(String(resource).endsWith('/dispatch')&&typeof options?.body==='string'){
        try{action=JSON.parse(options.body).input?.action}catch{}
      }
      const held=action==='ask'&&probe.holdAsk
      if(held)probe.holdAsk=false
      const result=await real.call(this,resource,options)
      if(held){probe.reached=true;await new Promise(resolve=>{probe.release=resolve})}
      return result
    }
    window.__copyProbe=probe
  })
}
try{
  await launch();await selectChat('Copy acceptance');await installProbe()
  const before=await state();assert.equal(before.conversation.id,seedId)
  await expect(rows()).toHaveCount(4);await expect(copies()).toHaveCount(2)
  await expect(regen()).toHaveCount(1)
  await copies().first().click();assert.deepEqual(await calls(),[raw])
  await copies().last().click();assert.deepEqual(await calls(),[raw,'  \n\t'])
  // Keyboard activation exercises the real native button handler too.
  await copies().first().focus();await page.keyboard.press('Enter')
  await expect.poll(async()=> (await calls()).length).toBe(3)
  assert.equal((await calls())[2],raw)
  assert.deepEqual((await state()).messages,before.messages)
  await copies().first().hover()
  await page.screenshot({path:join(out,'message-copy-light.png'),fullPage:true,animations:'disabled'})
  phases.push('raw-markdown-canonical-citations-unicode-whitespace-copy-keyboard-no-history-mutation')

  for(const denial of ['reject','throw']){
    await mode(denial);await copies().first().click()
    await expect(page.getByRole('alert')).toHaveText(failure)
    await selectChat('Copy acceptance') // Existing navigation clears prior errors.
  }
  phases.push('promise-rejection-and-synchronous-unavailable-api-show-original-failure-text')

  await mode('pending');await copies().first().click()
  await page.getByRole('button',{name:'New chat',exact:true}).click()
  await expect(rows()).toHaveCount(0)
  await selectChat('Copy acceptance') // Even returning to the same ID retires the old write.
  await page.evaluate(()=>window.__copyProbe.reject(new Error('Late synthetic failure')))
  await settle()
  await expect(page.getByRole('alert')).toHaveCount(0)
  assert.deepEqual((await state()).messages,before.messages)
  phases.push('copy-does-not-own-composer-or-block-navigation-late-failure-retired')

  // Hold a real no-hit Ask response: saved history stays copyable while the
  // provisional UI is present, and provisional rows never gain Copy controls.
  await mode('resolve');await page.evaluate(()=>{window.__copyProbe.holdAsk=true})
  await page.getByLabel('Message',{exact:true}).fill('zzzxcopyunmatched99173')
  await page.getByRole('button',{name:'Send',exact:true}).click()
  await page.waitForFunction(()=>window.__copyProbe.reached)
  await expect(rows()).toHaveCount(6);await expect(copies()).toHaveCount(2)
  await expect(copies().first()).toBeEnabled();await copies().first().click()
  assert.equal((await calls()).at(-1),raw)
  await page.evaluate(()=>window.__copyProbe.release())
  await expect(regen()).toBeEnabled();await expect(copies()).toHaveCount(3)
  phases.push('completed-history-copy-available-during-real-pending-ask-no-provisional-copy')

  await page.getByRole('button',{name:'Settings',exact:true}).click()
  await page.getByLabel('Theme',{exact:true}).selectOption('dark')
  await page.getByRole('button',{name:'Save settings',exact:true}).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme','dark');await page.keyboard.press('Escape')
  await copies().first().focus()
  await page.screenshot({path:join(out,'message-copy-dark-focus.png'),fullPage:true,animations:'disabled'})
  await mode('pending');await copies().first().click()
  await page.getByRole('button',{name:'Lock',exact:true}).click()
  await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  await page.evaluate(()=>window.__copyProbe.reject(new Error('Late locked failure')))
  await settle()
  await expect(copies()).toHaveCount(0);await expect(page.getByRole('alert')).toHaveCount(0)
  await unlock();await selectChat('Copy acceptance');await expect(copies()).toHaveCount(3)
  await expect(page.getByRole('alert')).toHaveCount(0)
  assert.deepEqual((await state()).messages.slice(0,4),before.messages)
  assert.deepEqual((await invoke({action:'status'})).models,{generator:false,embedding:false,reranker:false})
  await selectChat('Synthetic citations');await expect(copies()).toHaveCount(1)
  await mode('resolve');await copies().click();assert.equal((await calls()).at(-1),'ALPHA-47 [1]')
  assert.deepEqual(await readFile(join(fixture,'original-v6.vault')),originals[0])
  assert.deepEqual(await readFile(join(fixture,'original-meta.db')),originals[1]);assert.deepEqual(errors,[])
  phases.push('lock-clears-copy-controls-and-late-errors-original-legacy-text-and-fixtures-preserved')
  await writeFile(join(out,'normal-message-copy-result.json'),JSON.stringify({passed:true,synthetic:true,normalExecutable:true,exe,bytes:bytes.length,sha256:hash(bytes),harnessSha256:hash(await readFile(new URL(import.meta.url))),source:build.sourceCommit,acceptanceCheckout:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),phases,errors,profile,scope:'Actual normal UI with an explicitly injected in-page clipboard writer and delayed real no-hit Ask response. No OS clipboard read/write, model, GPU or microphone. Actual WebView OS clipboard permission/success remains a separate manual gate.'},null,2))
}catch(error){if(page&&!page.isClosed())await page.screenshot({path:join(out,'normal-message-copy-failure.png'),fullPage:true,animations:'disabled'}).catch(()=>{});throw error}finally{await close()}
