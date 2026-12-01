// Actual original deterministic Quiz code; synthetic provider/store only.
// Invoke with existing tsx loader under an external <=60 second timeout.
import assert from 'node:assert/strict'
import {readFile,writeFile,mkdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join,dirname} from 'node:path'
import {fileURLToPath,pathToFileURL} from 'node:url'

const [originalArg,outputArg]=process.argv.slice(2)
assert.ok(originalArg&&outputArg,'Expected original checkout and fresh output directory')
const original=resolve(originalArg),output=resolve(outputArg)
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../..')
const sha=b=>createHash('sha256').update(b).digest('hex')
const audit=await readFile(join(root,'docs/migration/QUIZ_REFERENCE_AUDIT.md'),'utf8')
const pinned=Object.fromEntries([...audit.matchAll(/\| `([^`]+)` \| `([a-f0-9]{64})` \|/g)].map(m=>[m[1],m[2]]))
const sources=['src/main/services/quiz/QuizService.ts','src/main/services/quiz/units.ts',
  'src/main/services/quiz/generation.ts','src/main/services/quiz/prompts.ts',
  'src/main/services/quiz/jsonSalvage.ts','src/main/services/quiz/scoring.ts',
  'src/main/services/quiz/types.ts','src/main/services/llm/prompt.ts','src/shared/quiz.ts']
const sourceHashes={}
for(const name of sources){
  assert.ok(pinned[name],`Missing audited source hash: ${name}`)
  const hash=sha(await readFile(join(original,name)))
  assert.equal(hash,pinned[name],`Original source changed: ${name}`)
  sourceHashes[name]=hash
}
// These modules have only the listed runtime imports; provider/storage imports
// are type-only. No AuthService, database or production provider is constructed.
const load=relative=>import(pathToFileURL(join(original,relative)).href)
const {QuizService,validateCreateInput}=await load(sources[0])
const {planQuiz}=await load(sources[1])
const {parseAndValidateArray,normalizeForCompare,generateQuestionsForUnit}=await load(sources[2])
const {buildUnitQuestionPrompt,QUESTION_LIST_SCHEMA,PER_QUESTION_TOKEN_BUDGET,PER_UNIT_MAX_QUESTIONS}=await load(sources[3])
const {extractJsonObjects}=await load(sources[4])
const {scoreAnswers}=await load(sources[5])
const clone=x=>JSON.parse(JSON.stringify(x))
const outcome=fn=>{try{return {result:fn()}}catch(e){return {error:String(e.message??e)}}}
const chunk=(id,text='Synthetic ALPHA-47 starts Monday at 10:30.',tokens=300,heading=['Section'],ordinal=id)=>
  ({id,document_id:1,ordinal,text,token_count:tokens,page_from:null,page_to:null,heading_path:heading,language:null})
const doc=(chunks,id=1,title='Synthetic lecture')=>({docId:id,docTitle:title,chunks})
const question=(stem='When does ALPHA-47 start?',ids=[1])=>({stem,options:['Monday','Tuesday','Wednesday','Friday'],correct_index:0,explanation:'The synthetic source states Monday.',source_chunk_ids:ids})
const prompts=[]
for(const language of ['en','de'])for(const unicode of [false,true]){
  const input={language,docTitle:unicode?'Überblick 😀 <literal>':'Synthetic lecture',unitTitle:unicode?'Zeit & Ort':'Section',groundingBlock:unicode?'[chunk:7] ALPHA-47 beginnt Montag um 10:30.\n[chunk:9] „Änderung“ 😀':'[chunk:1] ALPHA-47 starts Monday at 10:30.'}
  prompts.push({input,prompt:buildUnitQuestionPrompt(input)})
}
const planInputs=[
  ['empty',[]],['single',[doc([chunk(1)])]],
  ['sorted',[doc([chunk(3,'third',300,null,3),chunk(1,'first',300,null,1),chunk(2,'second',300,null,2)])]],
  ['section-change',[doc([chunk(1,'A',300,['A']),chunk(2,'B',300,['B'])])]],
  ['null-heading',[doc([chunk(1,'A',300,['A']),chunk(2,'null',300,null),chunk(3,'B',300,['B'])])]],
  ['exact-budget',[doc([chunk(1,'A',900),chunk(2,'B',900)])]],
  ['overflow-budget',[doc([chunk(1,'A',1000),chunk(2,'B',1000)])]],
  ['oversized-single-original-limit-gap',[doc([chunk(1,'oversized',4000)])]],
  ['small-leading-cross-section',[doc([chunk(1,'tiny',100,['A']),chunk(2,'large',1800,['B'])])]],
  ['small-trailing-cross-section',[doc([chunk(1,'large',1800,['A']),chunk(2,'tiny',100,['B'])])]],
  ['all-small',[doc([chunk(1,'one',100,['A']),chunk(2,'two',100,['B']),chunk(3,'three',100,['C'])])]],
  ['separate-docs',[doc([chunk(1,'A',100)]),doc([chunk(2,'B',100)],2)]],
  ['whitespace',[doc([chunk(1,'\uFEFF \t',10),chunk(2,'\u0085',10)])]],
  ['utf16-fallback',[doc([chunk(1,'😀abc',null,null)])]],
  ['largest-heading',[doc([chunk(1,'tiny',100,['A','small']),chunk(2,'large',300,['B','largest'])])]],
]
const plans=planInputs.map(([id,input])=>({id,input,result:planQuiz(input)}))
const parseCases=[]
const diagnosticWarnings=[]
const originalWarn=console.warn
console.warn=(...args)=>diagnosticWarnings.push(args.map(String).join(' '))
const addParse=(id,raw,allowed=[1,2],referenceDefect=false)=>parseCases.push({id,raw,allowed,referenceDefect,result:parseAndValidateArray(raw,new Set(allowed)),objects:extractJsonObjects(raw)})
addParse('valid',JSON.stringify([question()]))
addParse('fenced','```json\n'+JSON.stringify([question()])+'\n```')
addParse('prose-without-array','prefix '+JSON.stringify(question())+' suffix')
addParse('truncated-tail','['+JSON.stringify(question())+',{"stem":"cut')
addParse('malformed-balanced-stops',JSON.stringify(question())+'{bad}'+JSON.stringify(question('second')))
addParse('braces-in-string',JSON.stringify([question('Literal { brace } and "quote" \\ slash')]))
for(const [id,changes] of [
  ['empty-stem',{stem:' \uFEFF'}],['empty-explanation',{explanation:''}],
  ['wrong-options-count',{options:['A','B','C']}],['nonstring-option',{options:['A','B',7,'D']}],
  ['normalized-duplicate-option',{options:['Ａ!','a','B','C']}],
  ['index-string',{correct_index:'0'}],['index-fraction',{correct_index:0.5}],['index-range',{correct_index:4}],
  ['lazy-en',{options:['All of the above are correct','B','C','D']}],
  ['lazy-de',{options:['Keine der genannten Antworten','B','C','D']}],
  ['lazy-distractor',{options:['Monday','All of the above','B','C']}],
  ['filtered-citations',{source_chunk_ids:[1,99,1,'2',2,1.5]}],
])addParse(id,JSON.stringify([{...question(),...changes}]))
addParse('missing-ids-fallback',JSON.stringify([{...question(),source_chunk_ids:undefined}]),[2,1],true)
addParse('wrong-ids-fallback',JSON.stringify([question('Valid-looking stem',[999])]),[2,1],true)
addParse('fallback-no-allowed',JSON.stringify([question()]),[])
addParse('schema-minimum-not-rechecked',JSON.stringify([{...question(),stem:'x',explanation:'y'}]),[1],true)
addParse('schema-maximum-not-rechecked',JSON.stringify([{...question(),stem:'x'.repeat(221),explanation:'y'.repeat(281),options:['a'.repeat(141),'b','c','d'],extra:'retained input ignored'}]),[1],true)
addParse('invalid-then-valid',JSON.stringify([{...question(),options:[]},question()]))
addParse('not-object','[null,1,"text"]')
const normalization=['ＡLPHA！','alpha','Straße','STRASSE','café','cafe\u0301','Ä Ö Ü','１２３','😀!','\uFEFF A \u0085 B ','a_b-c','İ'].map(input=>({input,result:normalizeForCompare(input)}))
const scoring=[]
const qs=[{id:11,correctIndex:0},{id:12,correctIndex:2}]
for(const [id,answers,referenceDefect] of [
  ['complete',[{questionId:11,selectedIndex:0},{questionId:12,selectedIndex:2}],false],
  ['wrong',[{questionId:11,selectedIndex:1},{questionId:12,selectedIndex:0}],false],
  ['partial',[{questionId:11,selectedIndex:0}],true],['empty',[],true],
  ['duplicate-inflates',[{questionId:11,selectedIndex:0},{questionId:11,selectedIndex:0},{questionId:11,selectedIndex:0}],true],
  ['foreign-question',[{questionId:999,selectedIndex:0}],false],
  ['index-range',[{questionId:11,selectedIndex:4}],false],['index-fraction',[{questionId:11,selectedIndex:0.5}],false],
])scoring.push({id,questions:qs,answers,referenceDefect,...outcome(()=>scoreAnswers(qs,answers))})
const validation=[]
for(const [id,changes,referenceDefect=false] of [
  ['valid',{}],['empty-name',{name:'\uFEFF '}],['name-128',{name:'x'.repeat(128)}],['name-129',{name:'x'.repeat(129)}],
  ['astral-64',{name:'😀'.repeat(64)}],['astral-65',{name:'😀'.repeat(65)}],
  ['no-docs',{documentIds:[]}],['fraction-workspace',{workspaceId:1.5}],
  ['unchecked-doc-ids',{documentIds:['bad',-1,1,1]},true],['negative-workspace',{workspaceId:-1},true],
  ['unsupported-language',{language:'zz'},true],
]){const input={workspaceId:1,name:' Synthetic ',documentIds:[1],language:'auto',...changes};validation.push({id,input,referenceDefect,...outcome(()=>{validateCreateInput(input);return 'accepted'})})}
const unit=planQuiz([doc([chunk(1)])]).units[0]
const unitCases=[]
async function unitCase(id,raw,acceptedStems=[],empty=false){
  const calls=[]
  const provider={generateRaw:async(prompt,options)=>{calls.push({prompt,options:{maxTokens:options.maxTokens,noThink:options.noThink,jsonSchema:options.jsonSchema}});return raw}}
  const input={language:'en',unit:empty?{...unit,chunks:[]}:unit,acceptedStems}
  const result=await generateQuestionsForUnit(provider,input)
  unitCases.push({id,input,raw,calls,result})
}
await unitCase('valid',JSON.stringify([question()]))
await unitCase('deck-dedup',JSON.stringify([question()]),['WHEN DOES ALPHA 47 START'])
await unitCase('batch-dedup',JSON.stringify([question(),question('WHEN DOES ALPHA 47 START!')]))
await unitCase('cap-eight',JSON.stringify(Array.from({length:10},(_,i)=>question('Question '+i))))
await unitCase('invalid-no-retry','not JSON')
await unitCase('truncated-prefix','['+JSON.stringify(question())+',{"stem":')
await unitCase('empty-no-call','unused',[],true)

const serviceCases=[]
async function serviceCase(id,config={}){
  const documents=config.documents??[{id:1,title:'The synthetic lecture',chunks:[chunk(1)]}]
  const operations=[],calls=[],events=[]
  const state={deck:null,questions:[]}
  const documentsApi={getDocument:async id=>documents.find(d=>d.id===id)??null,listChunksForDocument:async id=>documents.find(d=>d.id===id)?.chunks??[]}
  const quizzes={
    createDeck:async input=>{operations.push({method:'createDeck',input:clone(input)});state.deck={id:1,...input,status:'generating',error:null,createdAt:0};return clone(state.deck)},
    getDeck:async()=>clone(state.deck),
    setDeckStatus:async(_id,status,error)=>{operations.push({method:'setDeckStatus',status,error});state.deck.status=status;state.deck.error=error},
    insertQuestions:async(_id,items)=>{operations.push({method:'insertQuestions',items:clone(items)});state.questions=clone(items)},
    updateDeckQuestionCount:async(_id,count)=>{operations.push({method:'updateDeckQuestionCount',count});state.deck.questionCount=count},
  }
  const ctrl=new AbortController()
  const llm={generateRaw:async(prompt,options)=>{
    calls.push({prompt,maxTokens:options.maxTokens,noThink:options.noThink,jsonSchema:options.jsonSchema,signalPresent:!!options.abortSignal})
    if(config.abortDuringProvider)ctrl.abort()
    if(config.providerError)throw new Error('Synthetic provider failure')
    return config.raw??JSON.stringify([question()])
  }}
  const service=new QuizService({documents:()=>documentsApi,quizzes:()=>quizzes},{llm:()=>llm})
  const input={workspaceId:1,name:' Synthetic deck ',documentIds:config.ids??[1],language:config.language??'auto'}
  const estimate=await service.estimate(input.documentIds)
  const created=await service.createDeckRow(input)
  if(config.preAborted)ctrl.abort()
  for await(const ev of service.generate(created.id,ctrl.signal)){
    events.push(clone(ev))
    if(config.closeAtUnit&&ev.type==='unit'){ctrl.abort();break}
  }
  serviceCases.push({id,config,input,estimate,created,events,calls,operations,finalState:clone(state),referenceDefect:!!(config.abortDuringProvider||config.closeAtUnit)})
}
await serviceCase('success')
await serviceCase('missing-and-empty',{ids:[99,2,1],documents:[{id:2,title:'Empty',chunks:[]},{id:1,title:'The lecture',chunks:[chunk(1)]}]})
await serviceCase('empty-plan',{documents:[]})
await serviceCase('invalid-no-retry',{raw:'not JSON'})
await serviceCase('provider-error',{providerError:true})
await serviceCase('pre-aborted',{preAborted:true})
await serviceCase('abort-returning-last-provider-original-gap',{abortDuringProvider:true})
await serviceCase('iterator-closed-at-unit-original-gap',{closeAtUnit:true})
await serviceCase('auto-german',{documents:[{id:1,title:'Übersicht',chunks:[chunk(1)]}]})
await serviceCase('explicit-english-over-german',{language:'en',documents:[{id:1,title:'Übersicht',chunks:[chunk(1)]}]})
await serviceCase('auto-unknown-default',{documents:[{id:1,title:'XYZ',chunks:[chunk(1,'XYZ')]}]})
await serviceCase('multiple-units-dedup',{documents:[{id:1,title:'The lecture',chunks:[chunk(1,'first',300,['A']),chunk(2,'second',300,['B'])]}]})
console.warn=originalWarn
// Assertions identify observed behavior; defect assertions are explicitly not
// desired native acceptance. They make source drift or broken capture visible.
assert.equal(unitCases.find(x=>x.id==='invalid-no-retry').calls.length,1)
assert.equal(unitCases.find(x=>x.id==='empty-no-call').calls.length,0)
assert.equal(unitCases.find(x=>x.id==='cap-eight').result.length,8)
assert.deepEqual(parseCases.find(x=>x.id==='wrong-ids-fallback').result[0].sourceChunkIds,[2])
assert.equal(scoring.find(x=>x.id==='duplicate-inflates').result.score,3)
assert.equal(serviceCases.find(x=>x.id==='abort-returning-last-provider-original-gap').finalState.deck.status,'ready')
assert.equal(serviceCases.find(x=>x.id==='iterator-closed-at-unit-original-gap').finalState.deck.status,'generating')
for(const name of sources)assert.equal(sha(await readFile(join(original,name))),sourceHashes[name],`Source changed during capture: ${name}`)
const counts={prompts:prompts.length,plans:plans.length,parsing:parseCases.length,normalization:normalization.length,scoring:scoring.length,inputValidation:validation.length,unitGeneration:unitCases.length,service:serviceCases.length}
const fixture={schema:1,modelExecution:false,networkExecution:false,databaseExecution:false,
  scope:'Actual original deterministic helpers/service with explicitly synthetic in-memory provider/store. Defect observations are not desired native behavior. No Auth, native GUI, GPU, quality or persistence acceptance.',
  sourceHashes,node:process.version,unicode:process.versions.unicode,counts,
  questionSchema:QUESTION_LIST_SCHEMA,budgets:{perQuestion:PER_QUESTION_TOKEN_BUDGET,maxQuestions:PER_UNIT_MAX_QUESTIONS,maxTokens:2624},
  prompts,plans,parsing:parseCases,normalization,scoring,inputValidation:validation,unitGeneration:unitCases,service:serviceCases,diagnosticWarnings}
const bytes=Buffer.from(JSON.stringify(fixture,null,2)+'\n')
// Exclusive directory creation prevents replacement of a prior capture.
await mkdir(output,{recursive:false})
await writeFile(join(output,'fixture.json'),bytes,{flag:'wx'})
const manifest={schema:1,scope:fixture.scope,modelExecution:false,networkExecution:false,databaseExecution:false,
  sourceHashes,counts,fixture:{file:'fixture.json',bytes:bytes.length,sha256:sha(bytes)},
  script:{file:'native/scripts/capture-quiz-reference.mjs',sha256:sha(await readFile(fileURLToPath(import.meta.url)))},
  validation:'Source hashes matched audited originals before and after execution; explicit capture assertions passed. Run under a 60-second external timeout; no production implementation.'}
await writeFile(join(output,'manifest.json'),JSON.stringify(manifest,null,2)+'\n',{flag:'wx'})
console.log(JSON.stringify({counts,fixture:manifest.fixture,modelExecution:false,networkExecution:false,databaseExecution:false}))
