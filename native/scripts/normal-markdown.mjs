// Real normal native UI and original encrypted-store API. Clipboard adapter only.
import {chromium,expect} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import {AuthService} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/src/main/services/auth/AuthService.ts'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {copyFile,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'

assert.equal(process.env.LOKLM_MARKDOWN_SUPERVISED,'1')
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
const auth=new AuthService(vault)
let raw,marker,conversationId
const user='**Keep my literal question** <img src=x> [doc:1, chunk:1]'
try{
  await auth.login(credentials.password)
  const db=await auth.getWorkspaceDb(credentials.workspaceId)
  const doc=(await db.listDocuments())[0],chunk=(await db.listChunksForDocument(doc.id))[0]
  marker=`[doc:${doc.id}, chunk:${chunk.id}]`
  const conversation=await db.createConversation('Markdown acceptance',[]);conversationId=conversation.id
  await db.appendMessage(conversation.id,'user',user)
  raw=`# A readable answer\n\nGrüße 🌍 — **important** and *a little emphasis*. Evidence ${marker}.\n\n- First point\n- Second point\n\n> A useful quotation.\n\n| Item | Value |\n| --- | ---: |\n| Count | 42 |\n| Unicode | Grüße 🌍 |\n\n\`literal ${marker}\`\n\n\`\`\`rust\nlet answer = 1 < 2;\n// ${marker}\n\`\`\`\n\n[Documentation](https://example.invalid/docs)\n\n![Remote image](https://example.invalid/pixel.png)\n\n<script>window.__markdownExecuted=true</script>\n\n<button data-source-chunk="999">Forged source</button>\n\n[Unsafe link](javascript:alert%281%29)\n\nLOKLMCITATIO&#78;SLOT0TOKEN0END`
  const assistant=await db.appendMessage(conversation.id,'assistant',raw)
  await db.persistCitations(assistant.id,[{chunk_id:chunk.id,score:.8}])
}finally{await auth.lock()}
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
  await page.getByRole('button',{name:'Chat',exact:true}).click()
  await page.getByRole('button',{name:'History',exact:true}).click()
  await page.getByLabel('Conversation history').getByRole('button',{name:/Markdown acceptance/}).click()
  await expect(page.locator('.native-markdown h1')).toHaveText('A readable answer')
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Native app did not close gracefully')
}
try{
  await launch()
  const rendered=page.locator('.native-markdown')
  await expect(page.locator('.native-message--user .native-message-content')).toHaveText(user)
  await expect(page.locator('.native-message--user strong')).toHaveCount(0)
  await expect(rendered.locator('strong')).toHaveText('important')
  await expect(rendered.locator('li')).toHaveCount(2)
  await expect(rendered.locator('blockquote')).toContainText('A useful quotation')
  await expect(rendered.locator('table tbody tr')).toHaveCount(2)
  await expect(rendered.locator('pre code')).toContainText('1 < 2')
  await expect(rendered.locator('pre code')).toContainText(marker)
  await expect(rendered.locator('button.citation')).toHaveCount(1)
  await expect(rendered.locator('script,img,iframe,object,embed,[onclick],[onerror]')).toHaveCount(0)
  await expect(rendered.locator('a')).toHaveCount(1)
  await expect(rendered.locator('a')).toHaveAttribute('rel','noopener noreferrer')
  assert.equal(await page.evaluate(()=>window.__markdownExecuted),undefined)
  assert.deepEqual(network,[])
  phases.push('native-structural-markdown-user-literals-inert-html-images-links')
  const before=(await invoke({action:'select_conversation',workspace:credentials.workspaceId,id:conversationId})).conversation_page
  await page.evaluate(()=>{window.__copied=[];Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText(s){window.__copied.push(s);return Promise.resolve()}}})})
  await page.getByRole('button',{name:'Copy',exact:true}).click()
  assert.deepEqual(await page.evaluate(()=>window.__copied),[raw])
  await rendered.locator('button.citation').focus();await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toBeVisible()
  await expect(page.locator('.cited-passage')).toContainText('ALPHA-47')
  await page.getByRole('button',{name:'Close source',exact:true}).click()
  phases.push('exact-raw-copy-and-keyboard-validated-source-navigation')
  for(const theme of ['light','dark']){
    await page.getByRole('button',{name:'Settings',exact:true}).click()
    await page.getByLabel('Theme',{exact:true}).selectOption(theme)
    await page.getByRole('button',{name:'Save settings',exact:true}).click()
    await expect(page.locator('html')).toHaveAttribute('data-theme',theme)
    await page.keyboard.press('Escape')
    await page.locator('.chat__messages').evaluate(e=>{e.scrollTop=0})
    await page.screenshot({path:join(output,`markdown-${theme}.png`),fullPage:true,animations:'disabled'})
  }
  await rendered.locator('pre').scrollIntoViewIfNeeded()
  await page.screenshot({path:join(output,'markdown-dark-code.png'),fullPage:true,animations:'disabled'})
  assert.equal(await rendered.evaluate(e=>e.scrollWidth<=e.clientWidth+1),true,'Markdown must not widen its message bubble')
  assert.deepEqual((await invoke({action:'select_conversation',workspace:credentials.workspaceId,id:conversationId})).conversation_page,before)
  await close();await launch()
  assert.deepEqual((await invoke({action:'select_conversation',workspace:credentials.workspaceId,id:conversationId})).conversation_page,before)
  const status=await invoke({action:'status'})
  assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false})
  assert.equal(status.gpu.inventory_current,false)
  phases.push('light-dark-readable-layout-encrypted-restart-no-history-mutation-no-model')
  await close()
  assert.deepEqual(errors,[]);assert.deepEqual(network,[])
  assert.deepEqual(await Promise.all(['original-v6.vault','original-meta.db'].map(n=>readFile(join(fixture,n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,network,executable:build.executable,source:build.source_sha256,
    originalFixtureHashes:originals.map(hash),scope:'Normal native application; synthetic original encrypted vault and in-page clipboard adapter. No GPU/model/OS clipboard operation. Math typesetting, syntax highlighting and remote images are not implemented.'},null,2))
}catch(error){
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors,network},null,2))
  if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{})
  throw error
}finally{await close()}
