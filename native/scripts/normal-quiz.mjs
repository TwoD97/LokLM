// Real seeded encrypted persistence and UI; no generation/model-success adapter.
// This harness is source-prepared, not an assertion that it has been run.
import {chromium,expect} from 'file:///C:/Users/2D-Base/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {cp,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
assert.equal(process.env.LOKLM_QUIZ_SUPERVISED,'1','Run only in the assigned supervised native-app slot')
const args=process.argv.slice(2);assert.equal(args.length,3,'buildDir preparedSyntheticFixture freshOutput')
const [buildDir,fixture,output]=args.map(p=>resolve(p));await mkdir(output)
const hash=b=>createHash('sha256').update(b).digest('hex')
const build=JSON.parse(await readFile(join(buildDir,'result.json'),'utf8'));assert.equal(build.state,'passed')
const exe=join(buildDir,'loklm-native.exe');assert.equal(hash(await readFile(exe)),build.executable.sha256)
const seed=JSON.parse(await readFile(join(fixture,'fixture.json'),'utf8'));assert.equal(seed.synthetic,true)
const credentials=JSON.parse(await readFile('native/crates/core/tests/fixtures/synthetic-credentials.json','utf8'))
assert.equal(seed.workspace,credentials.workspaceId)
const originalNames=['loklm.vault',join('workspaces','ws-1','meta.db')]
const originals=await Promise.all(originalNames.map(n=>readFile(join(fixture,'vault',n))))
assert.equal(hash(originals[0]),seed.originalVaultSha256)
const vault=join(output,'vault');await cp(join(fixture,'vault'),vault,{recursive:true,errorOnExist:true,force:false})
let child,browser,page,launches=0
const errors=[],phases=[],languageCases=[]
const invoke=input=>page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input)
const api=(command,data={})=>invoke({action:'quiz',command,workspace:seed.workspace,...data})
const dictionary=JSON.parse(await readFile('native/quiz-reference-dict.json','utf8'))[seed.uiLanguage]
const keys={'New Quiz':'quiz.list.newQuiz','Start':'quiz.list.start','Test':'quiz.runner.modeTest','Submit':'quiz.runner.submit','Back to list':'quiz.results.backToList','View source':'quiz.card.viewSource','Generate':'quiz.create.generate','Delete deck':'quiz.list.deleteDeck'}
const label=name=>dictionary[keys[name]]??dictionary['common.'+name.toLowerCase()]??name
const click=name=>page.getByRole('button',{name:label(name),exact:true}).click()
const readyCard=()=>page.locator('.quiz-card').filter({has:page.getByRole('heading',{name:seed.ready.deck.name,exact:true})})
const question=()=>page.locator('.quiz-card-q')
async function unlock(){
  await page.getByLabel('Password',{exact:true}).fill(credentials.password);await click('Unlock')
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(seed.workspace));await click('Quiz')
  await expect(readyCard()).toBeVisible()
}
async function launch(){
  const webview=join(output,`webview-${++launches}`)
  child=spawn(exe,[],{cwd:buildDir,windowsHide:true,stdio:'ignore',env:{...process.env,
    LOKLM_NATIVE_DATA_DIR:vault,WEBVIEW2_USER_DATA_FOLDER:webview,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--disable-gpu --remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}})
  let port
  for(let start=Date.now();Date.now()-start<45000;){
    assert.equal(child.exitCode,null)
    try{port=Number((await readFile(join(webview,'EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}
    await new Promise(r=>setTimeout(r,100))
  }
  assert.ok(port);browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>errors.push(e.message));await unlock()
}
async function close(){
  if(page&&!page.isClosed())await invoke({action:'close'}).catch(()=>{})
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),new Promise(r=>setTimeout(r,10000))])
  await browser?.close().catch(()=>{});browser=null
  assert.ok(!child||child.exitCode!==null,'Owned app failed to close; supervisor must clean up its process tree')
}
async function observeAndHold(){
  await page.evaluate(()=>{
    const probe={calls:[],hold:null,release:null},fetch=window.fetch
    window.fetch=async function(resource,options){
      let body;if(String(resource).endsWith('/dispatch')&&typeof options?.body==='string'){try{body=JSON.parse(options.body)}catch{}}
      const input=body?.input;if(input?.action!=='quiz')return fetch.call(this,resource,options)
      probe.calls.push(input);const response=await fetch.call(this,resource,options)
      if(probe.hold!==input.command)return response
      // Hold only a real completed backend response: no fake score/receipt.
      const bytes=await response.arrayBuffer();await new Promise(r=>probe.release=r)
      return new Response(bytes,{status:response.status,headers:response.headers})
    };window.__quizProbe=probe
  })
}
async function chooseCorrect(){
  const stem=await question().locator('.quiz-card-q__stem').textContent()
  const stored=seed.ready.questions.find(q=>q.stem===stem);assert.ok(stored)
  const option=question().locator('.quiz-opt').filter({has:page.getByText(stored.options[stored.correctIndex],{exact:true})})
  await option.click();return stored
}
async function startTest(){
  await readyCard().getByRole('button',{name:label('Start'),exact:true}).click();await expect(question()).toBeVisible()
  await page.getByRole('button',{name:label('Test'),exact:true}).click();await expect(page.getByRole('button',{name:label('Submit'),exact:true})).toBeDisabled()
}
async function answerTest(){
  for(let i=0;i<seed.ready.questions.length;i++){
    await chooseCorrect();await expect(question().locator('.quiz-card-q__reveal')).toHaveCount(0)
    if(i+1<seed.ready.questions.length)await page.locator('.quiz-runner__footer').getByRole('button',{name:label('Next'),exact:true}).click()
  }
}
try{
  await launch();await observeAndHold()
  const real=await api('get',{deck:seed.ready.deck.id});assert.deepEqual(real.quiz,{...seed.ready,deck:{...seed.ready.deck,workspaceId:seed.workspace}})
  await assert.rejects(invoke({action:'quiz',command:'get',workspace:999999,deck:seed.ready.deck.id}))
  const begun=await api('start',{deck:seed.ready.deck.id,revision:seed.ready.revision})
  const base=(await api('history',{deck:seed.ready.deck.id,offset:0})).history.total
  for(const answers of [[],[{questionId:999,selectedIndex:0}]])await assert.rejects(api('finish',{deck:seed.ready.deck.id,attempt:begun.started.attempt.id,revision:seed.ready.revision,answers}))
  assert.equal((await api('history',{deck:seed.ready.deck.id,offset:0})).history.total,base)
  phases.push('real-seeded-get-start-incomplete-foreign-scope-rejection')
  await readyCard().getByRole('button',{name:label('Start'),exact:true}).click()
  for(let i=0;i<seed.ready.questions.length;i++){
    await chooseCorrect();await expect(question().locator('.quiz-card-q__reveal')).toBeVisible()
    await expect(page.getByRole('button',{name:label('Test'),exact:true})).toBeDisabled()
    for(const option of await question().locator('.quiz-opt').all())await expect(option).toBeDisabled()
    if(i===0){await click('View source');await expect(page.getByRole('dialog',{name:'Indexed source reader'})).toContainText('ALPHA-47');await click('Close source')}
    await page.keyboard.press('Enter')
  }
  await expect(page.locator('.quiz-results__score-num')).toHaveText('3/3')
  let history=(await api('history',{deck:seed.ready.deck.id,offset:0})).history
  assert.equal(history.total,base+1);assert.equal(history.items[0].score,3)
  const finishCall=await page.evaluate(()=>window.__quizProbe.calls.findLast(c=>c.command==='finish'))
  const repeated=await api('finish',finishCall);assert.deepEqual(repeated.attempt,history.items[0])
  const wrong=structuredClone(finishCall);wrong.answers[0].selectedIndex=(wrong.answers[0].selectedIndex+1)%4;await assert.rejects(api('finish',wrong))
  phases.push('real-practice-keyboard-source-mapping-score-idempotence')
  await click('Back to list');await startTest();await chooseCorrect()
  await page.locator('.quiz-runner__footer').getByRole('button',{name:label('Next'),exact:true}).click();await click('Back')
  await question().locator('.quiz-opt').first().click();await chooseCorrect();await answerTest()
  await click('Submit');await expect(page.locator('.quiz-results__score-num')).toHaveText('3/3')
  await page.screenshot({path:join(output,'quiz-results.png'),fullPage:true,animations:'disabled'})
  phases.push('real-test-back-edit-complete-submit-results-history')
  await click('Back to list');await startTest();await answerTest()
  await page.evaluate(()=>window.__quizProbe.hold='finish');await click('Submit')
  await expect.poll(()=>page.evaluate(()=>Boolean(window.__quizProbe.release))).toBe(true)
  const committed=(await api('history',{deck:seed.ready.deck.id,offset:0})).history
  assert.equal(committed.total,base+3)
  await click('Lock');await expect(page.getByLabel('Password',{exact:true})).toBeVisible()
  await page.evaluate(()=>{window.__quizProbe.hold=null;window.__quizProbe.release()})
  await unlock();await expect(page.locator('.quiz-results__score-num')).toHaveCount(0)
  assert.equal((await api('history',{deck:seed.ready.deck.id,offset:0})).history.total,base+3)
  phases.push('actual-committed-finish-held-response-lock-retirement')
  const appLanguage=(await api('list',{offset:0})).quiz_language
  assert.equal(appLanguage,seed.uiLanguage)
  for(const [request,language] of [['auto','en'],['de','de']]){
    const name=`No model ${request}`
    await click('New Quiz');await page.locator('.quiz-field__input').fill(name)
    await page.getByText('Quiz ALPHA-47',{exact:true}).locator('..').locator('input').check()
    const languageOptions=page.locator('.quiz-segmented')
    await expect(languageOptions.getByRole('button',{pressed:true})).toHaveText(seed.uiLanguage==='de'?'Dokumentsprache':'Document language')
    if(request==='de'){
      const translate=languageOptions.getByRole('button',{name:seed.uiLanguage==='de'?'Ins Deutsche übersetzen':'Translate to German',exact:true})
      await translate.click()
      await expect(translate).toHaveAttribute('aria-pressed','true')
    }
    await expect(page.getByRole('button',{name:label('Generate'),exact:true})).toBeEnabled();await click('Generate')
    const failed=page.locator('.quiz-card').filter({has:page.getByRole('heading',{name,exact:true})})
    await expect(failed).toContainText('model_not_ready')
    await expect(failed.getByText(language.toUpperCase(),{exact:true})).toBeVisible()
    const createCall=await page.evaluate(()=>window.__quizProbe.calls.findLast(c=>c.command==='create'))
    assert.equal(createCall.language,request)
    const storedDeck=(await api('list',{offset:0})).quizzes.items.find(deck=>deck.name===name)
    assert.equal(storedDeck.language,language)
    languageCases.push({appLanguage,requestedLanguage:createCall.language,deckLanguage:storedDeck.language})
    await failed.getByRole('button',{name:label('Retry'),exact:true}).click();await expect(failed).toContainText('model_not_ready')
    await failed.getByRole('button',{name:label('Delete deck'),exact:true}).click();await failed.getByRole('button',{name:label('Delete'),exact:true}).click();await expect(failed).toHaveCount(0)
  }
  phases.push('real-create-estimate-model-readiness-failure-retry-delete')
  const status=await invoke({action:'status'});assert.deepEqual(status.models,{generator:false,embedding:false,reranker:false});assert.equal(status.gpu.inventory_current,false)
  await close();await launch()
  assert.deepEqual((await api('history',{deck:seed.ready.deck.id,offset:0})).history,committed)
  const current=(await api('get',{deck:seed.ready.deck.id})).quiz
  await api('delete',{deck:seed.ready.deck.id,revision:current.revision});await assert.rejects(api('get',{deck:seed.ready.deck.id}))
  await assert.rejects(api('history',{deck:seed.ready.deck.id,offset:0}));await close()
  phases.push('real-restart-completed-receipts-delete-cascade')
  assert.deepEqual(errors,[])
  assert.deepEqual(await Promise.all(originalNames.map(n=>readFile(join(fixture,'vault',n)))),originals)
  await writeFile(join(output,'result.json'),JSON.stringify({passed:true,phases,errors,languageCases,executable:build.executable,scope:'Real seeded encrypted persistence and play/score/restart; model/GPU generation and quality remain untested. Response hold delays real committed output only.',fixtureHashes:originals.map(hash)},null,2))
}catch(error){await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,phases,errors},null,2));if(page&&!page.isClosed())await page.screenshot({path:join(output,'failure.png'),fullPage:true}).catch(()=>{});throw error}finally{await close()}
