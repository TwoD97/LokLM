// Test exact marked helper declarations without importing Playwright/the app harness.
import assert from 'node:assert/strict'
import test from 'node:test'
import {readFile} from 'node:fs/promises'
import vm from 'node:vm'
import {EventEmitter} from 'node:events'

const source=await readFile(new URL('./normal-quiz-gpu.mjs',import.meta.url),'utf8')
const begin='// BEGIN PURE LIFECYCLE HELPERS (mock-tested without importing this harness).'
const end='// END PURE LIFECYCLE HELPERS'
assert.equal(source.split(begin).length,2);assert.equal(source.split(end).length,2)
const exact=source.split(begin)[1].split(end)[0]
const {cleanupBound,observeLoad,closeOwnedApp}=vm.runInNewContext(exact+'\n({cleanupBound,observeLoad,closeOwnedApp})',{setTimeout,clearTimeout,Date})

const teardown=()=>new Error('page.evaluate: Target page, context or browser has been closed')
function app(){
  const child=Object.assign(new EventEmitter(),{pid:12345,exitCode:null,signalCode:null})
  child.exit=(code=0,signal=null)=>{child.exitCode=code;child.signalCode=signal;child.emit('exit',code,signal)}
  return child
}
const livePage=evaluate=>({isClosed:()=>false,evaluate})
const closeLimits={dispatchMs:30,exitMs:30}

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

test('close accepts only exact teardown plus matching spawned child exit0',async()=>{
  const child=app(),receipt={}
  const page=livePage(()=>{child.exit();return Promise.reject(teardown())})
  await closeOwnedApp(page,child,receipt,closeLimits)
  assert.equal(receipt.closeDispatched,true);assert.equal(receipt.closeTeardownObserved,true)
  assert.equal(receipt.closeTeardownAccepted,true);assert.equal(receipt.childExit.pid,child.pid)
  assert.equal(receipt.childExit.code,0);assert.equal(receipt.childExit.signal,null)
  assert.equal(receipt.childExit.observedVia,'spawned-child-exit-event');assert.equal(child.listenerCount('exit'),0)
})

test('normal close response waits for actual exit and retains receipt',async()=>{
  const child=app(),receipt={}
  await closeOwnedApp(livePage(async()=>{queueMicrotask(()=>child.exit());return {closed:true}}),child,receipt,closeLimits)
  assert.equal(receipt.closeTeardownObserved,false);assert.equal(receipt.closeTeardownAccepted,false)
  assert.equal(receipt.childExit.code,0);assert.equal(child.listenerCount('exit'),0)
})

test('teardown rejection can precede delayed matching clean exit',async()=>{
  const child=app(),receipt={}
  await closeOwnedApp(livePage(()=>{setTimeout(()=>child.exit(),1);return Promise.reject(teardown())}),child,receipt,closeLimits)
  assert.equal(receipt.closeTeardownAccepted,true)
})

for(const [name,code,signal] of [['nonzero',7,null],['signal',null,'SIGTERM']]){
  test(`teardown with ${name} exit remains a failure`,async()=>{
    const child=app(),receipt={}
    await assert.rejects(closeOwnedApp(livePage(()=>{child.exit(code,signal);return Promise.reject(teardown())}),child,receipt,closeLimits),/did not confirm exit code 0/)
    assert.equal(receipt.closeTeardownObserved,true);assert.equal(receipt.closeTeardownAccepted,false)
    assert.equal(receipt.childExit.code,code);assert.equal(receipt.childExit.signal,signal)
  })
}

test('unrelated dispatch rejection is not swallowed even after clean exit',async()=>{
  const child=app(),receipt={},failure=new Error('backend close refused')
  await assert.rejects(closeOwnedApp(livePage(()=>{child.exit();return Promise.reject(failure)}),child,receipt,closeLimits),e=>e===failure)
  assert.equal(receipt.closeTeardownObserved,false);assert.equal(receipt.childExit.code,0)
})

test('dispatch deadline is not forgiven by clean child exit',async()=>{
  const child=app(),receipt={}
  await assert.rejects(closeOwnedApp(livePage(()=>{child.exit();return new Promise(()=>{})}),child,receipt,{dispatchMs:1,exitMs:30}),/Cleanup deadline: close dispatch/)
  assert.equal(receipt.closeTeardownAccepted,false);assert.equal(receipt.childExit.code,0)
})

test('foreign child exit cannot authorize teardown while owned child remains live',async()=>{
  const child=app(),foreign=app(),receipt={};foreign.pid=999
  await assert.rejects(closeOwnedApp(livePage(()=>{foreign.exit();return Promise.reject(teardown())}),child,receipt,{dispatchMs:30,exitMs:1}),/Cleanup deadline: app exit/)
  assert.equal(child.exitCode,null);assert.equal(receipt.childExit,undefined)
  assert.equal(receipt.closeTeardownAccepted,false);assert.equal(child.listenerCount('exit'),0)
})

test('changed child identity cannot authorize teardown',async()=>{
  const child=app(),receipt={}
  await assert.rejects(closeOwnedApp(livePage(()=>{child.pid=999;child.exit();return Promise.reject(teardown())}),child,receipt,closeLimits),/did not confirm exit code 0/)
  assert.equal(receipt.closeTeardownAccepted,false)
})

test('premature page closure or prior exit0 is not normal close acknowledgement',async()=>{
  const prior=app(),receipt={};prior.exit()
  await assert.rejects(closeOwnedApp(livePage(()=>assert.fail('Must not dispatch')),prior,receipt,closeLimits),/exited before close/)
  assert.equal(receipt.childExit.code,0);assert.equal(receipt.closeDispatched,false)
  const live=app(),closed={isClosed:()=>true,evaluate:()=>assert.fail('Must not dispatch')}
  await assert.rejects(closeOwnedApp(closed,live,{},closeLimits),/page closed before close/)
  assert.equal(live.listenerCount('exit'),0)
})

test('accepted app teardown cannot swallow browser or log cleanup failures',async()=>{
  const child=app(),report={},nativeLog=new EventEmitter()
  let destroyed=false
  nativeLog.end=()=>{throw new Error('log close failed')}
  nativeLog.destroy=()=>{destroyed=true}
  const page=livePage(()=>{child.exit();return Promise.reject(teardown())})
  const browser={close:async()=>{throw new Error('browser detach failed')}}
  const start=source.indexOf('async function close(){'),end=source.indexOf('\nasync function picker(){',start)
  assert.ok(start>0&&end>start)
  const close=vm.runInNewContext(exact+'\n'+source.slice(start,end)+'\nclose',
    {setTimeout,clearTimeout,Date,child,report,nativeLog,page,browser})
  await assert.rejects(close(),error=>/browser detach failed/.test(error.message)&&/log close failed/.test(error.message))
  assert.equal(report.closeTeardownAccepted,true);assert.equal(report.childExit.code,0)
  assert.equal(destroyed,true)
})
