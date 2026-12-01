// Actual original WritingService with a synthetic provider result; never loads an LLM.
import assert from 'node:assert/strict'
import {readFile,writeFile,mkdir,readdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join,dirname} from 'node:path'
import {pathToFileURL} from 'node:url'

const [referenceRoot,output]=process.argv.slice(2).map(p=>resolve(p))
assert.ok(referenceRoot&&output,'reference root and new output are required')
const sources=['src/main/services/writing/WritingService.ts','src/main/services/writing/prompt.ts',
  'src/main/services/documents/languageDetector.ts','src/main/services/llm/prompt.ts',
  'src/main/services/llm/citationAliases.ts','src/shared/writing.ts']
const sha=b=>createHash('sha256').update(b).digest('hex')
const hashes={}
const eldSources={}
async function hashEld(relative=''){
  for(const entry of await readdir(join(referenceRoot,'node_modules/eld',relative),{withFileTypes:true})){
    const path=relative?relative+'/'+entry.name:entry.name
    if(entry.isDirectory())await hashEld(path)
    else if(entry.isFile())eldSources[path]=sha(await readFile(join(referenceRoot,'node_modules/eld',path)))
    else throw new Error('Unexpected non-file in pinned ELD package: '+path)
  }
}
await hashEld()
for(const path of sources){
  const bytes=await readFile(join(referenceRoot,path))
  assert.deepEqual(bytes,await readFile(path),'original reference differs: '+path)
  hashes[path]=sha(bytes)
}
const {WritingService}=await import(pathToFileURL(join(referenceRoot,sources[0])).href)
const {buildWritePrompt}=await import(pathToFileURL(join(referenceRoot,sources[1])).href)
const modes=['improve','formal','casual','concise','expand','simplify']
const inputEn='We need to finish the report today. Please check the facts and send the final version to the team.'
const inputDe='Wir müssen den Bericht heute fertigstellen. Bitte prüfe die Fakten und schicke die endgültige Fassung an das Team.'
const prompts=[]
for(const language of ['en','de'])for(const mode of modes){
  const text=language==='en'?inputEn:inputDe
  prompts.push({language,mode,text,prompt:buildWritePrompt(language,mode,text)})
}
const inputs=[]
function add(id,text,raw='Synthetic rewritten output.',context=8192,mode='improve',ready=true){inputs.push({id,text,raw,context,mode,ready})}
for(const mode of modes){add('english-'+mode,inputEn,'Rewritten text: A useful result.',8192,mode);add('german-'+mode,inputDe,'Umgeschriebener Text: Ein brauchbares Ergebnis.',8192,mode)}
const residues=['',' \t\r\n\uFEFF','\u0085','Rewritten text:','REWRITTEN TEXT \u00A0: \nresult',
  'Umgeschriebener Text:\n„Ergebnis“','rewritten\ttext: unchanged','rewritten text\u0085: unchanged',
  'Here is the rewrite: unchanged','"quoted"','“quoted”','„quoted“',"'quoted'",'"quoted "inside""',
  '“has closing ” inside”','"','""','“”','"  "','prefix "quote" suffix','<think>raw provider residue</think> kept',
  '```text\nkept\n```','😀 **literal** <script>inert</script>','\uFEFFRewritten text:\uFEFFresult\uFEFF']
for(const [i,raw] of residues.entries())add('residue-'+i,inputEn,raw)
for(const text of ['', ' \uFEFF\t', '\u0085', '\uFEFFhello\uFEFF', 'a', '😀', '🙂'.repeat(999)+'a🙂last'])add('input-'+inputs.length,text)
add('unready',inputEn,'unused',8192,'improve',false)
add('empty-before-ready',' ','unused',8192,'improve',false)
for(const context of [0,127,300,428,429,512,1024,4096,8192])add('context-'+context,inputEn,'result',context)
for(const n of [1,3,4,448,449,1152,1162,1163,1164,27170,27171,27172,27173])add('budget-'+n,'x'.repeat(n),'result')
const cases=[]
for(const input of inputs){
  let call=null,callCount=0
  const llm={isReady:()=>input.ready,contextWindowTokens:()=>input.context,
    generateRaw:async(prompt,options)=>{callCount++;call={prompt,maxTokens:options.maxTokens,noThink:options.noThink};return input.raw}}
  const service=new WritingService({llm:()=>llm})
  const row={...input,call:null,callCount:0}
  try{row.result=await service.improve(input.text,input.mode)}catch(error){row.error={code:error.code??null,message:error.message}}
  row.call=call;row.callCount=callCount;cases.push(row)
}
for(const [path,expected] of Object.entries(hashes))assert.equal(sha(await readFile(join(referenceRoot,path))),expected)
for(const [path,expected] of Object.entries(eldSources))assert.equal(sha(await readFile(join(referenceRoot,'node_modules/eld',path))),expected)
const fixture={schemaVersion:1,sourceHashes:hashes,eldSourceHashes:eldSources,
  scope:'Actual original service/prompt/detection execution with synthetic provider responses. No model, native application, training, network, or rewrite-quality proof.',prompts,cases}
await mkdir(dirname(output),{recursive:true})
const bytes=Buffer.from(JSON.stringify(fixture,null,2)+'\n')
await writeFile(output,bytes,{flag:'wx'})
console.log(JSON.stringify({prompts:prompts.length,cases:cases.length,sha256:sha(bytes),bytes:bytes.length,modelExecution:false}))
