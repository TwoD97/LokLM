// Test exact marked helper declarations without importing Playwright/the app harness.
import assert from 'node:assert/strict'
import test from 'node:test'
import {readFile} from 'node:fs/promises'
import vm from 'node:vm'

const source=await readFile(new URL('./normal-quiz-gpu.mjs',import.meta.url),'utf8')
const begin='// BEGIN PURE LIFECYCLE HELPERS (mock-tested without importing this harness).'
const end='// END PURE LIFECYCLE HELPERS'
assert.equal(source.split(begin).length,2);assert.equal(source.split(end).length,2)
const exact=source.split(begin)[1].split(end)[0]
const {cleanupBound,observeLoad}=vm.runInNewContext(exact+'\n({cleanupBound,observeLoad})',{setTimeout,clearTimeout,Date})

test('never-settling modal/log promises have an independent cleanup bound',async()=>{
  await assert.rejects(cleanupBound(new Promise(()=>{}),'modal',1),/Cleanup deadline: modal/)
  assert.equal(await cleanupBound(Promise.resolve('closed'),'log',100),'closed')
})
test('load rejection is independently retained while picker remains unresolved',async()=>{
  const receipt={state:'pending'},saved=[]
  const failure=new Error('actual backend rejection')
  await assert.rejects(observeLoad(Promise.reject(failure),receipt,async r=>saved.push(JSON.parse(JSON.stringify(r)))),e=>e===failure)
  assert.equal(receipt.state,'rejected');assert.match(receipt.error,/actual backend rejection/)
  assert.equal(saved[0].state,'rejected')
})
test('persistence failure does not replace actual load rejection',async()=>{
  const receipt={},original=new Error('actual refusal')
  await assert.rejects(observeLoad(Promise.reject(original),receipt,async()=>{throw new Error('disk failed')}),e=>e===original)
  assert.match(receipt.error,/actual refusal/);assert.match(receipt.persistenceError,/disk failed/)
})
test('resolved load receipt retains exact actual response',async()=>{
  const receipt={},response={message:'Model loaded',status:{actual:true}},saved=[]
  assert.equal(await observeLoad(Promise.resolve(response),receipt,async r=>saved.push(r)),response)
  assert.equal(receipt.value,response);assert.equal(saved[0].state,'resolved')
})
