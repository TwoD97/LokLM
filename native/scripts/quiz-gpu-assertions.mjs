// Pure publication checks shared by the real harness and synthetic tests.
import assert from 'node:assert/strict'

export function assertQuizPublication(quiz,{requireReady=false}={}){
  assert.ok(Array.isArray(quiz.questions),'Quiz questions must be an array')
  assert.ok(Number.isSafeInteger(quiz.deck.questionCount)&&quiz.deck.questionCount>=0,'Invalid stored question count')
  assert.ok(['pending','generating','failed','ready'].includes(quiz.deck.status),'Unknown Quiz state')
  if(requireReady)assert.equal(quiz.deck.status,'ready')
  if(quiz.deck.status==='ready'){
    assert.ok(quiz.questions.length>0,'Ready deck must contain questions')
    assert.equal(quiz.deck.questionCount,quiz.questions.length,'Ready count differs from published questions')
  }else{
    assert.equal(quiz.questions.length,0,'Non-ready deck exposes partially published questions')
    assert.equal(quiz.deck.questionCount,0,'Non-ready deck exposes a partial stored question count')
  }
}
