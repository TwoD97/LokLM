// Normal Calendar UI, original local-date helpers and copied encrypted account.
import {chromium,expect} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import {AuthService} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/src/main/services/auth/AuthService.ts'
import assert from 'node:assert/strict'
import {monthDays,moveDate} from '../../src/renderer/src/organizer/organizerDates.ts'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_CALENDAR_SUPERVISED,'1')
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
try{await auth.login(credentials.password);await auth.setKvDurably('organizer.v1',JSON.stringify(reference.snapshot)); const settings=JSON.parse(auth.getKv('user.settings')||'{}');settings.basic={...settings.basic,language:'en',weekStartsOn:1};await auth.setKvDurably('user.settings',JSON.stringify(settings))}finally{await auth.lock()}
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
  await page.getByRole('button',{name:'Calendar',exact:true}).click()
  await expect(page.getByRole('button',{name:'Reload saved calendar',exact:true})).toBeEnabled()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Native app did not close gracefully')
}
const click=name=>page.getByRole('button',{name,exact:true}).click()
const snapshot=async()=>(await invoke({action:'organizer_list'})).organizer
const added=async()=>(await snapshot()).events.find(e=>e.id!==reference.snapshot.events[0].id)
const title=()=>page.getByRole('textbox',{name:'Event title',exact:true})
const selected=()=>page.locator('.organizer__month-grid button[aria-pressed=true]')
const state=()=>page.locator('.organizer[aria-label=Calendar] .organizer__save-state')
const alert=()=>page.locator('.organizer[aria-label=Calendar] [role=alert]')
const eventButton=name=>page.locator('button.organizer__event').filter({hasText:name})
let finalSnapshot
try{
  await launch();await expect(page.locator('.organizer__month-grid tbody button')).toHaveCount(42)
  const current=await selected().getAttribute('data-day')
  assert.deepEqual(await page.locator('.organizer__month-grid tbody button').evaluateAll(nodes=>nodes.map(n=>n.getAttribute('data-day'))),monthDays(current.slice(0,7),1))
  await click('Add event')
  await title().fill('\uFEFF');await expect(page.getByRole('button',{name:'Save event',exact:true})).toBeDisabled()
  await title().fill('\u0085');await expect(page.getByRole('button',{name:'Save event',exact:true})).toBeEnabled()
  assert.deepEqual(await snapshot(),reference.snapshot)
  await title().fill('Native event 5821');await page.locator('[name=event-date]').fill('2028-02-29')
  await page.getByRole('textbox',{name:'Event details',exact:true}).fill('Literal **details** <script>window.__calendarExecuted=true</script>')
  await page.keyboard.press('Control+s');await expect(state()).toHaveText('Event saved')
  let event=await added();assert.equal(event.date,'2028-02-29');assert.equal(event.startTime,null);assert.equal(event.endTime,null)
  assert.equal(await page.evaluate(()=>Boolean(window.__calendarExecuted)),false)
  assert.deepEqual(await page.locator('.organizer__month-grid tbody button').evaluateAll(nodes=>nodes.map(n=>n.getAttribute('data-day'))),monthDays('2028-02',1))
  await expect(eventButton('Synthetic event')).toBeVisible()
  phases.push('original-calendar-local-month-grid-and-all-day-save')
  for(const date of ['0001-01-01','2028-03-26','2028-10-29','9999-12-31','2028-02-29']){
    await eventButton('Native event 5821').click();await page.locator('[name=event-date]').fill(date)
    await click('Save event');await expect(state()).toHaveText('Event saved')
    await expect(selected()).toHaveAttribute('data-day',date)
    assert.deepEqual(await page.locator('.organizer__month-grid tbody button').evaluateAll(nodes=>nodes.map(n=>n.getAttribute('data-day'))),monthDays(date.slice(0,7),1))
    if(date==='0001-01-01')await expect(page.getByRole('button',{name:'Previous month',exact:true})).toBeDisabled()
    if(date==='9999-12-31')await expect(page.getByRole('button',{name:'Next month',exact:true})).toBeDisabled()
  }
  phases.push('original-date-equality-year-limits-and-dst-months')
  await selected().focus();await page.keyboard.press('ArrowRight')
  await expect(selected()).toHaveAttribute('data-day','2028-03-01');await expect(selected()).toBeFocused()
  await page.keyboard.press('ArrowDown');await expect(selected()).toHaveAttribute('data-day',moveDate('2028-03-01',7))
  await page.keyboard.press('Home');const home=await selected().getAttribute('data-day');assert.equal(new Date(home+'T12:00:00').getDay(),1)
  await page.keyboard.press('End');await expect(selected()).toHaveAttribute('data-day',moveDate(home,6))
  await click('Previous month');await page.locator('[data-day="2028-02-29"]').click()
  await eventButton('Native event 5821').click();await page.getByRole('checkbox',{name:'All day',exact:true}).uncheck()
  await page.locator('[name=event-start]').fill('14:00');await page.locator('[name=event-end]').fill('13:00')
  const before=await snapshot();await click('Save event');await expect(alert()).toContainText('end must be later');assert.deepEqual(await snapshot(),before)
  await page.locator('[name=event-end]').fill('15:00');await click('Save event');await expect(state()).toHaveText('Event saved')
  event=await added();assert.equal(event.startTime,'14:00');assert.equal(event.endTime,'15:00')
  phases.push('keyboard-local-date-navigation-and-time-ordering-no-write')
  await page.getByRole('checkbox',{name:'Synthetic task',exact:true}).click();await expect(state()).toHaveText('Task reopened')
  assert.equal((await snapshot()).tasks[0].completed,false)
  await click('Todos');await expect(page.getByRole('button',{name:'Synthetic task',exact:true})).toBeVisible()
  await page.getByRole('checkbox',{name:'Complete Synthetic task',exact:true}).click()
  await expect(page.locator('.organizer[aria-label=Todos] .organizer__save-state')).toHaveText('Task completed')
  await click('Calendar');await expect(page.getByRole('checkbox',{name:'Synthetic task',exact:true})).toBeChecked()
  const finalTask=(await snapshot()).tasks[0]
  assert.equal(finalTask.revision,reference.snapshot.tasks[0].revision+2)
  for(const key of ['id','title','dueDate','completed','createdAt'])assert.equal(finalTask[key],reference.snapshot.tasks[0][key])
  phases.push('due-task-toggle-and-cross-view-refresh')
  await eventButton('Native event 5821').click();await title().fill('Dirty draft')
  await click('Next month');await click('Keep event');await expect(title()).toHaveValue('Dirty draft')
  await click('Next month');await click('Discard changes');await expect(page.locator('[name=event-title]')).toHaveCount(0)
  await click('Previous month');await page.locator('[data-day="2028-02-29"]').click()
  await eventButton('Native event 5821').click()
  event=await added();await invoke({action:'organizer_save',kind:'events',input:{...event,details:'Concurrent event'}})
  await title().fill('Stale event');await click('Save event');await expect(alert()).toContainText('ORGANIZER_CONFLICT')
  await expect(title()).toHaveValue('Stale event');assert.equal((await added()).details,'Concurrent event')
  await click('Reload saved calendar');await expect(title()).toHaveValue('Stale event')
  await click('Cancel event');await click('Discard changes');await eventButton('Native event 5821').click()
  await expect(page.getByRole('textbox',{name:'Event details',exact:true})).toHaveValue('Concurrent event')
  await click('Cancel event')
  phases.push('dirty-discard-keep-and-stale-revision-refusal')
  for(const theme of ['light','dark']){
    await click('Settings');await page.getByLabel('Theme',{exact:true}).selectOption(theme);await click('Save settings')
    await expect(page.locator('html')).toHaveAttribute('data-theme',theme);await page.keyboard.press('Escape')
    await page.screenshot({path:join(output,`calendar-${theme}.png`),fullPage:true,animations:'disabled'})
  }
  await click('Delete event Native event 5821');await click('Keep event');assert.equal((await snapshot()).events.length,2)
  await click('Delete event Native event 5821');await click('Confirm deletion');await expect(state()).toHaveText('Event deleted')
  finalSnapshot={...reference.snapshot,tasks:[finalTask]};assert.deepEqual(await snapshot(),finalSnapshot)
  await click('Add event');await title().fill('UNSAVED-EVENT-LOCK');await click('Lock');await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  await close()
  const reopened=new AuthService(vault)
  try{
    await reopened.login(credentials.password);assert.deepEqual(JSON.parse(reopened.getKv('organizer.v1')),finalSnapshot)
    const settings=JSON.parse(reopened.getKv('user.settings'));settings.basic.weekStartsOn=0;settings.basic.language='de';await reopened.setKvDurably('user.settings',JSON.stringify(settings))
  }finally{await reopened.lock()}
  await launch();await expect(page.locator('[name=event-title]')).toHaveCount(0)
  const restartDay=await selected().getAttribute('data-day')
  assert.deepEqual(await page.locator('.organizer__month-grid tbody button').evaluateAll(nodes=>nodes.map(n=>n.getAttribute('data-day'))),monthDays(restartDay.slice(0,7),0))
  await expect(page.locator('.organizer__month-grid thead th').first()).toHaveText('So')
  assert.deepEqual(await snapshot(),finalSnapshot)
  const status=await invoke({action:'status'});assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false});assert.equal(status.gpu.inventory_current,false)
  phases.push('delete-lock-restart-original-readback-and-sunday-german-preferences')
  await close();assert.deepEqual(errors,[]);assert.deepEqual(network,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,network,executable:build.executable,source:build.source_sha256,originalFixtureHashes:originals.map(hash),scope:'Synthetic account Calendar and due Todos with actual original date helpers; no model. Screenshots require inspection.'},null,2))
}catch(error){
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors,network},null,2))
  if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
