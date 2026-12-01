// Actual original WorkspaceDb, exclusively disposable synthetic encrypted files.
// Run with the existing original tsx loader under an external <=60 second bound.
import assert from 'node:assert/strict'
import {readFile,writeFile,mkdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join,dirname} from 'node:path'
import {fileURLToPath,pathToFileURL} from 'node:url'

const [originalArg,outputArg]=process.argv.slice(2)
assert.ok(originalArg&&outputArg)
const original=resolve(originalArg),output=resolve(outputArg)
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../..')
const sha=b=>createHash('sha256').update(b).digest('hex')
const audit=await readFile(join(root,'docs/migration/QUIZ_REFERENCE_AUDIT.md'),'utf8')
const pins=Object.fromEntries([...audit.matchAll(/\| `([^`]+)` \| `([a-f0-9]{64})` \|/g)].map(m=>[m[1],m[2]]))
const sources=['src/main/db/sqlite/WorkspaceDb.ts','src/main/db/sqlite/schema.sql.ts','src/shared/quiz.ts']
const sourceHashes={}
for(const name of sources){sourceHashes[name]=sha(await readFile(join(original,name)));assert.equal(sourceHashes[name],pins[name],name)}
await mkdir(output) // never overwrite a capture
const keyHex='42'.repeat(32) // public synthetic fixture key, never an account key
let db,other
try {
  const {WorkspaceDb}=await import(pathToFileURL(join(original,sources[0])).href)
  db=await WorkspaceDb.open(join(output,'original-quiz.db'),keyHex,71)
  other=await WorkspaceDb.open(join(output,'other-workspace.db'),keyHex,72)
  const records=[]
  const save=(id,value,referenceDefect=false)=>records.push({id,value,referenceDefect})
  const first=await db.createDeck({name:'Synthetic ALPHA-47',documentIds:[1,2],questionCount:0,language:'en'})
  save('create-generating',first)
  const sameId=await other.createDeck({name:'Other workspace',documentIds:[1],questionCount:0,language:'de'})
  assert.equal(first.id,sameId.id)
  save('colliding-local-ids',{first,other:sameId})
  const questions=[
    {ordinal:0,stem:'When does ALPHA-47 start?',options:['Monday','Tuesday','Wednesday','Friday'],correctIndex:0,explanation:'The synthetic source says Monday.',sourceChunkIds:[101,102],themeTitle:'Timing'},
    {ordinal:1,stem:'Which code identifies this source?',options:['BETA-28','GAMMA-30','ALPHA-47','DELTA-40'],correctIndex:2,explanation:'The synthetic source identifies ALPHA-47.',sourceChunkIds:[102],themeTitle:'Identity'},
  ]
  await db.insertQuestions(first.id,questions)
  await db.updateDeckQuestionCount(first.id,questions.length)
  await db.setDeckStatus(first.id,'ready',null)
  const full=await db.getDeckWithQuestions(first.id)
  save('ready',full)
  const unfinished=await db.startAttempt(first.id)
  const attempt=await db.startAttempt(first.id)
  const answers=full.questions.map(q=>({questionId:q.id,selectedIndex:q.correctIndex,correct:true})).reverse()
  save('finished',await db.finishAttempt(attempt.id,answers,2))
  save('summary',await db.listDecks())
  save('history-includes-unfinished',await db.listAttempts(first.id))
  assert.equal((await db.listDecks())[0].attemptCount,1)
  assert.equal((await db.getAttempt(unfinished.id)).finishedAt,null)
  const permissive=await db.startAttempt(first.id)
  save('partial-original-acceptance',await db.finishAttempt(permissive.id,[answers[0]],7),true)
  save('overwrite-finished-original',await db.finishAttempt(permissive.id,[],0),true)
  const legacy=await db.createDeck({name:'Synthetic legacy persistence shape',documentIds:[],questionCount:1,language:'de'})
  await db.insertQuestions(legacy.id,[{...questions[0],options:['one','two'],sourceChunkIds:[],correctIndex:1}])
  await db.setDeckStatus(legacy.id,'ready',null)
  save('legacy-two-options-original',await db.getDeckWithQuestions(legacy.id),true)
  const doomed=await db.createDeck({name:'Delete fixture',documentIds:[1],questionCount:2,language:'en'})
  await db.insertQuestions(doomed.id,questions)
  const doomedAttempt=await db.startAttempt(doomed.id)
  await db.deleteDeck(doomed.id)
  assert.equal(await db.getAttempt(doomedAttempt.id),null)
  assert.deepEqual(await db.listQuestions(doomed.id),[])
  save('delete-cascade',{deck:await db.getDeck(doomed.id),attempt:await db.getAttempt(doomedAttempt.id),questions:await db.listQuestions(doomed.id)})
  const interrupted=await db.createDeck({name:'Interrupted',documentIds:[1],questionCount:0,language:'en'})
  save('reset-count',await db.resetStuckDecks())
  save('interrupted',await db.getDeck(interrupted.id))
  db.close();db=undefined
  db=await WorkspaceDb.open(join(output,'original-quiz.db'),keyHex,71)
  save('reopened-ready',await db.getDeckWithQuestions(first.id))
  save('reopened-history',await db.listAttempts(first.id))
  assert.deepEqual(records.find(r=>r.id==='ready').value,records.find(r=>r.id==='reopened-ready').value)
  db.close();db=undefined;other.close();other=undefined
  for(const name of sources)assert.equal(sha(await readFile(join(original,name))),sourceHashes[name])
  const fixture={schema:1,scope:'Original encrypted WorkspaceDb; public synthetic key/data only; no Auth or model',keyHex,workspaceId:71,records}
  const bytes=Buffer.from(JSON.stringify(fixture,null,2)+'\n')
  await writeFile(join(output,'fixture.json'),bytes,{flag:'wx'})
  const files={}
  for(const name of ['fixture.json','original-quiz.db','other-workspace.db']){
    const data=await readFile(join(output,name));files[name]={sha256:sha(data),bytes:data.length}
    if(name.endsWith('.db'))assert.notEqual(data.subarray(0,16).toString(),'SQLite format 3\0')
  }
  const manifest={schema:1,sourceHashes,scriptSha256:sha(await readFile(fileURLToPath(import.meta.url))),
    records:records.length,files,modelExecution:false,networkExecution:false,authExecution:false,databaseExecution:'synthetic only'}
  await writeFile(join(output,'manifest.json'),JSON.stringify(manifest,null,2)+'\n',{flag:'wx'})
  console.log(JSON.stringify(manifest))
}catch(error){
  db?.close();other?.close()
  await writeFile(join(output,'failure.json'),JSON.stringify({error:String(error),sourceHashes,modelExecution:false,authExecution:false},null,2)+'\n',{flag:'wx'})
  throw error
}
