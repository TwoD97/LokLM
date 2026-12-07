// Separate real-model acceptance. Never imported by the no-model harness.
import {chromium,expect} from 'file:///C:/Users/2D-Base/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {createReadStream,createWriteStream} from 'node:fs'
import {cp,mkdir,readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
import {assertQuizPublication} from './quiz-gpu-assertions.mjs'

assert.equal(process.env.LOKLM_QUIZ_GPU_SUPERVISED,'1')
assert.equal(process.argv.length,7,'build fixture freshOutput pinnedModel registryIndex')
const [buildDir,fixture,output,model]=process.argv.slice(2,6).map(p=>resolve(p))
const indexText=process.argv[6],registryIndex=Number(indexText)
assert.ok(/^\d+$/.test(indexText)&&Number.isSafeInteger(registryIndex))
const seconds=Number(process.env.LOKLM_QUIZ_GPU_SECONDS)
assert.ok(Number.isInteger(seconds)&&seconds>=120&&seconds<=1800)
const deadline=Date.now()+seconds*1000,sleep=ms=>new Promise(r=>setTimeout(r,ms))
const sha=bytes=>createHash('sha256').update(bytes).digest('hex')
const fileHash=async path=>{const h=createHash('sha256');for await(const b of createReadStream(path)){assert.ok(Date.now()<deadline);h.update(b)}return h.digest('hex')}
const modelSha=await fileHash(model)
assert.equal(modelSha,'00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4')
const manifestBytes=await readFile(join(buildDir,'result.json'))
assert.equal(sha(manifestBytes),process.env.LOKLM_QUIZ_GPU_BUILD_MANIFEST_SHA256,'Build receipt differs from approved content')
const build=JSON.parse(manifestBytes.toString('utf8'))
assert.equal(build.state,'passed');assert.equal(build.normal_executable,true);assert.deepEqual(build.features,['gpu-cuda'])
assert.equal(build.source_commit,process.env.LOKLM_QUIZ_GPU_SOURCE_COMMIT);assert.equal(build.source_unchanged,true)
const exe=join(buildDir,'loklm-native.exe');assert.equal(await fileHash(exe),build.executable.sha256)
const seed=JSON.parse(await readFile(join(fixture,'fixture.json'),'utf8'));assert.equal(seed.synthetic,true)
const credentials=JSON.parse(await readFile('native/crates/core/tests/fixtures/synthetic-credentials.json','utf8'))
assert.equal(seed.workspace,credentials.workspaceId)
const originals=await Promise.all(['loklm.vault',join('workspaces','ws-1','meta.db')].map(n=>readFile(join(fixture,'vault',n))))
assert.equal(sha(originals[0]),seed.originalVaultSha256)
await mkdir(output);const vault=join(output,'vault')
await cp(join(fixture,'vault'),vault,{recursive:true,errorOnExist:true,force:false})
const report={state:'running',model_execution:true,model:{path:model,sha256:modelSha},
  executable:build.executable,registryIndex,fixtureHashes:originals.map(sha),phases:[],generations:[],errors:[],external:[],
  buildSourceCommit:build.source_commit,buildManifestSha256:sha(manifestBytes),
  modelGraphSource:Object.fromEntries(Object.entries(build.source_sha256??{}).filter(([p])=>/native[\\/]crates[\\/]inference[\\/]|native[\\/]desktop[\\/]src[\\/]quiz.rs/.test(p))),
  quality:'pending independent source/answer/language review',
  gpuProof:'Actual load placement retained. Per-decode GPU evidence is enforced inside Model::generate_quiz but not exposed by normal Quiz IPC; no independent kernel/full-offload measurement claimed.'}
let child,browser,page,nativeLog
// BEGIN PURE LIFECYCLE HELPERS (mock-tested without importing this harness).
async function cleanupBound(promise,label,ms=2000){
  let timer
  try{return await Promise.race([promise,new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error(`Cleanup deadline: ${label}`)),ms)})])}
  finally{clearTimeout(timer)}
}
function observeLoad(promise,receipt,persist){
  return promise.then(async value=>{
    Object.assign(receipt,{state:'resolved',settledAt:Date.now(),value})
    await persist(receipt);return value
  },async error=>{
    Object.assign(receipt,{state:'rejected',settledAt:Date.now(),error:String(error)})
    try{await persist(receipt)}catch(writeError){receipt.persistenceError=String(writeError)}
    throw error
  })
}
async function closeOwnedApp(page,child,receipt,{dispatchMs=5000,exitMs=10000}={}){
  receipt.closeTeardownObserved=false;receipt.closeTeardownAccepted=false;receipt.closeDispatched=false
  if(!child||!Number.isSafeInteger(child.pid)||child.pid<=0)throw new Error('No matching spawned app child for close')
  const pid=child.pid
  receipt.closeChildPid=pid
  if(child.exitCode!==null||child.signalCode!=null){
    receipt.childExit={pid,code:child.exitCode,signal:child.signalCode??null,observedAt:Date.now(),observedVia:'child-process-state-before-close'}
    throw new Error('Spawned app exited before close dispatch')
  }
  if(!page||page.isClosed())throw new Error('App page closed before close dispatch')
  let onExit
  const exited=new Promise(resolve=>{
    onExit=(code,signal)=>{
      receipt.childExit={pid,code,signal:signal??null,observedAt:Date.now(),observedVia:'spawned-child-exit-event'}
      resolve(receipt.childExit)
    }
    // Subscribe before dispatch so immediate normal teardown cannot lose exit.
    child.once('exit',onExit)
  })
  let dispatchError
  try{
    receipt.closeDispatched=true;receipt.closeRequestedAt=Date.now()
    try{
      await cleanupBound(page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})),'close dispatch',dispatchMs)
    }catch(error){
      dispatchError=error;receipt.closeDispatchError=String(error)
      receipt.closeTeardownObserved=error?.message==='page.evaluate: Target page, context or browser has been closed'
    }
    const exit=await cleanupBound(exited,'app exit',exitMs)
    if(child.pid!==pid||exit.pid!==pid||exit.code!==0||exit.signal!==null||child.exitCode!==0||child.signalCode!=null){
      throw new Error('Matching spawned app did not confirm exit code 0 without signal')
    }
    if(dispatchError&&!receipt.closeTeardownObserved)throw dispatchError
    receipt.closeTeardownAccepted=receipt.closeTeardownObserved
  }finally{child.removeListener('exit',onExit)}
}
// END PURE LIFECYCLE HELPERS
const persist=(name,value)=>cleanupBound(writeFile(join(output,name),JSON.stringify(value,null,2)),name,3000)
async function bounded(promise,label,max=300000){
  const ms=Math.min(max,deadline-Date.now());assert.ok(ms>0,`Deadline before ${label}`)
  let timer;try{return await Promise.race([promise,new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error(`Deadline: ${label}`)),ms)})])}finally{clearTimeout(timer)}
}
const invoke=input=>bounded(page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input),input.action)
const api=(command,data={})=>invoke({action:'quiz',command,workspace:seed.workspace,...data})
async function unlock(){
  await page.getByLabel('Password',{exact:true}).fill(credentials.password)
  await page.getByRole('button',{name:'Unlock',exact:true}).click()
  await page.getByLabel('Workspace',{exact:true}).selectOption(String(seed.workspace))
  await page.getByRole('button',{name:'Quiz',exact:true}).click()
  await expect(page.locator('.quiz-card').filter({has:page.getByRole('heading',{name:seed.ready.deck.name,exact:true})})).toBeVisible()
}
async function launch(){
  const webview=join(output,'webview')
  nativeLog=createWriteStream(join(output,'native.log'),{flags:'wx'})
  nativeLog.on('error',error=>{report.nativeLogError=String(error)})
  child=spawn(exe,[],{cwd:buildDir,windowsHide:true,stdio:['ignore','pipe','pipe'],env:{...process.env,
    LOKLM_NATIVE_DATA_DIR:vault,WEBVIEW2_USER_DATA_FOLDER:webview,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}})
  child.stdout.pipe(nativeLog,{end:false});child.stderr.pipe(nativeLog,{end:false})
  let spawnError;child.on('error',e=>{spawnError=e})
  let port;for(const start=Date.now();Date.now()-start<45000;){
    if(spawnError)throw spawnError;assert.equal(child.exitCode,null)
    try{port=Number((await readFile(join(webview,'EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}
    await sleep(100)
  }
  assert.ok(port);browser=await bounded(chromium.connectOverCDP(`http://127.0.0.1:${port}`),'CDP',15000)
  page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>report.errors.push(e.message))
  page.on('request',r=>{if(/^https?:/.test(r.url())&&!['tauri.localhost','ipc.localhost'].includes(new URL(r.url()).hostname))report.external.push(new URL(r.url()).origin)})
  await unlock()
}
async function close(){
  const failures=[]
  async function attempt(promise,label,ms){try{await cleanupBound(promise,label,ms)}catch(error){failures.push(String(error))}}
  await attempt(closeOwnedApp(page,child,report),'owned app close',17000)
  if(browser)await attempt(browser.close(),'browser close',5000)
  child?.stdout?.unpipe(nativeLog);child?.stderr?.unpipe(nativeLog)
  if(nativeLog){await attempt(new Promise((resolve,reject)=>{nativeLog.once('error',reject);nativeLog.end(resolve)}),'native log close',2000);nativeLog.destroy()}
  if(child&&child.exitCode===null)failures.push('App still running; supervisor must clean its owned tree')
  if(failures.length)throw new Error(failures.join('; '))
}
async function picker(){
  assert.ok(process.env.LOKLM_QUIZ_PICKER_PYTHON)
  const p=spawn(process.env.LOKLM_QUIZ_PICKER_PYTHON,['-B','native/scripts/quiz_model_picker.py','--pid',String(child.pid),'--model',model],
    {windowsHide:true,stdio:['ignore','pipe','pipe']})
  let stdout='',stderr='',code=null,pickerError
  p.stdout.on('data',b=>stdout=(stdout+b).slice(0,2*1024*1024));p.stderr.on('data',b=>stderr=(stderr+b).slice(0,16*1024))
  try{code=await bounded(new Promise((resolve,reject)=>{p.once('error',reject);p.once('exit',resolve)}),'owned picker',35000)}
  catch(error){pickerError=String(error)}
  await persist('picker.json',{code,stdout,stderr,error:pickerError})
  if(pickerError)throw new Error(pickerError)
  assert.equal(code,0,stderr);return JSON.parse(stdout)
}
async function load(){
  const found=(await invoke({action:'discover_gpu',workspace:seed.workspace})).status
  assert.equal(found.gpu.build.compiled_gpu_backend,'cuda');assert.equal(found.gpu.build.cpu_fallback,false)
  const matches=found.gpu.devices.filter(d=>d.device.backend==='cuda'&&d.device.registry_index===registryIndex)
  assert.equal(matches.length,1)
  const selected=(await invoke({action:'select_gpu',workspace:seed.workspace,revision:found.gpu.revision,backend:'cuda',registry_index:registryIndex})).status
  assert.deepEqual(selected.gpu.selected,matches[0].device)
  // Start real production IPC, then drive only the exact app-owned OS picker.
  report.loadModel={state:'pending',requestedAt:Date.now(),workspace:seed.workspace,gpuRevision:selected.gpu.revision}
  const loading=observeLoad(invoke({action:'load_model',workspace:seed.workspace,kind:'generator',gpu_revision:selected.gpu.revision}),
    report.loadModel,receipt=>persist('load-model.json',receipt))
  loading.catch(()=>{})
  report.picker=await picker();const loaded=await loading
  assert.equal(loaded.message,'Model loaded');const placement=loaded.status.gpu.loaded.generator
  assert.deepEqual(placement.device,{backend:'cuda',registry_index:registryIndex})
  assert.equal(placement.requested_layers,33);assert.ok(placement.allocated_weight_bytes>0&&placement.weight_regions>0)
  assert.equal(placement.observation,'load_placement');report.gpu={inventory:matches[0],placement}
}
async function generate(view,retirement=null,probeAdmission=false){
  const record={deck:view.deck.id,language:view.deck.language,retirement,events:[],polls:[],startedAt:new Date().toISOString()}
  report.generations.push(record)
  await page.evaluate(({workspace,deck,revision,retirement,probeAdmission,registryIndex})=>{
    const state={events:[],settled:false,result:null,error:null,retirement:null,admission:null},stream=new window.__TAURI__.core.Channel()
    window.__realQuiz=state
    const call=input=>window.__TAURI__.core.invoke('dispatch',{input})
    stream.onmessage=event=>{
      state.events.push(event)
      if(event.type==='starting'&&probeAdmission&&!state.admission){
        state.admission={trigger:event,settled:false,probes:[],error:null}
        const probes=[
          {name:'stale-delete',reject:true,input:{action:'quiz',command:'delete',workspace,deck,revision:'0'.repeat(64)}},
          {name:'foreign-workspace-gpu-selection',reject:true,input:{action:'select_gpu',workspace:999999,revision:0,backend:'cuda',registry_index:registryIndex}},
          {name:'select-current-workspace',reject:false,input:{action:'select_workspace',id:workspace}},
          {name:'select-invalid-workspace',reject:true,input:{action:'select_workspace',id:999999}},
        ]
        ;(async()=>{
          for(const probe of probes){
            const row={...probe,requestedAt:Date.now(),before:await call({action:'quiz',command:'list',workspace,offset:0})}
            state.admission.probes.push(row)
            try{row.value=await call(probe.input)}catch(error){row.error=String(error)}
            row.after=await call({action:'quiz',command:'list',workspace,offset:0});row.finishedAt=Date.now()
          }
        })().catch(error=>{state.admission.error=String(error)}).finally(()=>{state.admission.settled=true})
      }
      if(event.type==='unit'&&retirement&&!state.retirement){
        state.retirement={trigger:event,requestedAt:Date.now(),settled:false}
        const input=retirement==='lock'?{action:'lock'}:{action:'quiz',command:'cancel',workspace,deck,operation:event.operation}
        window.__TAURI__.core.invoke('dispatch',{input}).then(value=>{state.retirement.value=value},error=>{state.retirement.error=String(error)}).finally(()=>{state.retirement.settled=true})
      }
    }
    window.__TAURI__.core.invoke('dispatch',{input:{action:'quiz',command:'generate',workspace,deck,revision,stream}})
      .then(value=>{state.result=value},error=>{state.error=String(error)}).finally(()=>{state.settled=true})
  },{workspace:seed.workspace,deck:view.deck.id,revision:view.revision,retirement,probeAdmission,registryIndex})
  try{
    for(;;){
      const state=await bounded(page.evaluate(()=>window.__realQuiz),'generation state',10000)
      Object.assign(record,state)
      if(state.settled&&(!state.retirement||state.retirement.settled)&&(!state.admission||state.admission.settled))break
      if(!retirement){
        const poll=await api('get',{deck:view.deck.id})
        // Retain the observation before asserting, including malformed partial
        // publication, so a failed run cannot erase the offending receipt.
        record.polls.push({observedAt:Date.now(),status:poll.quiz.deck.status,
          questionCount:poll.quiz.questions.length,storedQuestionCount:poll.quiz.deck.questionCount,job:poll.quiz_job})
        assertQuizPublication(poll.quiz)
      }
      await sleep(500)
    }
    assert.ok(record.events.length>0)
    const operation=record.events[0].operation,epoch=record.events[0].epoch
    assert.ok(Number.isSafeInteger(operation)&&operation>0)
    for(const event of record.events){
      assert.equal(event.workspace,seed.workspace);assert.equal(event.deck,view.deck.id)
      assert.equal(event.operation,operation);assert.equal(event.epoch,epoch)
    }
    if(retirement){
      assert.ok(record.retirement?.settled);assert.equal(record.retirement.error,undefined)
      assert.ok(record.error,'Cancellation lost publication race: not accepted as cancellation proof')
      assert.equal(record.result,null);assert.ok(!record.events.some(e=>e.type==='done'))
    }else{
      assert.equal(record.error,null);assert.ok(record.result)
      assertQuizPublication(record.result.quiz,{requireReady:true})
      record.finalPersisted=await api('get',{deck:view.deck.id})
      assertQuizPublication(record.finalPersisted.quiz,{requireReady:true})
      assert.deepEqual(record.finalPersisted.quiz,record.result.quiz)
      for(const poll of record.polls.filter(p=>p.status==='ready'))assert.equal(poll.questionCount,record.result.quiz.questions.length)
      record.publicationCoverage=record.polls.some(p=>p.status!=='ready')
        ?'non-ready observations contained zero questions; final ready count consistent'
        :'timing-inconclusive: no non-ready poll observed; final ready count consistent'
    }
    if(probeAdmission){
      assert.ok(record.admission?.settled);assert.equal(record.admission.error,null)
      assert.equal(record.admission.probes.length,4)
      for(const row of record.admission.probes){
        if(row.reject){assert.ok(row.error,`${row.name} unexpectedly admitted`);assert.doesNotMatch(row.error,/missing field|unknown variant|invalid type/i)}
        else assert.equal(row.error,undefined)
        assert.equal(row.after.workspace,seed.workspace)
        const before=row.before.quiz_job,after=row.after.quiz_job
        row.overlapped=before?.operation===record.admission.trigger.operation&&after?.operation===before.operation
        if(row.overlapped){assert.equal(before.stopping,false);assert.equal(after.stopping,false);assert.equal(after.epoch,before.epoch)}
        row.coverage=row.overlapped?'same-live-job-preserved':'timing-inconclusive; final ready alone does not prove active overlap'
      }
    }
    return record
  }finally{await writeFile(join(output,`generation-${view.deck.id}.json`),JSON.stringify(record,null,2))}
}
async function noJob(){
  for(;;){const value=await api('list',{offset:0});if(value.quiz_job===null)return;assert.ok(Date.now()<deadline);await sleep(100)}
}
const texts={
  en:'# ALPHA-47 project\n\nThe ALPHA-47 project starts on Monday. Its coordinator is Mira. The review takes place on Tuesday. The final delivery is on Friday. The team meets in room 204. The budget is 700 euros.\n',
  de:'# BETA-62-Projekt\n\nDas BETA-62-Projekt beginnt am Mittwoch. Der Koordinator heißt Jan. Die Prüfung findet am Donnerstag statt. Die endgültige Lieferung erfolgt am Samstag. Das Team trifft sich in Raum 305. Das Budget beträgt 900 Euro.\n',
}
try{
  await launch();await load();report.phases.push('normal-CUDA-discover-select-owned-picker-load')
  const documents={}
  for(const [language,text] of Object.entries(texts)){
    const saved=await invoke({action:'save_translation',workspace:seed.workspace,title:`Synthetic Quiz GPU ${language}`,text,target:language})
    documents[language]=saved.saved_document
    const source=await invoke({action:'document',workspace:seed.workspace,document_id:saved.saved_document,offset:0})
    assert.ok(source.document_page.chunks.length>0)
    await writeFile(join(output,`source-${language}.json`),JSON.stringify({text,sha256:sha(Buffer.from(text)),saved,source,origin:'Authored synthetic facts saved through real generated-document API; no translation/model claim'},null,2))
  }
  assert.equal((await api('list',{offset:0})).quiz_language,seed.uiLanguage)
  assert.equal(seed.uiLanguage,'de','Expected German app language with an English default deck')
  for(const [key,sourceLanguage,requestedLanguage,language] of [
    ['en','en','auto','en'],
    ['de','de','auto','de'],
    ['en-to-de','en','de','de'],
  ]){
    const text=texts[sourceLanguage],document=documents[sourceLanguage]
    const view=(await api('create',{name:`Real ${key} Quiz`,documents:[document],language:requestedLanguage})).quiz
    const generated=await generate(view,null,language==='en'),quiz=generated.result.quiz
    assert.ok(quiz.questions.length>0);assert.equal(quiz.deck.language,language)
    const review=[]
    for(const q of quiz.questions){
      assert.equal(q.options.length,4);assert.ok(q.options.every(o=>o.trim()));assert.ok(q.correctIndex>=0&&q.correctIndex<4)
      assert.ok(q.sourceChunkIds.length>0);const citations=[]
      for(const id of q.sourceChunkIds){const cited=await invoke({action:'source',workspace:seed.workspace,chunk_id:id});assert.equal(cited.source.document_id,document);citations.push(cited)}
      review.push({question:q,selectedModelAnswer:q.options[q.correctIndex],citations,review:{language:null,answerSupported:null,distractorsUnambiguous:null,explanationSupported:null}})
    }
    await writeFile(join(output,`quality-review-${key}.json`),JSON.stringify({language,sourceLanguage,requestedLanguage,appLanguage:seed.uiLanguage,sourceText:text,questions:review,qualityAccepted:false},null,2))
    const started=(await api('start',{deck:quiz.deck.id,revision:quiz.revision})).started
    const answers=quiz.questions.map(q=>({questionId:q.id,selectedIndex:q.correctIndex}))
    const receipt=(await api('finish',{deck:quiz.deck.id,revision:quiz.revision,attempt:started.attempt.id,answers})).attempt
    assert.equal(receipt.score,quiz.questions.length);assert.ok(receipt.finishedAt)
    const history=(await api('history',{deck:quiz.deck.id,offset:0})).history;assert.deepEqual(history.items[0],receipt)
    await writeFile(join(output,`score-${key}.json`),JSON.stringify({receipt,history,scope:'Answers use model-labelled correctIndex; verifies scoring/persistence only, not correctness'},null,2))
  }
  report.phases.push('real-DE-EN-generation-citations-persisted-score-review-pending')
  for(const retirement of ['cancel','lock']){
    const view=(await api('create',{name:`Real retirement ${retirement}`,documents:[documents.en],language:'en'})).quiz
    await generate(view,retirement)
    if(retirement==='lock'){
      const locked=await invoke({action:'status'});assert.equal(locked.unlocked,false);assert.deepEqual(locked.models,{generator:false,embedding:false,reranker:false})
      // Direct production IPC has no renderer state adapter. Reload the real UI
      // from its now-locked backend before authenticating the same copied vault.
      await page.reload()
      await unlock()
    }
    await noJob();const after=(await api('get',{deck:view.deck.id})).quiz
    assert.equal(after.questions.length,0);assert.equal(after.deck.questionCount,0);assert.equal(after.deck.status,'failed')
    assert.equal((await api('history',{deck:view.deck.id,offset:0})).history.total,0)
    report.generations.at(-1).afterRetirement=after
    report.phases.push(`actual-${retirement}-unit-announcement-no-ready-publication`)
  }
  await invoke({action:'unload_models'});assert.deepEqual((await invoke({action:'status'})).models,{generator:false,embedding:false,reranker:false})
  await page.screenshot({path:join(output,'quiz-after-retirement.png'),fullPage:true,animations:'disabled'})
  assert.deepEqual(report.errors,[]);assert.deepEqual(report.external,[])
  report.state='mechanics_passed_quality_review_pending'
}catch(error){
  report.state='failed';report.error=String(error);report.stack=error.stack
  // Persist the original outcome before any modal close or log-drain attempt.
  try{await persist('failure-before-cleanup.json',report)}catch(writeError){report.earlyReportError=String(writeError)}
}
finally{
  try{await close();report.gracefulClose=true}catch(error){report.state='failed';report.cleanupError=String(error)}
  try{
    const unchanged=await cleanupBound(Promise.all(['loklm.vault',join('workspaces','ws-1','meta.db')].map(n=>readFile(join(fixture,'vault',n)))),'fixture verification',3000)
    report.fixtureUnchanged=unchanged.every((b,i)=>b.equals(originals[i]))
    if(!report.fixtureUnchanged)report.state='failed'
  }catch(error){report.state='failed';report.fixtureCheckError=String(error)}
  if(report.nativeLogError)report.state='failed'
  try{await persist('result.json',report)}catch(error){report.state='failed';process.stderr.write(`Final report failed: ${String(error)}\n`)}
  // A modal browser/load promise may retain handles. The supervisor owns and
  // terminates remaining descendants; never wait indefinitely for those handles.
  process.exit(report.state==='failed'?1:0)
}
