'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const {traceRouteMatchesModel: matches,countConfirmedModelActions}=require('./model-route-contract.cjs');

test('namespaced model IDs and exact provider labels are preserved',()=>{
  assert.equal(matches('Browser Agent / ollama:openbmb/minicpm5:latest / supervisor_recovery',
    'ollama','openbmb/minicpm5:latest'),true);
  assert.equal(matches('Browser Agent / ollama:openbmb/minicpm5:latest-stale',
    'ollama','openbmb/minicpm5:latest'),false);
  assert.equal(matches('Browser Agent / ollama:custom-model / fresh_dom_replan',
    'ollama','custom-model'),true);
  assert.equal(matches('Browser Agent / litellm:custom-model',
    'ollama','custom-model'),false);
  assert.equal(matches('Browser Agent / litellm:custom-model',
    'litellm','custom-model'),true);
  assert.equal(matches('Browser Agent / recovery:ranked_live_alternative',
    'ollama','custom-model'),false);
});

const route='Browser Agent / ollama:qwen3.5:0.8b';
const trace=(type,outcome='confirmed',model_route=route)=>({payload:{action:{type},outcome,model_route}});
test('completion, dispatch-only and denied actions cannot prove model progress',()=>{
  assert.deepEqual(countConfirmedModelActions([
    trace('complete'),trace('scroll','ok'),trace('navigate','ok'),trace('click','denied'),
    trace('click','unverified'),trace('navigate','confirmed','Browser Agent / native:route'),
    trace('click','confirmed',route+'-stale')
  ],'ollama','qwen3.5:0.8b'),{chosen:2,progress:0});
});
test('a scroll counts only after native postcondition confirmation',()=>{
  assert.deepEqual(countConfirmedModelActions([
    trace('scroll','confirmed'),trace('scroll','ok')
  ],'ollama','qwen3.5:0.8b'),{chosen:2,progress:1});
});
test('only trusted native effect confirmations count as progress',()=>{
  assert.deepEqual(countConfirmedModelActions([
    trace('click'),trace('navigate'),trace('type_text','ok'),trace('press_key','failed')
  ],'ollama','qwen3.5:0.8b'),{chosen:3,progress:2});
});
