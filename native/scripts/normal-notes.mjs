// Real normal native UI and original encrypted-store API. Clipboard adapter only.
import {chromium,expect} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import {AuthService} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/src/main/services/auth/AuthService.ts'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_NOTES_SUPERVISED,'1')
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
const reference=JSON.parse(await readFile(join(fixture,'original-organizer-v1.json'),'utf8'))
const auth=new AuthService(vault)
try{await auth.login(credentials.password);await auth.setKvDurably('organizer.v1',JSON.stringify(reference.snapshot))}finally{await auth.lock()}
let child,browser,page,launches=0
const errors=[],network=[],phases=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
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
  page.on('request',request=>{if(request.url().startsWith('https://example.invalid'))network.push(request.url())})
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  await page.getByRole('button',{name:'Notes',exact:true}).click()
  await expect(page.getByRole('button',{name:'Reload saved notes',exact:true})).toBeEnabled()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Native app did not close gracefully')
}
const title=()=>page.getByRole('textbox',{name:'Title',exact:true})
const body=()=>page.getByRole('textbox',{name:'Content',exact:true})
const click=name=>page.getByRole('button',{name,exact:true}).click()
try{
  await launch()
  await page.getByRole('button',{name:new RegExp(reference.note.title)}).click()
  await expect(body()).toHaveValue(reference.note.body)
  phases.push('read-original-account-organizer')
  await click('New note')
  await title().fill('\uFEFF');await expect(page.getByRole('button',{name:'Save note',exact:true})).toBeDisabled()
  await title().fill('\u0085');await expect(page.getByRole('button',{name:'Save note',exact:true})).toBeEnabled()
  assert.deepEqual((await invoke({action:'organizer_list'})).organizer,reference.snapshot)
  const content='Private native note 5821\n😀 **literal** <script>window.__noteExecuted=true</script>'
  await title().fill('Native note');await body().fill(content);await page.keyboard.press('Control+s')
  await expect(page.locator('.organizer[aria-label=Notes] .organizer__save-state')).toHaveText('Saved')
  let snapshot=(await invoke({action:'organizer_list'})).organizer
  const note=snapshot.notes.find(n=>n.title==='Native note');assert.equal(note.body,content)
  assert.deepEqual(snapshot.tasks,reference.snapshot.tasks);assert.deepEqual(snapshot.events,reference.snapshot.events)
  assert.equal(await page.evaluate(()=>Boolean(window.__noteExecuted)),false)
  await click('Library');await click('Notes');await expect(body()).toHaveValue(content)
  await body().fill('Draft retained');await click('New note')
  await expect(page.getByRole('dialog',{name:'Confirm note change'})).toBeVisible()
  await click('Keep note');await expect(body()).toHaveValue('Draft retained')
  await click('New note');await click('Discard changes');await expect(body()).toHaveValue('')
  await page.getByRole('searchbox',{name:'Search notes',exact:true}).fill('5821')
  await expect(page.locator('.organizer__note-item')).toHaveCount(1)
  await page.locator('.organizer__note-item').click();await expect(body()).toHaveValue(content)
  phases.push('create-shortcut-search-literal-content-draft-retention-discard-confirmation')
  await invoke({action:'organizer_save',kind:'notes',input:{...note,body:'Concurrent revision'}})
  await body().fill('Stale draft');await click('Save note')
  await expect(page.locator('.organizer[aria-label=Notes] [role=alert]')).toContainText('ORGANIZER_CONFLICT')
  await expect(body()).toHaveValue('Stale draft')
  assert.equal((await invoke({action:'organizer_list'})).organizer.notes.find(n=>n.id===note.id).body,'Concurrent revision')
  await click('Reload saved notes')
  await page.getByRole('searchbox',{name:'Search notes',exact:true}).fill('Native note')
  await page.locator('.organizer__note-item').click();await click('Discard changes')
  await expect(body()).toHaveValue('Concurrent revision')
  phases.push('stale-revision-no-overwrite-reload-retains-draft')
  for(const theme of ['light','dark']){
    await click('Settings');await page.getByLabel('Theme',{exact:true}).selectOption(theme);await click('Save settings')
    await expect(page.locator('html')).toHaveAttribute('data-theme',theme);await page.keyboard.press('Escape')
    await page.screenshot({path:join(output,`notes-${theme}.png`),fullPage:true,animations:'disabled'})
  }
  await click('Delete note');await click('Keep note')
  assert.equal((await invoke({action:'organizer_list'})).organizer.notes.length,2)
  await click('Delete note');await click('Confirm deletion');await expect(body()).toHaveValue('')
  snapshot=(await invoke({action:'organizer_list'})).organizer;assert.deepEqual(snapshot,reference.snapshot)
  await body().fill('UNSAVED-LOCK-SENTINEL');await click('Lock')
  await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  assert.equal(await page.locator('body').textContent().then(x=>x.includes('UNSAVED-LOCK-SENTINEL')),false)
  await close();await launch()
  assert.deepEqual((await invoke({action:'organizer_list'})).organizer,reference.snapshot);await expect(body()).toHaveValue('')
  const status=await invoke({action:'status'});assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false});assert.equal(status.gpu.inventory_current,false)
  phases.push('delete-confirmation-lock-draft-retirement-restart-no-model')
  await close()
  const reopened=new AuthService(vault)
  try{await reopened.login(credentials.password);assert.deepEqual(JSON.parse(reopened.getKv('organizer.v1')),reference.snapshot)}finally{await reopened.lock()}
  assert.deepEqual(errors,[]);assert.deepEqual(network,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,network,executable:build.executable,source:build.source_sha256,originalFixtureHashes:originals.map(hash),scope:'Synthetic account-level Notes; tasks/events preserved. No model or OS clipboard. Screenshots still require inspection.'},null,2))
}catch(error){
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors,network},null,2))
  if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
