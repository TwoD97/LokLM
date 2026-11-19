// Picker-adapter UI acceptance only; normal executable HTML dispatch is covered
// separately by normal-workers.py. Never use user profiles or load a model.
import {chromium,expect} from '@playwright/test'
import {spawn} from 'node:child_process'
import {mkdir,mkdtemp,readFile,writeFile} from 'node:fs/promises'
import {resolve,join} from 'node:path'
import {createHash} from 'node:crypto'
const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'native-ui-html-'))
const source=join(profile,'synthetic-source.HTML')
const bytes=Buffer.concat([Buffer.from('\ufeff<title>Not the filename</title>\n<h1>HTMLSOURCE47 Grüße</h1>\n<script>window.HTML_EXECUTED=true;fetch("https://invalid.example/synthetic")</script>\n<img src="https://invalid.example/pixel"><p>&amp; # literal Markdown '),Buffer.from([255]),Buffer.from('</p>')])
const digest=createHash('sha256').update(bytes).digest('hex')
await writeFile(source,bytes)
const exe=resolve('native/artifacts/loklm-native-html-ui-test.exe')
const executable=await readFile(exe)
const build=JSON.parse(await readFile('docs/migration/evidence/windows-integrated-executable.json','utf8'))
if(createHash('sha256').update(executable).digest('hex')!==build.uiTestSha256)throw new Error('Picker-adapter binary differs from manifest')
const harnessSha256=createHash('sha256').update(await readFile(new URL(import.meta.url))).digest('hex')
const child=spawn(exe,[],{windowsHide:true,env:{...process.env,LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),LOKLM_NATIVE_TEST_PICK_FILE:source,WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'},stdio:'ignore'})
let browser,page;const errors=[],external=[],phases=[]
try{
  let port;const deadline=Date.now()+45000
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await new Promise(r=>setTimeout(r,100))}
  if(!port)throw new Error('No WebView endpoint')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`);page=browser.contexts()[0].pages()[0]
  page.on('pageerror',e=>errors.push(e.message));page.on('request',r=>{if(/^https?:/.test(r.url())&&!r.url().includes('tauri.localhost')&&!r.url().includes('ipc.localhost'))external.push(r.url())})
  await page.getByLabel('Display name').fill('Synthetic HTML')
  await page.getByLabel('Password',{exact:true}).fill('Synthetic-HTML-47!')
  await page.getByRole('button',{name:'Create encrypted vault',exact:true}).click()
  await page.getByRole('button',{name:'I saved the phrase',exact:true}).click({timeout:30000})
  await page.getByText('New workspace',{exact:true}).click()
  await page.getByLabel('New workspace name').fill('HTML sources')
  await page.getByRole('button',{name:'Create workspace',exact:true}).click()
  await expect(page.getByRole('button',{name:'Import document',exact:true})).toBeEnabled()
  await page.getByRole('button',{name:'Import document',exact:true}).click()
  await expect(page.locator('.native-document-link')).toHaveText('synthetic-source.HTML',{timeout:30000})
  await page.locator('.native-document-link').click()
  await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toBeVisible()
  await expect(page.locator('.document-passage pre')).toHaveText(bytes.toString('utf8').replace(/^\ufeff/,''))
  if(await page.evaluate(()=>window.HTML_EXECUTED===true))throw new Error('Source script executed')
  const value=await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'document',workspace:1,document_id:1,offset:0}}))
  if(value.document_page.document.mime_type!=='text/html'||value.document_page.document.content_hash!==digest||value.document_page.document.byte_size!==bytes.length)throw new Error('Raw-byte source metadata changed')
  if(value.document_page.chunks.some(c=>c.page_from!==1||c.page_to!==1||c.heading_path?.length))throw new Error('HTML was reinterpreted as headings or physical pages')
  await page.screenshot({path:join(out,'html-source-reader.png'),fullPage:true,animations:'disabled'})
  phases.push('HTML-extension-original-UTF8-BOM-semantics-filename-raw-hash-size-MIME-page1')
  await page.keyboard.press('Escape')
  await page.getByLabel('Search documents').fill('HTMLSOURCE47');await page.getByRole('button',{name:'Search',exact:true}).click()
  await page.locator('.hit').first().click();await expect(page.locator('.cited-passage')).toContainText('HTMLSOURCE47')
  await page.getByRole('button',{name:'Remove from library',exact:true}).click();await page.getByRole('button',{name:'Keep document',exact:true}).click()
  await page.getByRole('button',{name:'Remove from library',exact:true}).click();await page.getByRole('button',{name:'Confirm removal',exact:true}).click()
  await expect(page.locator('.native-document-link')).toHaveCount(0)
  if(!(await readFile(source)).equals(bytes))throw new Error('Original raw HTML bytes changed')
  if(external.length||errors.length)throw new Error(JSON.stringify({external,errors}))
  phases.push('escaped-source-no-script-or-resource-fetch-search-anchor-confirmed-removal-original-unchanged')
  await page.getByRole('button',{name:'Lock',exact:true}).click();await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  await writeFile(join(out,'html-ui-result.json'),JSON.stringify({passed:true,synthetic:true,pickerAdapter:true,sha256:createHash('sha256').update(executable).digest('hex'),source:build.uiTestSourceCommit,harnessSha256,sourceBytes:bytes.length,sourceSha256:digest,phases,external,errors,scope:'HTML source import/search/view/removal in picker-adapter build; not normal OS picker automation, model generation or rich HTML rendering.'},null,2))
}catch(error){if(page&&!page.isClosed())await page.screenshot({path:join(out,'html-ui-failure.png'),fullPage:true,animations:'disabled'}).catch(()=>{});throw error}
finally{
  if(page&&!page.isClosed())await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})).catch(()=>{})
  if(child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{})
  if(child.exitCode===null){child.kill();throw new Error('HTML fixture native process did not close gracefully')}
}
