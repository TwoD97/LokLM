// Actual original service/segmenter, synthetic provider only. No model or network.
import assert from 'node:assert/strict'
import {readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
import {pathToFileURL} from 'node:url'

const [originalArg,outputArg]=process.argv.slice(2)
assert.ok(originalArg&&outputArg,'Expected original worktree and fresh output JSON')
const original=resolve(originalArg),output=resolve(outputArg)
const hash=b=>createHash('sha256').update(b).digest('hex')
const files=['src/main/services/translation/TranslationService.ts',
  'src/main/services/translation/segment.ts','src/shared/translation.ts',
  'src/main/services/documents/languageDetector.ts']
const before={}
for(const name of files){
  const source=await readFile(join(original,name))
  assert.equal(hash(source),hash(await readFile(resolve(name))),`Reference source differs: ${name}`)
  before[name]=hash(source)
}
const {TranslationService,TRANSLATION_SYSTEM_PROMPT}=await import(pathToFileURL(join(original,files[0])))
const {chunkForTranslation}=await import(pathToFileURL(join(original,files[1])))
const {TRANSLATION_LANGUAGES}=await import(pathToFileURL(join(original,files[2])))
const units=text=>Array.from({length:text.length},(_,i)=>text.charCodeAt(i))
const bodies=[
  '', ' \t\r\n', '\uFEFF', '\u0085', 'A', 'a b c d e f g h i j k l',
  'First paragraph.\n\nSecond paragraph! Last question?',
  'Hallo Welt! Das ist ein Test.\r\n\tNoch ein Absatz.\r\n\r\nEnde.',
  '你好世界。第二句话！这是第三句话？', '日本語の文章です。次の文章です。',
  'مرحبا بالعالم. هذا اختبار للترجمة.',
  '😀🌍🚀🐈 '.repeat(16), 'x'.repeat(91), 'A\u0308 👩‍👩‍👧‍👦. End.',
  'Dr. Smith visits at 10:30. Price 1.25 EUR. e.g. this sentence.',
  '**Markdown** [URL](https://example.invalid/a). `code` {name} %s {{id}}',
  '\tOne.  Two!\r\nThree?  ', 'a\uFEFFb\u00A0c\u0085d\u2028e',
  'A\ud800B\udc00C', '\ud83d\ude00\ud800',
]
const chunks=[]
for(const text of bodies){
  for(const budget of [4,7,16,31,64,1024]){
    const plan=chunkForTranslation(text,budget)
    const identity=plan.reassemble(plan.chunks)
    assert.equal(identity,text)
    let incompleteRejected=false
    try{plan.reassemble([...plan.chunks,'EXTRA'])}catch{incompleteRejected=true}
    assert.ok(incompleteRejected)
    chunks.push({inputUtf16:units(text),budget,chunksUtf16:plan.chunks.map(units),
      sentences:plan.sentences,translatedUtf16:units(plan.reassemble(plan.chunks.map((_,i)=>`TRANSLATED_${i}`))),
      identityPreserved:true,incompleteRejected})
  }
}
const cases=[]
async function serviceCase(id,text,target,options={}){
  const calls=[],progress=[],controller=new AbortController()
  let ensures=0
  if(options.aborted)controller.abort(new Error('Synthetic abort'))
  const provider={isReady:()=>options.ready!==false,contextWindowTokens:()=>options.context??8192,
    getModelStatus:()=>({state:options.modelState??'ready',modelName:'Synthetic provider',message:options.modelMessage??null}),
    generateRaw:async(prompt,settings)=>{
      calls.push({promptUtf16:units(prompt),settings:{...settings,abortSignal:undefined}})
      if(options.abortDuring)controller.abort(new Error('Synthetic abort during provider'))
      if(options.providerError)throw new Error('Synthetic provider failure')
      return options.output??` \nTRANSLATED_${calls.length-1}\t `
    }}
  const service=new TranslationService({llm:()=>provider,getLlmSource:()=>options.source??'bundled'},
    {ensureReady:async()=>{ensures++;if(options.ensureError)throw new Error('Synthetic load failure')},hasLocalModel:()=>options.local!==false})
  let result,error
  try{
    const value=await service.translate(text,{target},{abortSignal:controller.signal,onProgress:p=>progress.push(p)})
    assert.ok(value.ms>=0)
    result={textUtf16:units(value.text),detected:value.detected,sentences:value.sentences}
  }catch(e){error=String(e)}
  cases.push({id,inputUtf16:units(text),target,options,status:service.status(),ensures,calls,progress,...(result?{result}:{error})})
}
for(const language of TRANSLATION_LANGUAGES)await serviceCase(`target-${language.code}`,'The ALPHA-47 meeting starts at 10:30.',language.code)
await serviceCase('hebrew-alias','Text','iw')
await serviceCase('blank-no-model','\uFEFF\t\r\n','en',{ready:false})
await serviceCase('invalid-language-before-blank','','unsupported')
await serviceCase('limit-rejected','x'.repeat(200001),'en')
await serviceCase('limit-blank-admitted',' '.repeat(200000),'en',{ready:false})
await serviceCase('context-fallback','Text','en',{context:0})
await serviceCase('context-minimum-rejected','Text','en',{context:1535})
await serviceCase('context-minimum-admitted','Word. '.repeat(80),'en',{context:1536})
await serviceCase('multiple-chunks','First paragraph with several sentences.\n\n'.repeat(100),'de')
await serviceCase('empty-output','Text','en',{output:' \t\r\n'})
await serviceCase('literal-output','Text','en',{output:'  <b>HTML</b> **Markdown** "quoted"  '})
await serviceCase('load-failure','Text','en',{ensureError:true})
await serviceCase('not-ready','Text','en',{ready:false})
await serviceCase('provider-failure','Text','en',{providerError:true})
await serviceCase('pre-aborted','Text','en',{aborted:true})
await serviceCase('aborted-blank',' ','en',{aborted:true})
await serviceCase('abort-after-provider','Text','en',{abortDuring:true})
for(const state of ['loading','failed','idle'])await serviceCase(`status-${state}`,'Text','en',{ready:false,modelState:state,modelMessage:'Synthetic detail'})
await serviceCase('status-no-local','Text','en',{ready:false,local:false})
await serviceCase('status-ollama','Text','en',{ready:false,local:false,source:'ollama'})
for(const name of files)assert.equal(hash(await readFile(join(original,name))),before[name])
const payload={schema:1,modelExecution:false,provider:'Synthetic deterministic responses; actual original service and segmenter',
  sourceSha256:before,node:process.version,icu:process.versions.icu,unicode:process.versions.unicode,
  sentenceLocale:new Intl.Segmenter(undefined,{granularity:'sentence'}).resolvedOptions().locale,
  languages:TRANSLATION_LANGUAGES,systemPrompt:TRANSLATION_SYSTEM_PROMPT,chunks,cases}
// UTF16 arrays preserve lone surrogates; compact serialization bounds the two
// 200k-character limit fixtures without discarding any input or result units.
const data=Buffer.from(JSON.stringify(payload)+'\n')
assert.ok(data.length<8*1024*1024,'Reference output bound')
await writeFile(output,data,{flag:'wx'})
console.log(JSON.stringify({output,bytes:data.length,sha256:hash(data),chunkCases:chunks.length,serviceCases:cases.length,modelExecution:false}))
