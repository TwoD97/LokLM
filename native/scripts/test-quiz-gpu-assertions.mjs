import assert from 'node:assert/strict'
import test from 'node:test'
import {assertQuizPublication} from './quiz-gpu-assertions.mjs'

const view=(status,count,questions)=>({deck:{status,questionCount:count},questions})
for(const status of ['pending','generating','failed']){
  test(`${status} must expose neither rows nor a partial stored count`,()=>{
    assert.doesNotThrow(()=>assertQuizPublication(view(status,0,[])))
    assert.throws(()=>assertQuizPublication(view(status,0,[{id:1}])),/partially published/)
    assert.throws(()=>assertQuizPublication(view(status,1,[])),/partial stored question count/)
    assert.throws(()=>assertQuizPublication(view(status,1,[{id:1}])),/partially published/)
  })
}
test('ready publication is nonempty and count-consistent',()=>{
  assert.doesNotThrow(()=>assertQuizPublication(view('ready',2,[{id:1},{id:2}]),{requireReady:true}))
  assert.throws(()=>assertQuizPublication(view('ready',1,[{id:1},{id:2}])),/count differs/)
  assert.throws(()=>assertQuizPublication(view('ready',0,[])),/must contain/)
  assert.throws(()=>assertQuizPublication(view('generating',0,[]),{requireReady:true}))
})
test('malformed state or count cannot silently pass',()=>{
  for(const count of [-1,0.5,'1',Number.NaN])assert.throws(()=>assertQuizPublication(view('ready',count,[{id:1}])),/Invalid/)
  assert.throws(()=>assertQuizPublication(view('other',0,[])),/Unknown/)
})
