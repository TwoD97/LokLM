// Normal packaged executable, synthetic vault, no device discovery or model load.
import {chromium,expect} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import assert from 'node:assert/strict'
import {spawn,execFileSync} from 'node:child_process'
import {mkdir,readFile,writeFile,copyFile,stat} from 'node:fs/promises'
import {createReadStream} from 'node:fs'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_PREVIEW_SMOKE_SUPERVISED,'1')
const [directory,output]=process.argv.slice(2).map(p=>resolve(p))
assert.ok(directory&&output)
await mkdir(output) // Fresh evidence only.
const digest=async path=>{const h=createHash('sha256');for await(const b of createReadStream(path))h.update(b);return h.digest('hex')}
const report=JSON.parse(await readFile(join(directory,'package-report.json'),'utf8'))
assert.equal(report.state,'staged')
for(const row of report.files){
  assert.equal((await stat(join(directory,row.path))).size,row.bytes)
  assert.equal(await digest(join(directory,row.path)),row.sha256)
}
const fixture=resolve('native/crates/core/tests/fixtures')
const credentials=JSON.parse(await readFile(join(fixture,'synthetic-credentials.json'),'utf8'))
const fixtureHashes=await Promise.all(['original-v6.vault','original-meta.db'].map(n=>digest(join(fixture,n))))
const vault=join(output,'vault')
await mkdir(join(vault,'workspaces','ws-1'),{recursive:true})
await copyFile(join(fixture,'original-v6.vault'),join(vault,'loklm.vault'))
await copyFile(join(fixture,'original-meta.db'),join(vault,'workspaces','ws-1','meta.db'))
const exe=join(directory,'loklm-native.exe'),errors=[],phases=[]
let child,browser,page,launchCount=0
async function noModel(){
  const s=await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'status'}}))
  assert.deepEqual(s.models,{generator:false,embedding:false,reranker:false})
  assert.equal(s.gpu.inventory_current,false)
  assert.equal(s.gpu.selected,null)
  return s
}
async function launch(){
  const webview=join(output,`webview-${++launchCount}`)
  // Exclude toolkit, developer paths and inherited model/test variables.
  const env={SystemRoot:process.env.SystemRoot,WINDIR:process.env.WINDIR,SystemDrive:process.env.SystemDrive,
    PATH:join(process.env.SystemRoot,'System32')+';'+process.env.SystemRoot,
    USERPROFILE:process.env.USERPROFILE,LOCALAPPDATA:process.env.LOCALAPPDATA,APPDATA:process.env.APPDATA,
    TEMP:process.env.TEMP,TMP:process.env.TMP,LOKLM_NATIVE_DATA_DIR:vault,WEBVIEW2_USER_DATA_FOLDER:webview,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}
  child=spawn(exe,[],{cwd:directory,env,windowsHide:true,stdio:'ignore'})
  let port
  for(let start=Date.now();Date.now()-start<45000;){
    assert.equal(child.exitCode,null,'Application exited before the WebView endpoint')
    try{port=Number((await readFile(join(webview,'EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}
    await new Promise(r=>setTimeout(r,100))
  }
  assert.ok(port,'No WebView endpoint')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>errors.push(e.message))
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await expect(page.getByLabel('Workspace',{exact:true})).toBeVisible()
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  await noModel()
  const modules=execFileSync('C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe',
    ['-NoProfile','-NonInteractive','-Command',`(Get-Process -Id ${child.pid}).Modules | Select-Object -ExpandProperty FileName | ConvertTo-Json`],
    {encoding:'utf8',windowsHide:true,timeout:15000})
  const paths=JSON.parse(modules),expected=['cublas64_13.dll','cublasLt64_13.dll','msvcp140.dll','vcruntime140.dll','vcruntime140_1.dll']
  for(const name of expected){
    const found=paths.filter(p=>p.toLowerCase().endsWith('\\'+name.toLowerCase()))
    assert.equal(found.length,1,`Loaded ${name}`)
    assert.equal(resolve(found[0]).toLowerCase(),join(directory,name).toLowerCase(),`App-local ${name}`)
  }
  await writeFile(join(output,`modules-${launchCount}.json`),modules)
}
async function close(){
  if(page&&!page.isClosed())await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'App did not close gracefully; supervisor will clean its owned Job')
}
try{
  await launch();phases.push('normal-package-startup-unlock-app-local-runtime-dlls-no-toolkit-path')
  await page.screenshot({path:join(output,'library.png'),fullPage:true})
  await page.getByRole('button',{name:'Chat',exact:true}).click()
  await page.getByRole('button',{name:'History',exact:true}).click()
  await page.getByLabel('Conversation history').getByRole('button',{name:/Synthetic citations/}).click()
  await expect(page.locator('.native-message-content').nth(1)).toHaveText('ALPHA-47 [1]')
  await page.getByText('Saved sources',{exact:true}).click()
  await page.locator('.native-saved-sources button').first().click()
  await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toBeVisible()
  await expect(page.locator('.cited-passage')).toContainText('ALPHA-47')
  await page.screenshot({path:join(output,'source.png'),fullPage:true})
  await noModel();phases.push('copied-encrypted-history-citation-reader')
  await close();await launch();await noModel();phases.push('encrypted-restart-and-graceful-close')
  await close()
  assert.deepEqual(errors,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>digest(join(fixture,n)))),fixtureHashes)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,modelLoaded:false,gpuDiscovery:false,
    package:directory,normalExecutableSha256:report.normal_executable_sha256,fixtureHashes,
    limits:['No packaged model execution','No clean-host/installer acceptance','No original user data touched']},null,2))
}catch(error){
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors},null,2))
  if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
