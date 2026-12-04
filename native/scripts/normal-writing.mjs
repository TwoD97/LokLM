// Actual native app/backend negatives; explicit in-page Writing/clipboard adapters
// cover renderer success and late replies without loading a model or OS clipboard.
import {chromium,expect} from 'file:///C:/Users/2D-Base/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_WRITING_SUPERVISED,'1')
const [buildDir,output]=process.argv.slice(2).map(p=>resolve(p))
await mkdir(output)
const build=JSON.parse(await readFile(join(buildDir,'result.json'),'utf8'))
assert.equal(build.state,'passed')
const hash=b=>createHash('sha256').update(b).digest('hex')
const exe=join(buildDir,'loklm-native.exe')
assert.equal(hash(await readFile(exe)),build.executable.sha256)
const fixture=resolve('native/crates/core/tests/fixtures')
const credentials=JSON.parse(await readFile(join(fixture,'synthetic-credentials.json'),'utf8'))
const originals=await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n))))
const vault=join(output,'vault')
await mkdir(join(vault,'workspaces','ws-1'),{recursive:true})
await copyFile(join(fixture,'original-v6.vault'),join(vault,'loklm.vault'))
await copyFile(join(fixture,'original-meta.db'),join(vault,'workspaces','ws-1','meta.db'))
let child,browser,page,launches=0
const errors=[],phases=[],external=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
const click=name=>page.getByRole('button',{name,exact:true}).click()
const source=()=>page.getByRole('textbox',{name:'Your text',exact:true})
const outputText=()=>page.locator('.writing-view__output')
const alert=()=>page.locator('.writing-view [role=alert]')
async function unlock(){
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await click('Unlock')
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  await click('Writing')
  await expect(source()).toBeVisible()
}
async function launch(){
  const webview=join(output,`webview-${++launches}`)
  child=spawn(exe,[],{cwd:buildDir,windowsHide:true,stdio:'ignore',env:{...process.env,
    LOKLM_NATIVE_DATA_DIR:vault,WEBVIEW2_USER_DATA_FOLDER:webview,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}})
  let port
  for(let start=Date.now();Date.now()-start<45000;){
    assert.equal(child.exitCode,null)
    try{port=Number((await readFile(join(webview,'EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}
    await new Promise(r=>setTimeout(r,100))
  }
  assert.ok(port)
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0]
  page.on('pageerror',e=>errors.push(e.message))
  page.on('request',r=>{if(/^https?:/.test(r.url())&&!['tauri.localhost','ipc.localhost'].includes(new URL(r.url()).hostname))external.push(new URL(r.url()).origin)})
  await unlock()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Native app did not close gracefully')
}
async function installAdapter(){
  await page.evaluate(()=>{
    const probe={mode:'success',calls:[],copyMode:'success',copies:[],release:null,rejectCopy:null,
      text:'  **Original-style rewrite** 😀\n<script>window.__writingExecuted=true</script>  '}
    const realFetch=window.fetch
    window.fetch=async function(resource,options){
      let input
      if(String(resource).endsWith('/dispatch')&&typeof options?.body==='string'){
        try{input=JSON.parse(options.body).input}catch{}
      }
      if(input?.action!=='write_text')return realFetch.call(this,resource,options)
      probe.calls.push(input)
      const mode=probe.mode
      if(mode==='pending')await new Promise(resolve=>{probe.release=resolve})
      const failed=mode==='failure'
      return new Response(JSON.stringify(failed?'Synthetic writing failure':{
        writing:{text:probe.text,mode:input.mode,detected:'en'},epoch:0
      }),{status:200,headers:{'content-type':'application/json','tauri-response':failed?'error':'ok'}})
    }
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText(text){
      probe.copies.push(text)
      if(probe.copyMode==='throw')throw new Error('Synthetic synchronous denial')
      if(probe.copyMode==='reject')return Promise.reject(new Error('Synthetic denied permission'))
      if(probe.copyMode==='pending')return new Promise((_,reject)=>{probe.rejectCopy=reject})
      return Promise.resolve()
    }}})
    window.__writingProbe=probe
  })
}
try{
  await launch()
  const before=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId})
  const organizer=await invoke({action:'organizer_list'})
  await expect(page.getByRole('tab')).toHaveCount(6)
  await expect(page.getByRole('button',{name:'Rewrite',exact:true})).toBeDisabled()
  await source().fill('\uFEFF');await expect(page.getByRole('button',{name:'Rewrite',exact:true})).toBeDisabled()
  await source().fill('\u0085');await expect(page.getByRole('button',{name:'Rewrite',exact:true})).toBeEnabled()
  await assert.rejects(invoke({action:'write_text',text:'\uFEFF',mode:'improve'}),/empty/)
  await assert.rejects(invoke({action:'write_text',text:'A normal sentence.',mode:'improve'}),/model_not_ready/)
  await assert.rejects(invoke({action:'write_text',text:'A normal sentence.',mode:'invalid'}))
  const draft='Hello team, this is a synthetic draft with no private information.'
  await source().fill(draft);await click('Rewrite')
  await expect(alert()).toContainText('Load the generation model in Settings')
  await expect(source()).toHaveValue(draft)
  phases.push('real-backend-empty-readiness-invalid-mode-and-draft-preservation')
  await installAdapter()
  for(const name of ['Improve','Formal','Casual','Concise','Expand','Simplify']){
    await page.getByRole('tab',{name,exact:true}).click()
    await expect(page.getByRole('tab',{name,exact:true})).toHaveAttribute('aria-selected','true')
    await click('Rewrite')
    await expect(outputText()).toContainText('Original-style rewrite')
    assert.equal(await outputText().textContent(),await page.evaluate(()=>window.__writingProbe.text))
    const last=await page.evaluate(()=>window.__writingProbe.calls.at(-1))
    assert.equal(last.text,draft);assert.equal(last.mode,name.toLowerCase())
  }
  assert.equal(await page.evaluate(()=>Boolean(window.__writingExecuted)),false)
  await click('Copy rewrite')
  await expect(page.getByRole('button',{name:'Copy rewrite',exact:true})).toHaveText('Copied')
  assert.deepEqual(await page.evaluate(()=>window.__writingProbe.copies),[await page.evaluate(()=>window.__writingProbe.text)])
  for(const mode of ['throw','reject']){
    await page.evaluate(mode=>window.__writingProbe.copyMode=mode,mode);await click('Copy rewrite')
    await expect(alert()).toContainText('Could not copy')
  }
  await page.evaluate(()=>window.__writingProbe.mode='failure');await click('Rewrite')
  await expect(alert()).toContainText('Synthetic writing failure')
  await expect(outputText()).toContainText('Original-style rewrite')
  phases.push('adapter-six-mode-success-exact-literal-output-copy-and-failure-preserve-result')
  await source().fill(draft+' New text.');await expect(outputText()).toContainText('appears here')
  await expect(alert()).toHaveCount(0)
  await page.evaluate(()=>{window.__writingProbe.mode='pending';window.__writingProbe.release=null})
  await click('Rewrite');await expect(page.getByRole('button',{name:'Rewriting…',exact:true})).toBeDisabled()
  await expect(source()).toHaveAttribute('readonly','')
  await expect.poll(()=>page.evaluate(()=>Boolean(window.__writingProbe.release))).toBe(true)
  await click('Cancel');await expect(page.getByRole('button',{name:'Rewrite',exact:true})).toBeEnabled()
  await page.evaluate(()=>window.__writingProbe.release())
  await expect(outputText()).toContainText('appears here')
  await expect(source()).toHaveValue(draft+' New text.')
  phases.push('adapter-pending-cancel-late-result-retired-draft-kept')
  await page.evaluate(()=>window.__writingProbe.mode='success');await click('Rewrite')
  await expect(outputText()).toContainText('Original-style rewrite')
  for(const theme of ['light','dark']){
    await click('Settings');await page.getByLabel('Theme',{exact:true}).selectOption(theme);await click('Save settings')
    await expect(page.locator('html')).toHaveAttribute('data-theme',theme);await page.keyboard.press('Escape')
    await page.screenshot({path:join(output,`writing-${theme}.png`),fullPage:true,animations:'disabled'})
  }
  await page.evaluate(()=>window.__writingProbe.copyMode='pending');await click('Copy rewrite')
  await click('Library');await click('Writing');await page.evaluate(()=>window.__writingProbe.rejectCopy(new Error('Late denial')))
  await expect(alert()).toHaveCount(0)
  await click('Copy rewrite');await click('Lock')
  await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  await page.evaluate(()=>window.__writingProbe.rejectCopy(new Error('Locked denial')))
  assert.equal(await page.locator('body').textContent().then(x=>x.includes(draft)),false)
  await close();await launch()
  await expect(source()).toHaveValue('');await expect(outputText()).toContainText('appears here')
  const after=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId})
  assert.deepEqual(after.conversation_page,before.conversation_page)
  assert.deepEqual((await invoke({action:'organizer_list'})).organizer,organizer.organizer)
  const status=await invoke({action:'status'});assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false});assert.equal(status.gpu.inventory_current,false)
  await click('Lock');await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  await assert.rejects(invoke({action:'write_text',text:draft,mode:'improve'}))
  phases.push('copy-late-errors-navigation-lock-restart-ephemeral-text-real-locked-backend-no-model')
  await close()
  assert.deepEqual(errors,[])
  assert.deepEqual(external,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,external,executable:build.executable,source:build.source_sha256,originalFixtureHashes:originals.map(hash),scope:'Real normal native backend readiness/empty/lock/invalid-mode checks. Positive Writing results and clipboard use disclosed in-page adapters; no model quality, GPU execution or OS clipboard proof. Screenshots require inspection.'},null,2))
}catch(error){
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors,external},null,2))
  if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
