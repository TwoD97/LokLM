// Captures the actual original Writing dictionary; no app, model or network runs.
// Node 23.6+ strips the type-only import natively, so no transpiler is involved.
import assert from 'node:assert/strict'
import {readFile,writeFile,mkdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join,dirname} from 'node:path'
import {pathToFileURL} from 'node:url'

const [referenceRoot,output]=process.argv.slice(2).map(p=>resolve(p))
assert.ok(referenceRoot&&output,'reference root and new output are required')
assert.ok(process.features.typescript,'Node type stripping is required to load the original dictionary')
const source='src/renderer/src/i18n/dict_writing.ts'
const bytes=await readFile(join(referenceRoot,source))
assert.deepEqual(bytes,await readFile(source),'original reference differs: '+source)
const {writingDict}=await import(pathToFileURL(join(referenceRoot,source)).href)
const languages=Object.keys(writingDict).sort()
assert.deepEqual(languages,['de','en'],'original dictionary languages')
const keys=Object.keys(writingDict.en)
assert.deepEqual(Object.keys(writingDict.de).sort(),[...keys].sort(),'DE/EN key sets differ')
for(const language of languages)for(const key of keys){
  assert.equal(typeof writingDict[language][key],'string',language+' '+key)
  assert.ok(key.startsWith('writing.'),key)
}
const fixture={schemaVersion:1,source,sourceSha256:createHash('sha256').update(bytes).digest('hex'),
  node:process.version,scope:'Actual original renderer dictionary values. No app, model, network or rendering ran.',
  keyOrder:keys,dictionary:writingDict}
await mkdir(dirname(output),{recursive:true})
const json=Buffer.from(JSON.stringify(fixture,null,2)+'\n')
await writeFile(output,json,{flag:'wx'})
console.log(JSON.stringify({keys:keys.length,languages,bytes:json.length,sha256:createHash('sha256').update(json).digest('hex')}))
