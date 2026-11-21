// No-model acceptance: ui-test changes only picker selection; normal build reopens
// the same disposable copied vault. Never accesses OS clipboard or personal data.
import {chromium,expect} from '@playwright/test'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,mkdtemp,readFile,rm,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
const hash=bytes=>createHash('sha256').update(bytes).digest('hex')
const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'native-ui-chunks-'))
const fixtures=resolve('native/crates/core/tests/fixtures')
const originals=await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixtures,n))))
const credentials=JSON.parse(await readFile(join(fixtures,'synthetic-credentials.json'),'utf8'))
const capture=JSON.parse(await readFile(join(fixtures,'original-document-chunks.json'),'utf8'))
const names=['astral_cut_1','nul_middle','nul_only','markdown_table','fence_unicode_closer']
const cases=names.map(name=>capture.cases.find(c=>c.name===name))
await mkdir(join(profile,'vault','workspaces','ws-1'),{recursive:true})
await copyFile(join(fixtures,'original-v6.vault'),join(profile,'vault','loklm.vault'))
await copyFile(join(fixtures,'original-meta.db'),join(profile,'vault','workspaces','ws-1','meta.db'))
for(const c of cases){c.path=join(profile,`${c.name}.${c.kind==='markdown'?'md':'txt'}`);await writeFile(c.path,c.text,'utf8')}
assert(process.env.LOKLM_CHUNK_BUILD_MANIFEST,'Explicit fresh normal/ui-test build manifest required')
const build=JSON.parse(await readFile(process.env.LOKLM_CHUNK_BUILD_MANIFEST,'utf8'))
for(const artifact of [build.normal,build.uiTest]){assert.equal(hash(await readFile(resolve(artifact.path))),artifact.sha256)}
let child,browser,page;const errors=[],phases=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  if(child&&child.exitCode===null){child.kill();throw new Error('Native child did not exit gracefully')}
}
async function launch(artifact,pick){
  await rm(join(profile,'webview','EBWebView','DevToolsActivePort'),{force:true})
  const env={...process.env,LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}
  delete env.LOKLM_NATIVE_TEST_PICK_FILE
  if(pick)env.LOKLM_NATIVE_TEST_PICK_FILE=pick
  child=spawn(resolve(artifact.path),[],{windowsHide:true,env,stdio:'ignore'})
  let port;const deadline=Date.now()+45000
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await new Promise(r=>setTimeout(r,100))}
  assert(port,'WebView endpoint deadline')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>errors.push(e.message))
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId),{timeout:30000})
  await expect(page.getByRole('button',{name:'Import document',exact:true})).toBeEnabled({timeout:30000})
}
async function readCase(c){
  await page.getByRole('button',{name:c.path.split(/[\\/]/).at(-1),exact:true}).click()
  await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toBeVisible()
  await expect(page.locator('.document-passage pre')).toHaveCount(c.stored.length)
  assert.deepEqual(await page.locator('.document-passage pre').allTextContents(),c.stored.map(s=>s.text))
  const result=await invoke({action:'document',document_id:c.id,workspace:credentials.workspaceId,offset:0})
  assert.equal(result.document_page.document.content_hash,hash(Buffer.from(c.text)))
  assert.equal(result.document_page.document.byte_size,Buffer.byteLength(c.text))
  for(const [i,row] of result.document_page.chunks.entries()){
    assert.equal(row.text,c.stored[i].text);assert.equal(row.page_from,c.chunks[i].pageFrom)
    assert.deepEqual(row.heading_path,c.chunks[i].headingPath)
  }
  await page.keyboard.press('Escape')
}
try{
  for(const [i,c] of cases.entries()){
    await launch(build.uiTest,c.path)
    await page.getByRole('button',{name:'Import document',exact:true}).click()
    await expect(page.locator('.library__table tbody tr')).toHaveCount(i+2,{timeout:30000})
    const again=await invoke({action:'import'})
    assert.equal(again.documents.length,i+2,'same-source import is idempotent')
    c.id=again.documents.find(d=>d.source_path===c.path).id
    if(c.name.startsWith('nul')||c.name==='astral_cut_1')assert.match(again.message,/embedding is unavailable/)
    await readCase(c)
    phases.push(`ui-test-import-source-${c.name}`)
    await close()
  }
  await launch(build.normal)
  for(const c of cases)await readCase(c)
  phases.push('normal-reopen-ordered-stored-text-hash-heading-page-parity')
  await page.getByRole('button',{name:'markdown_table.md',exact:true}).click()
  await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toBeVisible()
  await page.screenshot({path:join(out,'document-chunks-normal-reader.png'),fullPage:true,animations:'disabled'})
  await page.keyboard.press('Escape')
  await page.getByLabel('Search documents').fill('Berlin')
  await page.getByRole('button',{name:'Search',exact:true}).click()
  await expect(page.locator('.hit')).not.toHaveCount(0)
  phases.push('legacy-original-lexical-source-still-readable')
  await page.getByRole('button',{name:'Lock',exact:true}).click()
  await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  assert(await invoke({action:'document',document_id:cases[0].id,workspace:credentials.workspaceId,offset:0}).then(()=>false,()=>true))
  phases.push('normal-lock-rejects-late-source-read')
  await close()
  for(const c of cases)assert.equal(await readFile(c.path,'utf8'),c.text)
  for(const [i,n] of ['original-v6.vault','original-meta.db'].entries())assert((await readFile(join(fixtures,n))).equals(originals[i]))
  assert.deepEqual(errors,[])
  await writeFile(join(out,'native-document-chunks-result.json'),JSON.stringify({passed:true,profile,build,phases,errors,harnessSha256:hash(await readFile(new URL(import.meta.url))),limits:'ui-test picker adapter imports; normal executable reopens/reads actual encrypted records; OS picker untested. No model/GPU/tokenizer/performance/installer or full parity claim.'},null,2))
}catch(error){if(page&&!page.isClosed())await page.screenshot({path:join(out,'document-chunks-failure.png'),fullPage:true}).catch(()=>{});throw error}
finally{await close()}
