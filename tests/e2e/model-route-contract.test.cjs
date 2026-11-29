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
const trace=(type,active_origin,model_route=route,outcome='confirmed')=>({
  payload:{action:{type},active_origin,model_route,outcome}
});

test('repeated homepage navigation and model completion are not autonomous progress',()=>{
  const events=[
    trace('navigate','https://www.w3.org/','Browser Agent / compound_source:trusted_user_url'),
    trace('navigate','https://www.w3.org/'),
    trace('complete','https://www.w3.org/'),
    trace('scroll','https://www.w3.org/')
  ];
  assert.deepEqual(countConfirmedModelActions(events,'ollama','qwen3.5:0.8b','browsphere://start'),
    {chosen:3,progress:0});
});

test('grounded model navigation and interactive clicks count, denied actions do not',()=>{
  const events=[
    trace('navigate','https://www.w3.org/','Browser Agent / compound_source:trusted_user_url'),
    trace('navigate','https://www.w3.org/WAI/tutorials/images/'),
    trace('click','https://www.w3.org/WAI/tutorials/images/'),
    trace('click','https://www.w3.org/WAI/tutorials/images/',route,'denied'),
    trace('navigate','https://www.w3.org/','Browser Agent / ollama:qwen3.5:0.8b-stale')
  ];
  assert.deepEqual(countConfirmedModelActions(events,'ollama','qwen3.5:0.8b','browsphere://start'),
    {chosen:2,progress:2});
});
