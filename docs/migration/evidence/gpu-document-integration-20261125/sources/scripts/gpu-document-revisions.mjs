// Real GPU/production-IPC acceptance; ui-test changes file/model pickers only.
// Run only under a bounded Windows Job supervisor owning this process tree.
// No mocked provider, fabricated GPU inventory, database mutation or repaired output.
import {chromium} from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {createHash} from 'node:crypto'
import {createReadStream} from 'node:fs'
import {mkdir,mkdtemp,readFile,writeFile,rm,stat} from 'node:fs/promises'
import {resolve,join,isAbsolute} from 'node:path'

// BEGIN PURE PRICE ASSERTION (standalone source probe; no app/model imports).
function hasSyntheticPrice(answer,citations){
  // Native CitationMatch offsets count UTF16 code units, like JS String.slice.
  // Remove only the actual parsed spans; never repair or rewrite the evidence.
  let offset=0,visible=''
  for(const citation of [...citations].sort((a,b)=>a.start-b.start)){
    if(!Number.isSafeInteger(citation.start)||!Number.isSafeInteger(citation.end)
      ||citation.start<offset||citation.end<=citation.start||citation.end>answer.length)return false
    visible+=answer.slice(offset,citation.start)+' '
    offset=citation.end
  }
  visible+=answer.slice(offset)
  // Markdown emphasis is ignored only for this narrow synthetic assertion.
  const plain=visible.replace(/[*_~`]/g,'')
  const amount=expectedPrice===7?'(?:seven|sieben|7(?:[.,]00)?)':'(?:eleven|elf|11(?:[.,]00)?)'
  const currency='(?:EUR|Euros?|€)'
  return new RegExp(`(?<![\\p{L}\\p{N}.,+\\-−])(?:${amount}\\s*${currency}|€\\s*${amount})(?![\\p{L}\\p{N}]|[.,]\\d)`,'iu').test(plain)
}
// END PURE PRICE ASSERTION

assert.equal(process.env.LOKLM_GPU_UI_SUPERVISED,'1','Require the external bounded Windows Job supervisor')
assert.equal(process.env.LOKLM_TEST_GENERATION,'1','Require an exclusive real GPU/native window')
assert.ok(process.env.LOKLM_NATIVE_BUILD_MANIFEST,'Require a new CUDA ui-test manifest')
assert.ok(process.env.LOKLM_TEST_MODELS_DIR,'Require explicit existing model directory')
assert.ok(isAbsolute(process.env.LOKLM_TEST_MODELS_DIR),'Model directory must be absolute')
const requestedIndex=Number(process.env.LOKLM_GPU_REGISTRY_INDEX)
assert.ok(/^\d+$/.test(process.env.LOKLM_GPU_REGISTRY_INDEX??'')&&Number.isSafeInteger(requestedIndex),'Explicit reviewed registry index required; no default device')
const seconds=Number(process.env.LOKLM_GPU_UI_SECONDS??1800)
assert.ok(Number.isInteger(seconds)&&seconds>=120&&seconds<=3600,'Runtime bound must be 120..3600 seconds')
const deadline=Date.now()+seconds*1000
const hash=bytes=>createHash('sha256').update(bytes).digest('hex')
const fileHash=async path=>{const h=createHash('sha256');for await(const part of createReadStream(path)){assert.ok(Date.now()<deadline,'Deadline during hashing');h.update(part)}return h.digest('hex')}
const build=JSON.parse(await readFile(process.env.LOKLM_NATIVE_BUILD_MANIFEST,'utf8'))
assert.equal(build.compiledGpuBackend,'cuda')
assert.ok(build.features?.includes('gpu-cuda')&&build.features?.includes('ui-test'))
assert.equal(build.normalExecutable,false,'Do not substitute the normal OS-picker build')
let exe=resolve(build.executable)
assert.equal(await fileHash(exe),build.sha256)
assert.equal((await stat(exe)).size,build.bytes)
assert.equal(await fileHash(build.normalArtifact.path),build.normalArtifact.sha256)
const profiles={
  generator:{file:'Qwen3.5-4B-Q4_K_M.gguf',layers:33,slot:'generator',sha:'00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4'},
  bge:{file:'bge-m3-Q4_K_M.gguf',layers:25,slot:'embedding',sha:'e251234fcb7d050991a6be491952f485bf5c641dd10c3272dc1301fd281ad50f'},
  reranker:{file:'bge-reranker-v2-m3-Q4_K_M.gguf',layers:25,slot:'reranker',sha:'e186a244ed455b4ab66ec64339ce7427a6ae13f5c0b5e544de96e50f0f8b3673'},
}
for(const p of Object.values(profiles))assert.equal(await fileHash(join(process.env.LOKLM_TEST_MODELS_DIR,p.file)),p.sha,`Model pin: ${p.file}`)
const out=resolve('native/artifacts');await mkdir(out,{recursive:true})
// The existing ui-test import guard requires a native-ui- owned profile.
const profile=await mkdtemp(join(out,'native-ui-gpu-runtime-'))
const source=join(profile,'Synthetic-library.md')
// German-only source and English-only semantic query deliberately share no FTS
// tokens. The actual public Search result below must prove that, not an assumption.
let expectedPrice=7
let sourceText='# Ausleihe\n\nDer Bibliotheksausweis kostet sieben Euro. Die Bücherei öffnet morgens um neun Uhr.\n'
const originalSourceSha256=hash(Buffer.from(sourceText))
await writeFile(source,sourceText,'utf8')
const semanticQuery='How much does a library membership card cost?'
const password='Synthetic-GPU-acceptance-47!'
let child,browser,page,workspace,documentId,failure,forcedClosure=false
const phases=[],errors=[],external=[],loads=[],answers=[],operations=[]
const sleep=ms=>new Promise(r=>setTimeout(r,ms))
async function bounded(promise,label,ms=300000){
  const remaining=Math.min(ms,deadline-Date.now());assert.ok(remaining>0,`Deadline before ${label}`)
  let timer
  try{return await Promise.race([promise,new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error(`Deadline: ${label}`)),remaining)})])}finally{clearTimeout(timer)}
}
const ipc=input=>bounded(page.evaluate(input=>window.__TAURI__.core.invoke('dispatch',{input}),input),input.action)
function ownedView(value){
  assert.equal(value.status.workspace,workspace)
  assert.equal(value.status.unlocked,true)
  assert.equal(value.epoch,value.status.epoch)
  return value
}
const snapshot=async()=>ownedView(await ipc({action:'refresh_workspace',workspace}))
async function denied(input,pattern){let error;try{await ipc(input)}catch(e){error=String(e)}assert.ok(error,`Unexpected success: ${input.action}`);assert.match(error,pattern)}
async function launch(){
  await rm(join(profile,'webview','EBWebView','DevToolsActivePort'),{force:true})
  child=spawn(exe,[],{windowsHide:true,stdio:'ignore',env:{...process.env,
    LOKLM_NATIVE_DATA_DIR:join(profile,'vault'),LOKLM_NATIVE_TEST_PICK_FILE:source,
    LOKLM_NATIVE_TEST_MODELS_DIR:process.env.LOKLM_TEST_MODELS_DIR,
    WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'}})
  let spawnError;child.once('error',e=>{spawnError=e})
  let port;const until=Math.min(deadline,Date.now()+45000)
  while(Date.now()<until){
    if(spawnError)throw spawnError
    assert.equal(child.exitCode,null,'Native app exited before CDP')
    try{port=Number((await readFile(join(profile,'webview','EBWebView','DevToolsActivePort'),'utf8')).split('\n')[0]);if(port)break}catch{}
    await sleep(100)
  }
  assert.ok(port,'No native WebView endpoint within bound')
  browser=await bounded(chromium.connectOverCDP(`http://127.0.0.1:${port}`),'CDP',15000)
  page=browser.contexts()[0].pages()[0];assert.ok(page)
  page.on('pageerror',e=>errors.push(e.message))
  page.on('request',r=>{if(/^https?:/.test(r.url())&&!['tauri.localhost','ipc.localhost'].includes(new URL(r.url()).hostname))external.push(new URL(r.url()).origin)})
  await bounded(page.waitForFunction(()=>!!window.__TAURI__?.core?.invoke),'IPC ready',30000)
}
async function close(){
  // Cleanup receives its own short allowance after the operation deadline.
  if(page&&!page.isClosed())await Promise.race([page.evaluate(()=>window.__TAURI__.core.invoke('dispatch',{input:{action:'close'}})).catch(()=>{}),sleep(5000)])
  if(child&&child.exitCode===null)await Promise.race([new Promise(r=>child.once('exit',r)),sleep(10000)])
  await Promise.race([browser?.close().catch(()=>{}),sleep(5000)]);browser=null;page=null
  if(child&&child.exitCode===null){
    forcedClosure=true
    // The supervisor's Job is authoritative for all descendants, including any
    // WebView process surviving the application. Never scan/kill by image name.
    child.kill()
    await Promise.race([new Promise(r=>child.once('exit',r)),sleep(5000)])
    throw new Error('Native app did not close gracefully; supervisor must close its Job')
  }
}
async function selectDevice(){
  const before=await ipc({action:'status'})
  assert.equal(before.gpu.build.compiled_gpu_backend,'cuda');assert.equal(before.gpu.build.cpu_fallback,false)
  const found=(await ipc({action:'discover_gpu',workspace})).status
  assert.ok(found.gpu.revision>before.gpu.revision)
  const matches=found.gpu.devices.filter(d=>d.device.backend==='cuda'&&d.device.registry_index===requestedIndex)
  assert.equal(matches.length,1,'Explicit reviewed device must occur in actual inventory')
  assert.equal(matches[0].memory_is_reserved,false)
  await denied({action:'select_gpu',workspace,revision:before.gpu.revision,backend:'cuda',registry_index:requestedIndex},/GPU list changed/i)
  const selected=(await ipc({action:'select_gpu',workspace,revision:found.gpu.revision,backend:'cuda',registry_index:requestedIndex})).status
  assert.deepEqual(selected.gpu.selected,matches[0].device)
  operations.push({operation:'select',inventory:matches[0],revision:selected.gpu.revision})
  return selected
}
async function load(kind){
  const status=await ipc({action:'status'}),p=profiles[kind]
  const result=await ipc({action:'load_model',kind,workspace,gpu_revision:status.gpu.revision})
  assert.equal(result.message,'Model loaded')
  const report=result.status.gpu.loaded[p.slot]
  assert.deepEqual(report.device,{backend:'cuda',registry_index:requestedIndex})
  assert.equal(report.requested_layers,p.layers)
  assert.ok(report.allocated_weight_bytes>0&&report.weight_regions>0)
  assert.equal(report.observation,'load_placement');assert.equal(report.execution_proof,'not_reported_by_status')
  assert.equal(report.full_offload_proven,false)
  loads.push({kind,sha256:p.sha,report})
}
async function fresh(name){
  const value=ownedView(await ipc({action:'create_conversation',workspace,name}))
  assert.deepEqual(value.conversation_page.messages,[])
  const id=value.conversation_page.conversation.id
  assert.ok(Number.isSafeInteger(id)&&id>0)
  return id
}
async function ask(conversation,query,language='en'){
  const record=await bounded(page.evaluate(async input=>{
    const stream=new window.__TAURI__.core.Channel(),parts=[];stream.onmessage=p=>parts.push(p)
    try{
      const value=await window.__TAURI__.core.invoke('dispatch',{input:{...input,stream}})
      return {ok:true,value,parts}
    }catch(error){return {ok:false,error:String(error),parts}}
  },{action:'ask',workspace,conversation,query,language}),'actual Ask')
  if(!record.ok)throw Object.assign(new Error(record.error),{parts:record.parts})
  return {...record,conversation,query}
}
async function checkAnswer(result,route){
  const {value,parts}=result
  ownedView(value)
  assert.equal(value.conversation_page.conversation.id,result.conversation)
  assert.equal(value.conversation_page.messages.at(-2)?.role,'user')
  assert.equal(value.conversation_page.messages.at(-2)?.content,result.query)
  assert.equal(value.mode,'reranked-preview');assert.equal(value.answer_route,route)
  assert.ok(hasSyntheticPrice(value.answer,value.citations),'Answer outside citation markers must explicitly state seven/sieben/7 Euro(s), EUR or €')
  assert.ok(value.citations.length>0);assert.ok(value.hits.length>0)
  assert.ok(value.hits.every(h=>h.document_id===documentId))
  // CitationMatch flattens CitationMarker's camelCase fields; SourceHit uses
  // snake_case. Never invent a fallback chunk ID when checking the bridge.
  for(const citation of value.citations){
    assert.equal(citation.documentId,documentId)
    assert.ok(Number.isSafeInteger(citation.chunkId))
    assert.ok(value.hits.some(h=>h.document_id===citation.documentId&&h.chunk_id===citation.chunkId))
  }
  assert.ok(!value.answer.includes('<think>'))
  if(route==='checked-native-bounded128')assert.deepEqual(parts,[value.answer])
  else assert.equal(parts.join(''),value.answer)
  const saved=value.conversation_page.messages.at(-1)
  assert.equal(saved.role,'assistant');assert.equal(saved.content,value.answer);assert.deepEqual(saved.citations,value.citations)
  for(const hit of value.hits){
    const sourceResult=await ipc({action:'source',workspace,chunk_id:hit.chunk_id})
    assert.equal(sourceResult.source.document_id,documentId)
    assert.ok(sourceText.includes(sourceResult.source.text))
  }
  answers.push({answer:value.answer,citations:value.citations,mode:value.mode,route,parts:parts.length})
}
async function index(expected){
  const result=await ipc({action:'index'}),match=/^Indexed (\d+) passages\./.exec(result.message)
  assert.ok(match,'Expected real index result');const n=Number(match[1])
  if(expected==='positive')assert.ok(n>0);else assert.equal(n,expected)
  operations.push({operation:'index',count:n});return n
}

try{
  await launch()
  await ipc({action:'register',name:'Synthetic GPU revision acceptance',password})
  workspace=(await ipc({action:'create_workspace',name:'Synthetic GPU revised sources'})).status.workspace
  assert.ok(Number.isInteger(workspace))
  const imported=await ipc({action:'import'});assert.equal(imported.documents.length,1)
  documentId=imported.documents[0].id
  assert.equal(imported.documents[0].content_hash,originalSourceSha256)
  assert.deepEqual((await ipc({action:'search',query:semanticQuery})).hits,[])
  await selectDevice();await load('bge');await index('positive');await index(0)
  await load('reranker');await load('generator')
  const originalConversation=await fresh('Before document revision')
  const originalAnswer=await ask(originalConversation,semanticQuery)
  await checkAnswer(originalAnswer,'checked-native-bounded128')
  const oldIds=originalAnswer.value.hits.map(hit=>hit.chunk_id)
  const oldHistory=(await snapshot()).conversation_page.messages
  const before=await ipc({action:'document',workspace,document_id:documentId,offset:0})
  const staleDigest=(await ipc({action:'document_revision',workspace,document_id:documentId})).document_revision.digest
  const unchanged=await ipc({action:'refresh_document',workspace,document_id:documentId,revision:staleDigest})
  assert.equal(unchanged.revision_outcome,'unchanged')
  assert.deepEqual(unchanged.document_page.chunks,before.document_page.chunks)
  operations.push({operation:'unchanged-refresh',receipt:unchanged.revision_receipt,chunkIds:oldIds})
  await index(0)
  phases.push('actual-GPU-index-and-cited-answer-unchanged-refresh-keeps-index')

  sourceText='# Ausleihe\n\nDer Bibliotheksausweis kostet elf Euro. Die B�cherei �ffnet morgens um neun Uhr.\n'
  expectedPrice=11
  await writeFile(source,sourceText,'utf8')
  const revision=(await ipc({action:'document_revision',workspace,document_id:documentId})).document_revision.digest
  const changed=await ipc({action:'refresh_document',workspace,document_id:documentId,revision})
  assert.equal(changed.revision_outcome,'reindexed')
  assert.equal(changed.document_page.document.id,documentId)
  assert.equal(changed.document_page.document.content_hash,hash(Buffer.from(sourceText)))
  assert.match(changed.message,/Index this workspace/)
  assert.ok(changed.document_page.chunks.length>0)
  assert.ok(changed.document_page.chunks.every(chunk=>!oldIds.includes(chunk.chunk_id)))
  for(const chunk_id of oldIds)await denied({action:'source',workspace,chunk_id},/Database operation failed/)
  const retired=(await ipc({action:'select_conversation',workspace,id:originalConversation})).conversation_page.messages
  assert.deepEqual(retired.map(m=>[m.role,m.content]),oldHistory.map(m=>[m.role,m.content]))
  assert.deepEqual(retired.at(-1).citations,[])
  operations.push({operation:'changed-refresh',receipt:changed.revision_receipt,oldChunkIds:oldIds,newChunkIds:changed.document_page.chunks.map(c=>c.chunk_id),sourceSha256:hash(Buffer.from(sourceText)),historyTextPreserved:true,oldCitationsRetired:true})
  await denied({action:'refresh_document',workspace,document_id:documentId,revision:staleDigest},/changed/i)
  const notIndexed=await fresh('Revised source requires fresh vectors')
  let missing;try{await ask(notIndexed,semanticQuery)}catch(error){missing=error}
  assert.match(missing?.message??'',/^Invalid input: Index this workspace with the selected embedder first$/)
  assert.deepEqual(missing.parts,[])
  phases.push('changed-source-retires-old-chunks-citations-and-refuses-stale-vectors')

  await index('positive');await index(0)
  assert.deepEqual((await ipc({action:'search',query:semanticQuery})).hits,[])
  await checkAnswer(await ask(await fresh('Revised GPU answer'),semanticQuery),'checked-native-bounded128')
  assert.ok(answers.at(-1).citations.every(c=>!oldIds.includes(c.chunkId)))
  phases.push('GPU-reindex-new-price-and-only-current-source-citations')
  await close();await launch();await ipc({action:'unlock',password});await ipc({action:'select_workspace',id:workspace})
  const reopened=await snapshot()
  assert.equal(reopened.documents.length,1);assert.equal(reopened.documents[0].id,documentId)
  assert.equal(reopened.documents[0].content_hash,hash(Buffer.from(sourceText)))
  assert.deepEqual(reopened.status.models,{generator:false,embedding:false,reranker:false})
  assert.equal(reopened.status.gpu.selected,null)
  await selectDevice();await load('bge');await index(0);await load('reranker');await load('generator')
  await checkAnswer(await ask(await fresh('Restart revised GPU index'),semanticQuery),'checked-native-bounded128')
  assert.ok(answers.at(-1).citations.every(c=>!oldIds.includes(c.chunkId)))
  phases.push('encrypted-restart-preserves-new-revision-and-GPU-vector-binding')
  await close();exe=resolve(build.normalArtifact.path);await launch()
  await ipc({action:'unlock',password});await ipc({action:'select_workspace',id:workspace})
  const normalReopen=await snapshot()
  assert.deepEqual(normalReopen.status.models,{generator:false,embedding:false,reranker:false})
  assert.equal(normalReopen.status.gpu.build.compiled_gpu_backend,'cuda')
  assert.equal(normalReopen.documents[0].content_hash,hash(Buffer.from(sourceText)))
  const normalDocument=await ipc({action:'document',workspace,document_id:documentId,offset:0})
  assert.ok(normalDocument.document_page.chunks.length>0)
  assert.ok(normalDocument.document_page.chunks.every(c=>sourceText.includes(c.text)&&!oldIds.includes(c.chunk_id)))
  phases.push('normal-CUDA-executable-reopens-current-source-without-model-or-picker-adapters')
  assert.equal(await readFile(source,'utf8'),sourceText)
  assert.equal(errors.length,0);assert.equal(external.length,0)

}catch(error){failure=error}
finally{
  try{await close()}catch(error){failure??=error}
  await writeFile(join(profile,'result.json'),JSON.stringify({passed:!failure,sourceCommit:build.sourceCommit,
    executableSha256:build.sha256,normalExecutableSha256:build.normalArtifact.sha256,harnessSha256:hash(await readFile(new URL(import.meta.url))),
    originalSourceSha256,sourceSha256:hash(Buffer.from(sourceText)),modelPins:profiles,phases,loads,answers,operations,errors,external,
    failure:failure?.message,forcedClosure,nativeExited:!child||child.exitCode!==null,fullOriginalParity:false,
    unimplementedOriginalParityGates:['Normal OS picker, complete original routing and whole-application parity remain separate gates'],
    supervisorDescendantClosure:'Must be independently recorded by the owning Windows Job supervisor',
    limits:['Production IPC via real WebView; UI-test picker adapters only, not normal OS-picker or visual acceptance',
      'Successful operation follows native per-decode guard; status itself exposes placement only',
      'Vector persistence/binding tested behaviorally, no encrypted row/digest inspection',
      'This focused integration does not repeat prior cancel/lock or replacement-picker acceptance',
      'Qwen codebase embedding path belongs to separate inference example; desktop index uses document profile']},null,2))
  console.log(JSON.stringify({report:join(profile,'result.json'),passed:!failure,nativeExited:!child||child.exitCode!==null}))
}
if(failure)throw failure
