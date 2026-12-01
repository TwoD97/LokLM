// Preserve the installed original ELD model and capture the actual original detector.
import assert from 'node:assert/strict'
import {readFile,writeFile,mkdir,readdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve,join} from 'node:path'
import {pathToFileURL} from 'node:url'

const [referenceRoot,destination,fixturePath]=process.argv.slice(2).map(p=>resolve(p))
const eldRoot=join(referenceRoot,'node_modules/eld')
const sha=b=>createHash('sha256').update(b).digest('hex')
const load=async path=>import(pathToFileURL(join(eldRoot,path)).href)
const {eld}=await load('src/entries/static.large.js')
const {ngramsData}=await load('src/ngrams/large.js')
const {dictionary}=await load('src/dictionary.js')
const {avgScore}=await load('src/avgScore.js')
const {separators}=await load('src/regexPatterns.js')
assert.ok(separators.source.includes('(?<!'),'actual original lookbehind variant required')
assert.equal(ngramsData.type,'L60')
const hashes={}
async function hashTree(relative=''){
  for(const entry of await readdir(join(eldRoot,relative),{withFileTypes:true})){
    const path=relative?relative+'/'+entry.name:entry.name
    if(entry.isDirectory())await hashTree(path)
    else if(entry.isFile())hashes[path]=sha(await readFile(join(eldRoot,path)))
    else throw new Error('Unexpected non-file '+path)
  }
}
await hashTree()
const application='src/main/services/documents/languageDetector.ts'
const applicationBytes=await readFile(join(referenceRoot,application))
assert.deepEqual(applicationBytes,await readFile(application))
const detector=await import(pathToFileURL(join(referenceRoot,application)).href)
const units=text=>Array.from({length:text.length},(_,i)=>text.charCodeAt(i))
const flags=Buffer.alloc(65536),lower=[]
const cased=/\p{Cased}/u,ignorable=/\p{Case_Ignorable}/u
for(let code=0;code<65536;code++){
  const c=String.fromCharCode(code),apostrophe=[39,96,0x2019].includes(code)
  separators.lastIndex=0
  const isSeparator=separators.test(c)
  separators.lastIndex=0
  flags[code]=(!isSeparator&&!apostrophe?1:0)|(cased.test(c)?2:0)|(ignorable.test(c)?4:0)
  const mapped=c.toLowerCase()
  if(mapped!==c)lower.push([code,units(mapped)])
}
const languages=Object.values(ngramsData.languages)
assert.equal(languages.length,60)
const dict=dictionary.map(c=>{assert.equal(c.length,1);assert.ok(c.charCodeAt(0)<256);return c.charCodeAt(0)})
const metadata={version:1,type:ngramsData.type,languages,averageScores:languages.map(code=>avgScore[code]),dictionary:dict,lowercase:lower}
const keys=Object.keys(ngramsData.ngrams).sort()
const records=keys.map(key=>{
  const bytes=units(key);assert.ok(bytes.every(n=>n<256));assert.ok(bytes.length<256)
  const scores=Object.entries(ngramsData.ngrams[key]);assert.ok(scores.length<256)
  return Buffer.from([bytes.length,...bytes,scores.length,...scores.flatMap(([lang,score])=>{
    assert.ok(+lang<60&&Number.isInteger(score)&&score>=0&&score<256);return [+lang,score]
  })])
})
const offsets=Buffer.alloc(4*(keys.length+2));offsets.writeUInt32LE(keys.length,0)
let at=0
for(let i=0;i<records.length;i++){offsets.writeUInt32LE(at,4*(i+1));at+=records[i].length}
offsets.writeUInt32LE(at,4*(keys.length+1))
const files={'metadata.json':Buffer.from(JSON.stringify(metadata)+'\n'),'unicode-flags.bin':flags,
  'ngrams.bin':Buffer.concat([offsets,...records]),'LICENSE':await readFile(join(eldRoot,'LICENSE'))}
await mkdir(destination)
for(const [path,bytes] of Object.entries(files))await writeFile(join(destination,path),bytes,{flag:'wx'})
const samples=[]
const add=(id,text)=>samples.push({id,inputUnits:units(text)})
for(const [id,text] of Object.entries({
  english:'Please improve this paragraph and keep its original meaning. The meeting starts tomorrow morning.',
  german:'Bitte verbessere diesen Absatz und bewahre seine ursprüngliche Bedeutung. Die Sitzung beginnt morgen früh.',
  french:'Bonjour, je voudrais améliorer ce texte pour que chaque personne puisse comprendre le message.',
  spanish:'Quiero mejorar este texto para que todas las personas puedan entender el mensaje con claridad.',
  italian:'Vorrei migliorare questo testo per rendere il messaggio più chiaro e facile da leggere.',
  dutch:'Ik wil deze tekst verbeteren zodat iedereen de boodschap duidelijk kan begrijpen.',
  russian:'Пожалуйста, исправьте этот текст и сохраните его первоначальный смысл.',
  greek:'Θέλω να βελτιώσω αυτό το κείμενο ώστε όλοι να καταλάβουν το μήνυμα.',
  arabic:'أريد تحسين هذا النص حتى يتمكن الجميع من فهم الرسالة بوضوح.',
  japanese:'この文章をもっと分かりやすくしてください。元の意味を変えないでください。',
  chinese:'请改进这段文字，使每个人都能清楚地理解其中的含义。',
  hindi:'कृपया इस पाठ को सुधारें ताकि हर कोई संदेश को स्पष्ट रूप से समझ सके।',
  turkish:'Bu metni herkesin mesajı açıkça anlayabilmesi için geliştirmek istiyorum.',
  short_de:'Was ist das?',short_en:'What is this?',umlaut:'Wofür?',ambiguous:'OK',empty:'',
  contractions:"don't can't shouldn’t ``we're''",noise:'https://example.invalid/test?q=12 user@example.invalid 123abc',
  fallback_tail:'x'.repeat(1000)+' warum',bom:'\uFEFFBitte prüfen\uFEFF',nel:'\u0085',
}))add(id,text)
for(let i=0;i<128;i++){add('ascii-'+i,'hello'+String.fromCharCode(i)+'world');add('single-'+i,String.fromCharCode(i))}
const boundaries=[0x85,0xa0,0xaa,0xb5,0xba,0xc0,0xd7,0xdf,0x130,0x178,0x17f,0x2c1,0x2c2,0x300,0x345,0x370,0x3a3,0x3c2,0x3c3,0x5d0,0x621,0x900,0x2018,0x2019,0x201a,0x2028,0x2029,0x212a,0x3000,0x3041,0xd7ff,0xd800,0xdc00,0xdfff,0xe000,0xfeff,0xfffd]
for(const code of boundaries){const c=String.fromCharCode(code);add('unicode-'+code,'Hello '+c+' world '+c+c);add('sigma-'+code,'ΑΣ'+c+'ΑΣ'+c+'A')}
for(const text of ['Σ','ΑΣ','ΑΣΑ','ΑΣ́','ΆΣ','ΑΣ’','ΑΣ’Α','ΑΣ`Α','ΑΣ\'Α','İ','İΣ','Σİ','ΟΣ ΟΣΑ','\ud83d','\udc00','\ud83dA','\ud83d\ude42',"word...'''next","word'''...next"] )add('special-'+samples.length,text)
for(const length of [2,3,4,5,69,70,71,349,350,351,379,380,381,999,1000,1001,1999,2000,2001]){
  add('long-'+length,'a'.repeat(length)+' die');add('words-'+length,('Bitte '+ 'englisch ').repeat(Math.ceil(length/15)).slice(0,length)+' the')
}
let seed=0x5a17
for(let i=0;i<200;i++){
  let text=''
  for(let j=0;j<20;j++){seed=(Math.imul(seed,1664525)+1013904223)>>>0;text+=String.fromCharCode(seed>>>16)}
  add('deterministic-bmp-'+i,text)
}
for(const row of samples){
  const text=String.fromCharCode(...row.inputUnits)
  const result=eld.detect(text)
  row.direct={language:result.language,scores:result.getScores(),reliable:result.isReliable()}
  row.normalizedUnits=units(text.substring(0,1000).replace(separators,' ').trim().toLowerCase())
  row.responseEn=await detector.detectResponseLanguage(text,'en')
  row.responseDe=await detector.detectResponseLanguage(text,'de')
  row.chunk=await detector.detectChunkLanguage(text)
  row.iso=await detector.detectIsoLanguage(text)
}
for(const [path,expected] of Object.entries(hashes))assert.equal(sha(await readFile(join(eldRoot,path))),expected)
const generated=Object.fromEntries(Object.entries(files).map(([path,bytes])=>[path,{sha256:sha(bytes),bytes:bytes.length}]))
const provenance={source:'Installed original npm eld 2.0.3, L60, Apache-2.0',sourceHashes:hashes,
  applicationSha256:sha(applicationBytes),node:process.version,icu:process.versions.icu,unicode:process.versions.unicode,
  generated,ngrams:keys.length,lowercaseMappings:lower.length,
  transformations:'Lossless sorted byte-key/score table and original-runtime BMP Unicode/lowercase tables. Scores and all 60 languages preserved. Default cleanup=false/subset=false only.'}
await writeFile(join(destination,'PROVENANCE.json'),JSON.stringify(provenance,null,2)+'\n',{flag:'wx'})
const fixture=Buffer.from(JSON.stringify({version:1,provenance,cases:samples},null,2)+'\n')
await writeFile(fixturePath,fixture,{flag:'wx'})
console.log(JSON.stringify({cases:samples.length,ngrams:keys.length,fixtureBytes:fixture.length,fixtureSha256:sha(fixture),generated,modelExecution:false}))
