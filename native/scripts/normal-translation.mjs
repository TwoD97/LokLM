// Actual native app/backend negatives; explicit in-page Translation/clipboard adapters
// cover renderer success and late replies without loading a model or OS clipboard.
import {chromium,expect} from 'file:///C:/Users/2D-Base/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_TRANSLATION_SUPERVISED,'1')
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
const errors=[],phases=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
const click=name=>page.getByRole('button',{name,exact:true}).click()
const source=()=>page.getByRole('textbox',{name:'Source text',exact:true})
const outputText=()=>page.locator('.translation-view__output')
const alert=()=>page.locator('.translation-view [role=alert]')
async function unlock(){
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await click('Unlock')
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr').first()).toBeVisible()
  await click('Translation')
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
  await unlock()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Native app did not close gracefully')
}

async function translate(input){
  return page.evaluate(async input=>{const stream=new window.__TAURI__.core.Channel(),progress=[];stream.onmessage=p=>progress.push(p);const value=await window.__TAURI__.core.invoke('dispatch',{input:{action:'translate_text',locale:'de-AT',...input,stream}});return {value,progress}},input)
}
async function adapter(){
  await page.evaluate(()=>{
    const probe={mode:'success',copyMode:'success',calls:[],copies:[],release:null,rejectCopy:null,holdAction:null,releaseAction:null,text:'**Uebersetzt** ALPHA-19 \u{1f600}\n<script>window.__translationExecuted=true</script>'},realFetch=window.fetch
    window.fetch=async function(resource,options){
      let body;if(String(resource).endsWith('/dispatch')&&typeof options?.body==='string'){try{body=JSON.parse(options.body)}catch{}}
      if(body?.input?.action===probe.holdAction){
        // Delay publication only: actual read/save must finish on the real backend.
        const response=await realFetch.call(this,resource,options)
        const bytes=await response.arrayBuffer()
        await new Promise(r=>probe.releaseAction=r)
        return new Response(bytes,{status:response.status,headers:response.headers})
      }
      if(body?.input?.action!=='translate_text')return realFetch.call(this,resource,options)
      if(probe.mode==='real')return realFetch.call(this,resource,options)
      probe.calls.push(body.input)
      // A real blank request sends actual 0/0 progress, without loading a model.
      // Nonblank translated output below is explicitly a synthetic UI adapter.
      const checked=await realFetch.call(this,resource,{...options,body:JSON.stringify({...body,input:{...body.input,text:''}})})
      if(checked.headers.get('tauri-response')!=='ok')return checked
      if(probe.mode==='pending')await new Promise(r=>probe.release=r)
      const failed=probe.mode==='failure'
      return new Response(JSON.stringify(failed?'Synthetic translation failure':{translation:{text:probe.text,detected:'en',sentences:2,ms:25}}),{status:200,headers:{'content-type':'application/json','tauri-response':failed?'error':'ok'}})
    }
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText(text){probe.copies.push(text);if(probe.copyMode==='throw')throw new Error('Synthetic denial');if(probe.copyMode==='reject')return Promise.reject(new Error('Synthetic denial'));if(probe.copyMode==='pending')return new Promise((_,reject)=>probe.rejectCopy=reject);return Promise.resolve()}}})
    window.__translationProbe=probe
  })
}
try{
  await launch()
  const before=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId}),original=before.documents[0]
  const initial=await invoke({action:'translation_document_text',workspace:credentials.workspaceId,document_id:original.id})
  await expect(page.getByLabel('Target language',{exact:true}).locator('option')).toHaveCount(65)
  await expect(page.getByRole('button',{name:'Translate',exact:true})).toBeDisabled()
  // Chat panel and Settings section follow the original placements; no model is loaded.
  await click('Chat')
  const assistant=(before.conversation_page?.messages??[]).filter(m=>m.role==='assistant'&&m.content)
  if(assistant.length){
    await page.getByRole('button',{name:'Translate',exact:true}).first().click()
    const panel=page.getByRole('region',{name:'Translate',exact:true})
    await expect(panel).toBeVisible();await expect(panel).toContainText('No language model is loaded');await expect(panel.getByLabel('Target language',{exact:true})).toHaveCount(0)
    await panel.getByRole('button',{name:'Close translation',exact:true}).click();await expect(panel).toHaveCount(0)
    phases.push('chat-translate-panel-no-model-hint-close')
  }else phases.push('chat-translate-panel-skipped-no-assistant-message-in-fixture')
  await click('Settings');await page.getByRole('button',{name:'Advanced',exact:true}).click()
  const settings=page.getByRole('dialog',{name:'Settings',exact:true});await expect(settings).toContainText('Translation');await expect(settings).toContainText('Not loaded')
  await page.keyboard.press('Escape');await click('Translation');await expect(source()).toBeVisible()
  phases.push('settings-translation-status-not-loaded')
  const empty=await translate({text:'\uFEFF \n',target:'de'})
  assert.equal(empty.value.translation.text,'\uFEFF \n');assert.equal(empty.value.translation.sentences,0);assert.deepEqual(empty.progress.map(p=>[p.completed,p.total]),[[0,0]])
  await assert.rejects(translate({text:'a',target:'unsupported'}),/Unsupported/)
  await assert.rejects(translate({text:'a'.repeat(200001),target:'de'}),/200,000/)
  await assert.rejects(translate({text:'The meeting ALPHA-19 is on Tuesday.',target:'de'}),/model_not_ready/)
  await assert.rejects(invoke({action:'translation_document_text',workspace:999999,document_id:original.id}))
  await assert.rejects(invoke({action:'save_translation',workspace:999999,title:'not-saved.txt',text:'not saved',target:'de'}))
  phases.push('real-empty-progress-target-size-model-readiness-workspace-boundaries')
  await adapter()
  await page.getByRole('tab',{name:'Document',exact:true}).click()
  await page.evaluate(()=>window.__translationProbe.holdAction='translation_document_text')
  await page.getByLabel('Translation document',{exact:true}).selectOption(String(original.id))
  await expect.poll(()=>page.evaluate(()=>Boolean(window.__translationProbe.releaseAction))).toBe(true)
  await click('Cancel');await expect(page.getByLabel('Translation document',{exact:true})).toHaveValue('')
  await page.evaluate(()=>{window.__translationProbe.holdAction=null;window.__translationProbe.releaseAction()})
  await expect(source()).toHaveValue('')
  await page.getByLabel('Translation document',{exact:true}).selectOption(String(original.id));await expect(source()).toHaveValue(initial.text)
  phases.push('real-document-read-delayed-publication-cancel-reselection')
  // Temporarily use the actual generation readiness path before enabling success.
  await page.evaluate(()=>window.__translationProbe.mode='real')
  await page.getByLabel('Target language',{exact:true}).selectOption('de');await click('Translate');await expect(alert()).toContainText('Load the generation model');await expect(source()).toHaveValue(initial.text)
  await page.evaluate(()=>window.__translationProbe.mode='success');await click('Translate');await expect(outputText()).toContainText('ALPHA-19')
  assert.equal(await outputText().textContent(),await page.evaluate(()=>window.__translationProbe.text));assert.equal(await page.evaluate(()=>Boolean(window.__translationExecuted)),false)
  await click('Copy translation');assert.deepEqual(await page.evaluate(()=>window.__translationProbe.copies),[await outputText().textContent()])
  await click('Save to workspace');await expect(page.locator('.translation-view__saved')).toContainText('Saved as');await expect(page.getByRole('button',{name:'Save to workspace',exact:true})).toBeDisabled()
  const afterSave=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId});assert.equal(afterSave.documents.length,before.documents.length+1)
  const saved=afterSave.documents.find(d=>!before.documents.some(b=>b.id===d.id));assert.match(saved.source_path,/^loklm-generated:/);assert.match(saved.title,/ \(de\)\.md$/)
  const savedText=await invoke({action:'translation_document_text',workspace:credentials.workspaceId,document_id:saved.id});assert.match(savedText.text,/ALPHA-19/)
  assert.deepEqual(await invoke({action:'translation_document_text',workspace:credentials.workspaceId,document_id:original.id}),initial)
  phases.push('real-indexed-source-new-generated-save-preserved-original-adapter-output')
  await click('Translate');await expect(page.getByRole('button',{name:'Save to workspace',exact:true})).toBeEnabled()
  await page.evaluate(()=>{window.__translationProbe.holdAction='save_translation';window.__translationProbe.releaseAction=null})
  await click('Save to workspace');await expect.poll(()=>page.evaluate(()=>Boolean(window.__translationProbe.releaseAction))).toBe(true)
  await click('Cancel');await expect(page.getByRole('button',{name:'Save another copy',exact:true})).toBeEnabled()
  await expect(page.getByRole('status').filter({hasText:'Saving was interrupted'})).toContainText('may already be saved')
  await page.evaluate(()=>{window.__translationProbe.holdAction=null;window.__translationProbe.releaseAction()})
  await expect(page.getByRole('button',{name:'Save another copy',exact:true})).toBeEnabled()
  const afterInterrupted=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId})
  assert.equal(afterInterrupted.documents.length,before.documents.length+2)
  assert.deepEqual(await invoke({action:'translation_document_text',workspace:credentials.workspaceId,document_id:original.id}),initial)
  phases.push('real-save-committed-before-cancel-visible-uncertainty-no-automatic-retry')
  await page.getByRole('tab',{name:'Text',exact:true}).click();const draft='Translate ALPHA-19 at 10:30. Keep **Markdown**.';await source().fill(draft)
  await page.evaluate(()=>{window.__translationProbe.mode='pending';window.__translationProbe.release=null});await click('Translate')
  await expect.poll(()=>page.evaluate(()=>Boolean(window.__translationProbe.release))).toBe(true)
  await expect(page.locator('.translation-view__controls [role=status]')).toHaveText('0 of 0 sections translated')
  await click('Stop');await expect(page.getByRole('button',{name:'Translate',exact:true})).toBeEnabled();await page.evaluate(()=>window.__translationProbe.release())
  await expect(source()).toHaveValue(draft);await expect(outputText()).toContainText('appears here');phases.push('real-blank-progress-adapter-cancel-late-result-retired')
  await page.evaluate(()=>window.__translationProbe.mode='success');await click('Translate');await expect(outputText()).toContainText('ALPHA-19')
  for(const copyMode of ['throw','reject']){await page.evaluate(m=>window.__translationProbe.copyMode=m,copyMode);await click('Copy translation');await expect(alert()).toContainText('Could not copy');await page.locator('.translation-view').getByRole('button',{name:'Close',exact:true}).click()}
  for(const theme of ['light','dark']){await click('Settings');await page.getByLabel('Theme',{exact:true}).selectOption(theme);await click('Save settings');await expect(page.locator('html')).toHaveAttribute('data-theme',theme);await page.keyboard.press('Escape');await page.screenshot({path:join(output,`translation-${theme}.png`),fullPage:true,animations:'disabled'})}
  await page.evaluate(()=>window.__translationProbe.copyMode='pending');await click('Copy translation');await click('Library');await click('Translation');await page.evaluate(()=>window.__translationProbe.rejectCopy(new Error('Late denial')));await expect(alert()).toHaveCount(0)
  await click('Copy translation');await click('Lock');await expect(page.getByLabel('Password',{exact:true})).toBeVisible();await page.evaluate(()=>window.__translationProbe.rejectCopy(new Error('Locked denial')))
  await close();await launch();await expect(source()).toHaveValue('');const restarted=await invoke({action:'refresh_workspace',workspace:credentials.workspaceId})
  assert.equal(restarted.documents.length,before.documents.length+2);assert.deepEqual(restarted.conversation_page,before.conversation_page)
  assert.equal((await invoke({action:'translation_document_text',workspace:credentials.workspaceId,document_id:saved.id})).text,savedText.text)
  const status=await invoke({action:'status'});assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false});assert.equal(status.gpu.inventory_current,false)
  await click('Lock');await expect(page.getByLabel('Password',{exact:true})).toBeVisible();await assert.rejects(translate({text:'',target:'de'}));phases.push('clipboard-errors-lock-restart-ephemeral-draft-durable-source')
  await close();assert.deepEqual(errors,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,executable:build.executable,scope:'Real normal backend no-model boundaries, indexed source read and generated document save/restart. Positive translations and clipboard are explicit adapters, not model quality or OS clipboard acceptance.',originalFixtureHashes:originals.map(hash)},null,2))
}catch(error){await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors},null,2));if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{});throw error}finally{await close()}
