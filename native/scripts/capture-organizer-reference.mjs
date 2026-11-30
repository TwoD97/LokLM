// Synthetic in-memory original service only; no account, model, or network.
import {OrganizerService} from '../../src/main/services/organizer/OrganizerService.ts'
import {readFile,writeFile} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {resolve} from 'node:path'
const output=resolve('native/crates/core/tests/fixtures/original-organizer-v1.json')
const values=new Map()
const service=new OrganizerService({getKv:k=>values.get(k)??null,setKv:(k,v)=>values.set(k,v),deleteKv:k=>values.delete(k)},async()=>{},()=>true)
const note=await service.saveNote({title:'  Original synthetic note  ',body:'Grüße 😀\n**Literal Markdown**\n<script>inert</script>'})
await service.saveTask({title:'Synthetic task',completed:true,dueDate:'2028-02-29'})
await service.saveEvent({title:'Synthetic event',date:'2028-02-29',startTime:'09:00',endTime:'10:00',details:'Original calendar'})
const snapshot=values.get('organizer.v1')
const probes=[]
for(const [kind,input] of [
 ['Note',{title:'\uFEFF trimmed \uFEFF',body:' '}],
 ['Note',{title:'\u0085',body:''}],
 ['Note',{title:'😀'.repeat(100),body:''}],
 ['Note',{title:'😀'.repeat(101),body:''}],
 ['Note',{title:' ',body:''}],
 ['Note',{title:'Valid',body:'\0'}],
 ['Task',{title:'Leap',completed:false,dueDate:'2028-02-29'}],
 ['Task',{title:'Not leap',completed:false,dueDate:'2027-02-29'}],
 ['Task',{title:'Zero year',completed:false,dueDate:'0000-01-01'}],
 ['Event',{title:'All day',date:'2028-02-29',startTime:null,endTime:null,details:''}],
 ['Event',{title:'Equal',date:'2028-02-29',startTime:'09:00',endTime:'09:00',details:''}],
]){
 try{const saved=await service['save'+kind](input);const {id,revision,createdAt,updatedAt,...fields}=saved;probes.push({kind:kind.toLowerCase()+'s',input,accepted:true,fields})}
 catch{probes.push({kind:kind.toLowerCase()+'s',input,accepted:false})}
}
const files=['src/main/services/organizer/OrganizerService.ts','src/shared/organizer.ts']
const sourceHashes=Object.fromEntries(await Promise.all(files.map(async p=>[p,createHash('sha256').update(await readFile(p)).digest('hex')])))
await writeFile(output,JSON.stringify({sourceHashes,snapshot:JSON.parse(snapshot),note,probes},null,2)+'\n',{flag:'wx'})
console.log(JSON.stringify({probes:probes.length,output}))
