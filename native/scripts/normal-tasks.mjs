// Real normal Todos UI against a copied original encrypted account. No model or OS clipboard.
import {chromium,expect} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import {AuthService} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/src/main/services/auth/AuthService.ts'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_TASKS_SUPERVISED,'1')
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
  await page.getByRole('button',{name:'Todos',exact:true}).click()
  await expect(page.getByRole('button',{name:'Reload saved tasks',exact:true})).toBeEnabled()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Native app did not close gracefully')
}
const click=name=>page.getByRole('button',{name,exact:true}).click()
const snapshot=async()=>(await invoke({action:'organizer_list'})).organizer
const added=async()=>(await snapshot()).tasks.find(t=>t.id!==reference.snapshot.tasks[0].id)
const editor=()=>page.getByRole('textbox',{name:'Task title',exact:true})
try{
  await launch()
  await click('Completed')
  await expect(page.getByRole('button',{name:'Completed',exact:true})).toHaveAttribute('aria-pressed','true')
  await expect(page.getByRole('button',{name:'Open',exact:true})).toHaveAttribute('aria-pressed','false')
  await expect(page.getByRole('button',{name:'Synthetic task',exact:true})).toBeVisible()
  await click('Open')
  await expect(page.getByRole('button',{name:'Open',exact:true})).toHaveAttribute('aria-pressed','true')
  await expect(page.locator('.organizer__tasks > li')).toHaveCount(0)
  phases.push('read-original-completed-task-and-filter')
  await page.getByRole('textbox',{name:'New task',exact:true}).fill('\uFEFF')
  await expect(page.getByRole('button',{name:'Add task',exact:true})).toBeDisabled()
  await page.getByRole('textbox',{name:'New task',exact:true}).fill('\u0085')
  await expect(page.getByRole('button',{name:'Add task',exact:true})).toBeEnabled()
  assert.deepEqual(await snapshot(),reference.snapshot)
  await page.getByRole('textbox',{name:'New task',exact:true}).fill('Native task 5821')
  await page.locator('[name=task-due]').fill('2028-02-29');await click('Add task')
  await expect(page.locator('.organizer[aria-label=Todos] .organizer__save-state')).toHaveText('Task added')
  let task=await added();assert.equal(task.dueDate,'2028-02-29');assert.equal(task.completed,false)
  assert.deepEqual((await snapshot()).notes,reference.snapshot.notes)
  assert.deepEqual((await snapshot()).events,reference.snapshot.events)
  await click('Edit task Native task 5821');await editor().fill('Edited task 5821')
  await page.locator('[name=edit-task-due]').fill('2029-03-01');await click('Save task')
  await expect(page.locator('.organizer[aria-label=Todos] .organizer__save-state')).toHaveText('Task saved')
  task=await added();assert.equal(task.title,'Edited task 5821');assert.equal(task.dueDate,'2029-03-01')
  await page.getByRole('checkbox',{name:'Complete Edited task 5821',exact:true}).click()
  await expect(page.locator('.organizer__tasks > li')).toHaveCount(0)
  await click('Completed');await expect(page.locator('.organizer__tasks > li')).toHaveCount(2)
  await page.getByRole('checkbox',{name:'Reopen Edited task 5821',exact:true}).click()
  await expect(page.locator('.organizer__tasks > li')).toHaveCount(1)
  await click('All');assert.equal((await added()).completed,false)
  phases.push('create-edit-due-date-complete-reopen-preserve-notes-events')
  await click('Edited task 5821');await editor().fill('Unsaved edit')
  const beforeDeclinedToggle=await snapshot()
  await page.getByRole('checkbox',{name:'Complete Edited task 5821',exact:true}).click()
  await click('Keep task');await expect(editor()).toHaveValue('Unsaved edit')
  await expect(page.getByRole('checkbox',{name:'Complete Edited task 5821',exact:true})).not.toBeChecked()
  assert.deepEqual(await snapshot(),beforeDeclinedToggle)
  await click('Completed');await expect(page.getByRole('dialog',{name:'Confirm task change'})).toBeVisible()
  await click('Keep task');await expect(editor()).toHaveValue('Unsaved edit')
  await click('Completed');await click('Discard changes')
  await expect(page.locator('[name=edit-task-title]')).toHaveCount(0)
  await click('All');await click('Edited task 5821')
  task=await added();await invoke({action:'organizer_save',kind:'tasks',input:{...task,title:'Concurrent task'}})
  await editor().fill('Stale task');await click('Save task')
  await expect(page.locator('.organizer[aria-label=Todos] [role=alert]')).toContainText('ORGANIZER_CONFLICT')
  await expect(editor()).toHaveValue('Stale task');assert.equal((await added()).title,'Concurrent task')
  await click('Reload saved tasks');await expect(editor()).toHaveValue('Stale task')
  await click('Concurrent task');await click('Discard changes');await expect(editor()).toHaveValue('Concurrent task')
  phases.push('discard-keep-and-stale-revision-no-overwrite-reload')
  for(const theme of ['light','dark']){
    await click('Settings');await page.getByLabel('Theme',{exact:true}).selectOption(theme);await click('Save settings')
    await expect(page.locator('html')).toHaveAttribute('data-theme',theme);await page.keyboard.press('Escape')
    await page.screenshot({path:join(output,`tasks-${theme}.png`),fullPage:true,animations:'disabled'})
  }
  await click('Delete Concurrent task');await click('Keep task');assert.equal((await snapshot()).tasks.length,2)
  await click('Delete Concurrent task');await click('Confirm deletion')
  await expect(page.locator('.organizer[aria-label=Todos] .organizer__save-state')).toHaveText('Task deleted')
  assert.deepEqual(await snapshot(),reference.snapshot)
  await page.getByRole('textbox',{name:'New task',exact:true}).fill('UNSAVED-TASK-LOCK')
  await click('Library');await click('Todos')
  await expect(page.getByRole('textbox',{name:'New task',exact:true})).toHaveValue('UNSAVED-TASK-LOCK')
  await click('Lock');await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  assert.equal(await page.locator('body').textContent().then(x=>x.includes('UNSAVED-TASK-LOCK')),false)
  await close();await launch()
  await expect(page.getByRole('textbox',{name:'New task',exact:true})).toHaveValue('')
  assert.deepEqual(await snapshot(),reference.snapshot)
  const status=await invoke({action:'status'});assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false});assert.equal(status.gpu.inventory_current,false)
  phases.push('delete-confirmation-draft-navigation-lock-restart-no-model')
  await close()
  const reopened=new AuthService(vault)
  try{await reopened.login(credentials.password);assert.deepEqual(JSON.parse(reopened.getKv('organizer.v1')),reference.snapshot)}finally{await reopened.lock()}
  assert.deepEqual(errors,[]);assert.deepEqual(network,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,network,executable:build.executable,source:build.source_sha256,originalFixtureHashes:originals.map(hash),scope:'Synthetic account-level Todos; notes/events preserved. No model or OS clipboard. Screenshots require inspection.'},null,2))
}catch(error){
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors,network},null,2))
  if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
