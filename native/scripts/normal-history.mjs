// Normal CPU executable, original synthetic Electron fixture copied into a new
// isolated vault. No picker adapter, model, microphone, or personal data.
import {chromium,expect} from '@playwright/test'
import {spawn,execFileSync} from 'node:child_process'
import {copyFile,mkdir,mkdtemp,readFile,rm,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
const profile=await mkdtemp(join(out,'native-history-'))
const fixture=resolve('native/crates/core/tests/fixtures')
const credentials=JSON.parse(await readFile(join(fixture,'synthetic-credentials.json'),'utf8'))
const originalVault=await readFile(join(fixture,'original-v6.vault'))
const originalDb=await readFile(join(fixture,'original-meta.db'))
await mkdir(join(profile,'vault','workspaces','ws-1'),{recursive:true})
await copyFile(join(fixture,'original-v6.vault'),join(profile,'vault','loklm.vault'))
await copyFile(join(fixture,'original-meta.db'),join(profile,'vault','workspaces','ws-1','meta.db'))
const exe=resolve('native/target/release/loklm-native.exe')
const bytes=await readFile(exe)
const hash=buffer=>createHash('sha256').update(buffer).digest('hex')
const build=JSON.parse(await readFile(process.env.LOKLM_NATIVE_BUILD_MANIFEST??'docs/migration/evidence/windows-history-executable.json','utf8'))
const harnessSha256=hash(await readFile(new URL(import.meta.url)))
if(hash(bytes)!==build.sha256)throw new Error('Executable does not match history build manifest')
let child,browser,page;const errors=[],phases=[]
async function launch(){
  await rm(join(profile,'webview','EBWebView','DevToolsActivePort'),{force:true})
  child=spawn(exe,[],{windowsHide:true,env:{...process.env,LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'},stdio:'ignore'})
  let port;const deadline=Date.now()+45000
  while(Date.now()<deadline){try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}await new Promise(r=>setTimeout(r,100))}
  if(!port)throw new Error('No WebView2 debug endpoint')
  browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>errors.push(e.message))
  await page.getByLabel('Password',{exact:true}).waitFor({timeout:30000})
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await expect(page.getByLabel('Workspace',{exact:true})).toBeVisible({timeout:30000})
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(credentials.workspaceId))
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
}
async function close(){
  if(page&&!page.isClosed())await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  if(child&&child.exitCode===null){child.kill();throw new Error('Native process did not close gracefully')}
}
const chat=async()=>page.getByRole('button',{name:'Chat',exact:true}).click()
const library=async()=>page.getByRole('button',{name:'Library',exact:true}).click()
async function selectChat(name){await page.getByRole('button',{name:'History',exact:true}).click();await page.getByLabel('Conversation history').getByRole('button',{name:new RegExp(name)}).click();await expect(page.locator('.chat__header-title')).toHaveText(name)}
async function renameChat(name){await page.getByRole('button',{name:'Rename',exact:true}).click();await page.getByLabel('Conversation title').fill(name);await page.getByRole('button',{name:'Save title',exact:true}).click();await expect(page.locator('.chat__header-title')).toHaveText(name)}
try{
  await launch()
  await expect(page.getByRole('button',{name:'Calendar — still being migrated'})).toBeDisabled()
  await page.getByRole('button',{name:'Settings',exact:true}).click()
  await page.getByLabel('Theme',{exact:true}).selectOption('dark')
  await page.getByRole('button',{name:'Save settings',exact:true}).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme','dark')
  await page.keyboard.press('Escape')
  await page.setViewportSize({width:900,height:620})
  if(!await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth))throw new Error('Horizontal overflow at minimum viewport')
  await page.screenshot({path:join(out,'history-library-dark-minimum.png'),fullPage:true,animations:'disabled'})
  await page.setViewportSize({width:1200,height:800})
  phases.push('dark-theme-and-minimum-900x620-css-viewport')
  await page.screenshot({path:join(out,'history-library-dark.png'),fullPage:true,animations:'disabled'})
  await chat();await selectChat('Synthetic citations')
  await expect(page.locator('.native-message-content').nth(0)).toHaveText('What is the code?')
  await expect(page.locator('.native-message-content').nth(1)).toHaveText('ALPHA-47 [1]')
  await page.getByText('Saved sources',{exact:true}).click()
  await page.locator('.native-saved-sources button').first().click()
  await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toBeVisible()
  await expect(page.locator('.cited-passage')).toContainText('ALPHA-47')
  await page.screenshot({path:join(out,'history-source-reader.png'),fullPage:true,animations:'disabled'})
  await page.keyboard.press('Escape');await expect(page.getByRole('dialog',{name:'Indexed source reader'})).not.toBeVisible()
  await page.getByLabel('Message',{exact:true}).fill('Draft survives tab changes')
  await library();await chat();await expect(page.getByLabel('Message',{exact:true})).toHaveValue('Draft survives tab changes')
  await renameChat('Preserved original conversation')
  phases.push('original-conversation-citations-reader-escape-rename-tab-draft')
  await page.getByRole('button',{name:'New chat',exact:true}).click();await expect(page.locator('.native-message-content')).toHaveCount(0)
  await renameChat('No-model persistence')
  await page.getByLabel('Message',{exact:true}).fill('zzzxnonexistenttopic91827')
  await page.getByRole('button',{name:'Send',exact:true}).click()
  await expect(page.locator('.native-message-content')).toHaveCount(2)
  await expect(page.locator('.native-message-content').first()).toHaveText('zzzxnonexistenttopic91827')
  await page.getByLabel('Message',{exact:true}).fill('ALPHA')
  await page.getByRole('button',{name:'Send',exact:true}).click()
  await expect(page.locator('.native-message-content')).toHaveCount(4)
  await expect(page.locator('.native-message-content').last()).toContainText('The answer could not be completed.')
  phases.push('no-hit-refusal-and-model-unavailable-failure-turns-persisted')
  await page.getByRole('button',{name:'Settings',exact:true}).click()
  await page.getByLabel('Theme',{exact:true}).selectOption('light')
  await page.getByRole('button',{name:'Advanced',exact:true}).click()
  await page.getByLabel('Lock after inactivity').selectOption('5')
  await page.getByRole('button',{name:'Save settings',exact:true}).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme','light')
  await expect(page.getByRole('dialog',{name:'Settings',exact:true})).toContainText('Settings saved')
  await page.screenshot({path:join(out,'history-settings-light.png'),fullPage:true,animations:'disabled'})
  await page.keyboard.press('Escape')
  await page.screenshot({path:join(out,'history-chat-light.png'),fullPage:true,animations:'disabled'})
  const wrong=await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'select_conversation',workspace:999,id:1}}).then(()=>false,()=>true))
  if(!wrong)throw new Error('Wrong workspace history read admitted')
  await close();await launch();await expect(page.locator('html')).toHaveAttribute('data-theme','light')
  await chat();await selectChat('No-model persistence');await expect(page.locator('.native-message-content')).toHaveCount(4)
  await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('button',{name:'Advanced',exact:true}).click();await expect(page.getByLabel('Lock after inactivity')).toHaveValue('5');await page.keyboard.press('Escape')
  phases.push('restart-restores-conversations-theme-security-setting-and-scope-denial')
  await page.getByRole('button',{name:'Delete chat',exact:true}).click();await page.getByRole('button',{name:'Keep chat',exact:true}).click();await expect(page.locator('.native-message-content')).toHaveCount(4)
  await page.getByRole('button',{name:'Delete chat',exact:true}).click();await page.getByRole('button',{name:'Confirm chat deletion',exact:true}).click();await expect(page.locator('.native-message-content')).toHaveCount(0)
  await library();await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  await chat();await selectChat('Preserved original conversation')
  await library();await page.locator('.native-document-link').click();await page.getByRole('button',{name:'Remove from library',exact:true}).click();await page.getByRole('button',{name:'Keep document',exact:true}).click()
  await expect(page.locator('.library__table tbody tr')).toHaveCount(1)
  await page.getByRole('button',{name:'Remove from library',exact:true}).click();await page.getByRole('button',{name:'Confirm removal',exact:true}).click();await expect(page.getByRole('dialog',{name:'Indexed source reader'})).not.toBeVisible()
  await chat();await expect(page.locator('.native-message-content').nth(1)).toHaveText('ALPHA-47 [1]');await expect(page.getByText('Saved sources',{exact:true})).toHaveCount(0)
  phases.push('confirmed-chat-delete-preserves-docs-and-document-removal-retires-saved-links')
  if(process.env.LOKLM_HISTORY_IDLE_ACCEPTANCE==='1'){
    // UI activity, not Status polling, owns the deadline. No shortened test timer.
    const started=Date.now()
    await page.getByLabel('Message',{exact:true}).fill('Synthetic inactivity check')
    await page.getByLabel('Password',{exact:true}).waitFor({state:'visible',timeout:320000})
    const elapsed=Date.now()-started
    if(elapsed<280000||elapsed>320000)throw new Error(`Unexpected five-minute idle duration: ${elapsed}`)
    phases.push(`real-five-minute-idle-lock-${elapsed}ms`)
  }else{
    await page.getByRole('button',{name:'Lock',exact:true}).click();await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  }
  const denied=await page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'list_conversations',workspace:1,offset:0}}).then(()=>false,()=>true))
  if(!denied)throw new Error('Locked history read admitted')
  if(!(await readFile(join(fixture,'original-v6.vault'))).equals(originalVault)||!(await readFile(join(fixture,'original-meta.db'))).equals(originalDb))throw new Error('Original fixture changed')
  if(errors.length)throw new Error(errors.join('; '))
  phases.push('lock-retires-history-and-original-fixtures-unchanged')
  await writeFile(join(out,'normal-history-result.json'),JSON.stringify({passed:true,synthetic:true,normalExecutable:true,exe,bytes:bytes.length,sha256:hash(bytes),harnessSha256,source:build.sourceCommit,acceptanceCheckout:execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),phases,errors,profile,scope:'Original fixture copy; normal CPU executable, no model or microphone. Actual generated answers, cancellation during generation, installer and performance remain separate gates; timer duration is covered only when the real-five-minute phase is present.'},null,2))
}catch(error){if(page&&!page.isClosed())await page.screenshot({path:join(out,'normal-history-failure.png'),fullPage:true,animations:'disabled'}).catch(()=>{});throw error}finally{await close()}
