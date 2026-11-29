'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {classifyRun, summarize} = require('./classify-lucia-failures.cjs');

test('verified read-only shortcut is not model-driven autonomy', () => {
  assert.equal(classifyRun({passed:false,final_status:'completed',verified_task:true,
    source_path_verified:true,findings:1,model_progress_actions:0}),
    'verified_task_without_model_progress');
});
test('unobserved target remains separate from model action failure', () => {
  assert.equal(classifyRun({passed:false,final_status:'unverified',model_actions:3,
    model_progress_actions:0,errors:['DENIED: Requested source destination has not been observed']}),
    'destination_not_observed');
});
test('loop stalls and evidence rejection are different failure families', () => {
  assert.equal(classifyRun({passed:false,final_status:'halted',
    errors:['browser actions repeated without changing the observed page']}),
    'action_loop_without_progress');
  assert.equal(classifyRun({passed:false,final_status:'unverified',
    errors:['Independent evidence verification failed: unsupported claim']}),
    'evidence_rejected');
});
test('passing or resource blocked tasks are never misclassified as model failures', () => {
  assert.deepEqual(summarize({runs:[
    {passed:true,final_status:'completed',model_progress_actions:1},
    {passed:false,final_status:'resource_blocked'},
    {passed:false,final_status:'completed',verified_task:true,findings:1,model_progress_actions:0}
  ]}), {passed:1,resource_blocked:1,verified_task_without_model_progress:1});
});
