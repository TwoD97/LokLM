// Prepared default/common-only normal UI acceptance. Never fabricates GPU data.
// Run only in a granted no-model native window against a new manifest/hash.
import {chromium,expect} from '@playwright/test'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,mkdtemp,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

const manifest=process.env.LOKLM_NATIVE_BUILD_MANIFEST
if(!manifest)throw new Error('Set LOKLM_NATIVE_BUILD_MANIFEST to the new normal common-only build')
const build=JSON.parse(await readFile(manifest,'utf8'))
assert.equal(build.normalExecutable,true)
const exe=resolve(build.executable??'native/target/release/loklm-native.exe')
const hash=bytes=>createHash('sha256').update(bytes).digest('hex')
const executable=await readFile(exe);assert.equal(hash(executable),build.sha256)
const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'normal-gpu-settings-'))
const fixture=resolve('native/crates/core/tests/fixtures')
const credentials=JSON.parse(await readFile(join(fixture,'synthetic-credentials.json'),'utf8'))
const originalNames=['original-v6.vault','original-meta.db']
const originals=await Promise.all(originalNames.map(name=>readFile(join(fixture,name))))
await mkdir(join(profile,'vault','workspaces','ws-1'),{recursive:true})
await copyFile(join(fixture,originalNames[0]),join(profile,'vault','loklm.vault'))
await copyFile(join(fixture,originalNames[1]),join(profile,'vault','workspaces','ws-1','meta.db'))
let child,browser,page,result
const errors=[],phases=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
const state=()=>invoke({action:'status'})
function emptyGpu(status){
  assert.equal(status.gpu.selected,null);assert.equal(status.gpu.inventory_current,false)
  assert.deepEqual(status.gpu.devices,[])
  assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false})
}
async function denied(input,pattern){
  let timer
  try{await assert.rejects(Promise.race([invoke(input),new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error('IPC denial timeout; possible picker/backend access')),5000)})]),pattern)}
  finally{clearTimeout(timer)}
}
async function unlock(){
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await expect(page.getByLabel('Workspace',{exact:true})).toBeVisible({timeout:30000})
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
}
async function settings(){
  await page.getByRole('button',{name:'Settings',exact:true}).click()
  await page.getByRole('button',{name:'System',exact:true}).click()
}
async function close(){
  if(page&&!page.isClosed())await Promise.race([invoke({action:'close'}).catch(()=>{}),new Promise(r=>setTimeout(r,10000))])
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{})
  if(child&&child.exitCode===null){child.kill();throw new Error('Owned normal process did not close gracefully')}
}
try{
  child=spawn(exe,[],{windowsHide:true,env:{...process.env,LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'},stdio:'ignore'})
  let port;const deadline=Date.now()+45000
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await new Promise(r=>setTimeout(r,100))}
  if(!port)throw new Error('No WebView2 debug endpoint')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',error=>errors.push(error.message))
  await page.getByLabel('Password',{exact:true}).waitFor({timeout:30000})
  // Check the real binary's side-effect-free build report before any query attempt.
  const locked=await state();assert.equal(locked.gpu.build.compiled_gpu_backend,null)
  assert.equal(locked.gpu.build.load_blocker,'gpu_backend_not_built')
  assert.equal(locked.gpu.build.runtime_status,'not_probed');emptyGpu(locked)
  await unlock();await settings()
  await expect(page.getByText('This build has no supported GPU backend. Model loading is unavailable.',{exact:true})).toBeVisible()
  await expect(page.getByRole('button',{name:'Find GPUs',exact:true})).toBeDisabled()
  await expect(page.getByLabel('GPU',{exact:true})).toBeDisabled()
  for(const name of ['Load Qwen3.5-4B','Load BGE-M3','Load Qwen3 embedding','Load BGE reranker'])await expect(page.getByRole('button',{name,exact:true})).toBeDisabled()
  await page.screenshot({path:join(profile,'gpu-settings-unavailable.png'),fullPage:true,animations:'disabled'})
  phases.push('actual-default-build-unavailable-disabled-controls-no-device-fixtures')
  let before=await state()
  const workspace=credentials.workspaceId
  await denied({action:'load_model',kind:'generator',workspace},/gpu_revision|missing field/i)
  await denied({action:'load_model',kind:'generator',workspace,gpu_revision:before.gpu.revision},/GPU list changed|Select a GPU/i)
  await denied({action:'select_gpu',workspace,revision:before.gpu.revision,backend:'cuda',registry_index:0},/GPU list changed/i)
  await denied({action:'select_gpu',workspace,revision:before.gpu.revision,backend:'vulkan',registry_index:63},/GPU list changed/i)
  emptyGpu(await state())
  phases.push('malicious-ipc-missing-selection-stale-revision-backend-index-denied-before-picker')
  await denied({action:'discover_gpu',workspace},/explicit GPU backend/i)
  const failed=await state();emptyGpu(failed);assert.ok(failed.gpu.revision>before.gpu.revision)
  await denied({action:'load_model',kind:'generator',workspace,gpu_revision:before.gpu.revision},/GPU list changed/i)
  phases.push('unsupported-discovery-fails-before-init-and-retires-server-revision')
  await page.getByRole('button',{name:'Close settings',exact:true}).click()
  const originalView=await invoke({action:'refresh_workspace',workspace})
  await page.getByText('New workspace',{exact:true}).click()
  await page.getByLabel('New workspace name',{exact:true}).fill('GPU boundary synthetic')
  await page.getByRole('button',{name:'Create workspace',exact:true}).click()
  await expect.poll(async()=>(await state()).workspace).not.toBe(workspace)
  const changed=await state();emptyGpu(changed);assert.ok(changed.gpu.revision>failed.gpu.revision)
  await denied({action:'load_model',kind:'generator',workspace,gpu_revision:failed.gpu.revision},/locked|cancelled/i)
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(workspace))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  const restored=await invoke({action:'refresh_workspace',workspace})
  assert.deepEqual(restored.documents,originalView.documents)
  assert.deepEqual(restored.conversations,originalView.conversations)
  phases.push('workspace-navigation-retires-selection-without-history-document-mutation')
  await page.getByRole('button',{name:'Lock',exact:true}).click()
  await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  before=await state();emptyGpu(before)
  await denied({action:'discover_gpu',workspace:null},/locked|cancelled/i)
  await unlock();emptyGpu(await state());await settings()
  await expect(page.getByLabel('GPU',{exact:true})).toBeDisabled()
  await page.screenshot({path:join(profile,'gpu-settings-reunlock.png'),fullPage:true,animations:'disabled'})
  for(let i=0;i<originalNames.length;i++)assert.deepEqual(await readFile(join(fixture,originalNames[i])),originals[i])
  assert.deepEqual(errors,[]);phases.push('lock-reunlock-no-stale-selection-original-fixtures-preserved')
  result={passed:true,normalExecutable:true,exe,sha256:hash(executable),harnessSha256:hash(await readFile(new URL(import.meta.url))),profile,phases,errors,modelExecution:false,deviceQuery:false,hardwareAcceptance:false,scope:'Actual common-only normal binary: unsupported discovery only; no successful GPU fixtures or mocked hardware.'}
}catch(error){if(page&&!page.isClosed())await page.screenshot({path:join(profile,'failure.png'),fullPage:true,animations:'disabled'}).catch(()=>{});throw error}
finally{await close()}
await writeFile(join(profile,'result.json'),JSON.stringify({...result,ownedProcessClosed:true},null,2))
