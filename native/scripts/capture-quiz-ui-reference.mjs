// Execute exact AST-selected ORIGINAL helper declarations, not a port or React mock.
import assert from 'node:assert/strict'
import {readFile,writeFile,mkdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {createRequire} from 'node:module'
import {resolve,join,dirname} from 'node:path'
import {fileURLToPath} from 'node:url'
import vm from 'node:vm'

const [originalArg,outputArg]=process.argv.slice(2)
assert.ok(originalArg&&outputArg)
const original=resolve(originalArg),output=resolve(outputArg)
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../..')
const sha=b=>createHash('sha256').update(b).digest('hex')
const audit=await readFile(join(root,'docs/migration/QUIZ_REFERENCE_AUDIT.md'),'utf8')
const pins=Object.fromEntries([...audit.matchAll(/\| `([^`]+)` \| `([a-f0-9]{64})` \|/g)].map(m=>[m[1],m[2]]))
const sources=['src/renderer/src/quiz/QuizRunner.tsx','src/renderer/src/quiz/QuizDeckHistory.tsx','src/renderer/src/i18n/dict_quiz.ts','src/renderer/src/quiz/quiz.css']
const sourceHashes={},texts={}
for(const name of sources){const bytes=await readFile(join(original,name));sourceHashes[name]=sha(bytes);assert.equal(sourceHashes[name],pins[name],name);texts[name]=bytes.toString('utf8')}
const require=createRequire(join(original,'package.json'))
const ts=require('typescript') // existing installation only
function extract(name,names){
  const file=ts.createSourceFile(name,texts[name],ts.ScriptTarget.Latest,true,ts.ScriptKind.TSX)
  const declarations=file.statements.filter(node=>ts.isFunctionDeclaration(node)&&names.includes(node.name?.text))
  assert.equal(declarations.length,names.length)
  const source=declarations.map(node=>node.getText(file).replace(/^export\s+/,''))
    .join('\n')+'\nglobalThis.helpers={'+names.join(',')+'};'
  const context={}
  vm.runInNewContext(ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText,context,{timeout:1000})
  return {helpers:context.helpers,extractedSha256:sha(source)}
}
const runner=extract(sources[0],['shuffle','permutation'])
const history=extract(sources[1],['scoreTone','formatDuration'])
const dictContext={exports:{}}
vm.runInNewContext(ts.transpileModule(texts[sources[2]],{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText,dictContext,{timeout:1000})
const mask=(1n<<32n)-1n
let inverse=1n;for(let i=0;i<6;i++)inverse=inverse*(2n-1664525n*inverse)&mask
const endpointSeed=Number(((mask-1013904223n)*inverse)&mask)
const records=[]
for(const seed of [1,2,31,2147483647,2147483648,4294967295,9007199254740991,endpointSeed]){
  const input=[11,12,13,14],result=runner.helpers.shuffle(input,seed)
  records.push({id:'shuffle-'+seed,seed,input,result,undefinedPositions:result.flatMap((v,i)=>v===undefined?[i]:[]),referenceDefect:result.length!==input.length||result.some(v=>v===undefined)})
}
for(const attemptId of [1,2,2147483648,9007199254740991])for(const questionId of [1,12,9007199254740991]){
  const seed=attemptId*31+questionId,result=runner.helpers.permutation(4,seed)
  records.push({id:'options-'+attemptId+'-'+questionId,attemptId,questionId,seed,result})
}
for(const pct of [0,49,50,79,80,100,150])records.push({id:'tone-'+pct,pct,result:history.helpers.scoreTone(pct)})
for(const finishedAt of [null,90,100,161,3700])records.push({id:'duration-'+finishedAt,startedAt:100,finishedAt,result:history.helpers.formatDuration(100,finishedAt)})
await mkdir(output)
await writeFile(join(output,'fixture.json'),JSON.stringify({schema:1,records,endpointSeed,componentExecution:false},null,2)+'\n',{flag:'wx'})
await writeFile(join(output,'dictionary.json'),JSON.stringify(dictContext.exports.quizDict,null,2)+'\n',{flag:'wx'})
await writeFile(join(output,'original.css'),await readFile(join(original,sources[3])),{flag:'wx'})
for(const name of sources)assert.equal(sha(await readFile(join(original,name))),sourceHashes[name])
const files={}
for(const name of ['fixture.json','dictionary.json','original.css']){const bytes=await readFile(join(output,name));files[name]={sha256:sha(bytes),bytes:bytes.length}}
const manifest={schema:1,sourceHashes,files,records:records.length,runnerExtraction:runner.extractedSha256,historyExtraction:history.extractedSha256,
  extraction:'Only exact named function declarations; export keyword removed; TypeScript types erased by existing compiler; no component imports/execution',
  scriptSha256:sha(await readFile(fileURLToPath(import.meta.url))),node:process.version,typescript:ts.version,
  modelExecution:false,networkExecution:false,componentExecution:false,databaseExecution:false}
await writeFile(join(output,'manifest.json'),JSON.stringify(manifest,null,2)+'\n',{flag:'wx'})
console.log(JSON.stringify(manifest))
