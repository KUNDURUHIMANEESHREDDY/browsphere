'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const {assessComplexResearch}=require('./complex-research-contract.cjs');
const py='https://docs.python.org/3/tutorial/datastructures.html';
const js='https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Array/map';
function valid() {
  return {status:'completed',verified:true,verificationReports:1,approvalRequired:false,
    report:{status:'evidence_checked',findings:[
      {url:py,claim:'List comprehensions produce a list',quote:'List comprehensions provide a concise way to create lists.'},
      {url:py,claim:'List filtering conditions are supported',quote:'A list comprehension can use an if clause to filter values.'},
      {url:js,claim:'Array.map returns a new array',quote:'The map() method creates a new array populated with the results of calling a provided function.'},
      {url:js,claim:'A callback transforms each element',quote:'It calls a callback function for every element in the array.'}
    ]},
    observations:[{status:'observed',changed:true,originChanged:true}],
    actions:[
      {type:'click',outcome:'ok',modelRoute:'Browser Agent / ollama:lfm3:1.7b'},
      {type:'navigate',outcome:'confirmed',modelRoute:'Browser Agent / ollama:lfm3:1.7b'}
    ]
  };
}
test('complex live acceptance requires two genuine model-selected browser actions and exact sources',()=>{
  const result=assessComplexResearch(valid(),'lfm3:1.7b',py,js);
  assert.equal(result.pass,true);
  assert.equal(result.modelActions,2);
});
test('deterministic source handoff with perfect facts is not autonomy',()=>{
  const task=valid(); task.actions=[{type:'navigate',outcome:'confirmed',modelRoute:'Browser Agent / compound_source:trusted_user_url'}];
  const result=assessComplexResearch(task,'lfm3:1.7b',py,js);
  assert.equal(result.pass,false);assert.equal(result.checks.genuineMultiStepModelActions,false);
});
test('two acknowledgements from different or denied model do not pass',()=>{
  const task=valid();task.actions[1].modelRoute='Browser Agent / ollama:qwen3.5:0.8b';
  assert.equal(assessComplexResearch(task,'lfm3:1.7b',py,js).pass,false);
  task.actions[1].modelRoute='Browser Agent / ollama:lfm3:1.7b';task.actions[1].outcome='denied';
  assert.equal(assessComplexResearch(task,'lfm3:1.7b',py,js).pass,false);
});
test('wrong same-host page, missing distinction, or unverified report never pass',()=>{
  const task=valid();task.report.findings[0].url='https://docs.python.org/3/tutorial/index.html';
  assert.equal(assessComplexResearch(task,'lfm3:1.7b',py,js).pass,false);
  const missing=valid();missing.report.findings=missing.report.findings.filter(f=>!/callback/i.test(f.quote));
  assert.equal(assessComplexResearch(missing,'lfm3:1.7b',py,js).pass,false);
  const invalid=valid();invalid.report.status='partial_evidence';
  assert.equal(assessComplexResearch(invalid,'lfm3:1.7b',py,js).pass,false);
  const unchanged=valid();unchanged.observations=[{status:'observed',changed:false}];
  assert.equal(assessComplexResearch(unchanged,'lfm3:1.7b',py,js).pass,false);
});
