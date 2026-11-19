// Exercise the NORMAL executable against a copy of this checkout's explicitly
// supplied synthetic UI-test vault. No picker substitution or models are used.
import {chromium,expect} from '@playwright/test'
import {spawn,execFileSync} from 'node:child_process'
import {cp,mkdir,mkdtemp,readFile,realpath,rm,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join,relative,basename,isAbsolute} from 'node:path'

const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
if(!process.argv[2])throw new Error('Pass the explicit native-ui-* synthetic profile path from this checkout')
const input=await realpath(process.argv[2]);const scope=await realpath(out)
const rel=relative(scope,input)
if(!rel||rel.startsWith('..')||isAbsolute(rel)||!basename(input).startsWith('native-ui-'))throw new Error('Only this checkout\'s synthetic UI-test profile is accepted')
const profile=await mkdtemp(join(out,'native-normal-library-'))
await cp(join(input,'vault'),join(profile,'vault'),{recursive:true,errorOnExist:true,force:false})
const exe=resolve('native/target/release/loklm-native.exe')
const bytes=await readFile(exe)
const build=JSON.parse(await readFile('docs/migration/evidence/windows-library-executable.json','utf8'))
if(createHash('sha256').update(bytes).digest('hex')!==build.sha256)throw new Error('Normal executable differs from the recorded library build')
const phases=[];const errors=[];let child;let browser;let page
async function launch(){
  await rm(join(profile,'webview','EBWebView','DevToolsActivePort'),{force:true})
  child=spawn(exe,[],{windowsHide:true,env:{...process.env,LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'},stdio:'ignore'})
  const deadline=Date.now()+45000;let port
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await new Promise(r=>setTimeout(r,100))}
  if(!port)throw new Error('Normal executable did not start WebView2')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0]
  page.on('pageerror',e=>errors.push(e.message))
  await page.getByLabel('Password',{exact:true}).waitFor({timeout:30000})
  await page.getByLabel('Password',{exact:true}).fill('Replacement-desktop-49!')
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await expect(page.getByLabel('Workspace',{exact:true})).toBeVisible({timeout:30000})
  await page.getByLabel('Workspace',{exact:true}).selectOption('1')
}
async function close(){
  if(page&&!page.isClosed())await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  if(child&&child.exitCode===null){child.kill();throw new Error('Normal executable did not close gracefully')}
}
try{
  await launch()
  await expect(page.locator('.doc')).toHaveCount(1)
  await page.locator('.document-open').click()
  await expect(page.locator('.document-range')).toHaveText('Passages 1–20 of 45')
  await page.getByRole('button',{name:'Next passages',exact:true}).click()
  await expect(page.locator('.document-range')).toHaveText('Passages 21–40 of 45')
  await page.getByLabel('Search documents').fill('Uniqueentry44')
  await page.getByRole('button',{name:'Search',exact:true}).click()
  await page.locator('.hit').first().click()
  await expect(page.locator('.document-range')).toHaveText('Passages 41–45 of 45')
  await expect(page.locator('.cited-passage')).toContainText('Uniqueentry44')
  phases.push('normal-open-ordered-pages-and-citation-anchor')
  await page.screenshot({path:join(out,'normal-library-reader.png'),fullPage:true})
  const sourcePath=await page.locator('.filename').innerText()
  const sourceRelative=relative(input,await realpath(sourcePath))
  if(!sourceRelative||sourceRelative.startsWith('..')||isAbsolute(sourceRelative))throw new Error('Synthetic original path escaped the source profile')
  const original=await readFile(sourcePath)
  await page.getByRole('button',{name:'Remove from library',exact:true}).click()
  await page.getByRole('button',{name:'Keep document',exact:true}).click()
  await expect(page.locator('.doc')).toHaveCount(1)
  await page.getByRole('button',{name:'Remove from library',exact:true}).click()
  await page.getByRole('button',{name:'Confirm removal',exact:true}).click()
  await expect(page.locator('.doc')).toHaveCount(0)
  await expect(page.locator('.source')).toHaveCount(0)
  if(!(await readFile(sourcePath)).equals(original))throw new Error('Normal removal modified the source file')
  await page.getByRole('button',{name:'Search',exact:true}).click()
  await expect(page.locator('.hit')).toHaveCount(0)
  phases.push('normal-confirmed-removal-original-preserved-search-cleared')
  await close();await launch()
  await expect(page.locator('.doc')).toHaveCount(0)
  await page.getByLabel('Search documents').fill('Uniqueentry44')
  await page.getByRole('button',{name:'Search',exact:true}).click()
  await expect(page.locator('.hit')).toHaveCount(0)
  phases.push('normal-removal-durable-after-close-reopen')
  await page.getByRole('button',{name:'Lock vault',exact:true}).click()
  const denied=await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'document',document_id:3,workspace:1,offset:0}}).then(()=>false,()=>true))
  if(!denied)throw new Error('Locked read admitted')
  phases.push('normal-lock-denies-document-read')
  if(errors.length)throw new Error(errors.join('; '))
  await writeFile(join(out,'normal-library-result.json'),JSON.stringify({passed:true,synthetic:true,normalExecutable:true,exe,bytes:bytes.length,sha256:createHash('sha256').update(bytes).digest('hex'),source:build.sourceCommit,acceptanceCheckout:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),acceptanceWorkingTree:execFileSync('git',['status','--short'],{encoding:'utf8'}).trim(),phases,errors,scope:'Normal CPU Windows executable at the recorded build source (later uncompiled work may exist in acceptanceCheckout), copied synthetic vault, ordered document browsing/citation anchor, explicit removal confirmation/cancel, original file preservation, removal/search persistence after graceful restart, locked read denial. No model load, OS picker automation, performance claim or installer.'},null,2))
}catch(error){
  if(page&&!page.isClosed())await page.screenshot({path:join(out,'normal-library-failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
