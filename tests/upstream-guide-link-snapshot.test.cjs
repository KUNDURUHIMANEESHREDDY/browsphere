'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const fs=require('node:fs');
const path=require('node:path');
const rust=fs.readFileSync(path.join(__dirname,'../src-tauri/src/agent/dom_extractor.rs'),'utf8');
function nativeScript(){
  const begin=rust.indexOf('r#"(function() {{');
  assert.notEqual(begin,-1,'Rust snapshot body must be present');
  const end=rust.indexOf('"#,',begin+3);
  assert.ok(end>begin,'Rust format-string boundary must exist');
  return rust.slice(begin+3,end)
    .replaceAll('{{','{').replaceAll('}}','}')
    .replaceAll('{request_id}','test-request')
    .replaceAll('{max_nodes}','120')
    .replaceAll('{max_text_chars}','24000');
}
test('ported native WebView2 snapshot compiles as executable JavaScript',()=>{
  assert.doesNotThrow(()=>new vm.Script(nativeScript()));
});
test('upstream role extensions and bounded exact-guide capture are opt-in',()=>{
  const script=nativeScript();
  assert.match(script,/const RESEARCH_GUIDE_SOURCE = null/);
  for(const role of ['menuitemcheckbox','menuitemradio','spinbutton','treeitem'])
    assert.ok(script.includes('"'+role+'"'),role);
  assert.match(script,/if \(RESEARCH_GUIDE_SOURCE && !activeDialog\)/);
  assert.match(script,/next\.origin!==guide\.origin/);
  assert.match(script,/next\.search \|\| next\.hash/);
  assert.match(script,/reservedCount>=24/);
  assert.match(script,/walk\(anchor,true\)/);
  assert.ok(
    script.indexOf('if (RESEARCH_GUIDE_SOURCE && !activeDialog)') <
      script.indexOf('// On YouTube search results'),
    'Guide lessons must reserve node slots before other scans fill MAX_NODES'
  );
});
test('native Rust only requests guided snapshot from exact user-authored source',()=>{
  const loop=fs.readFileSync(path.join(__dirname,'../src-tauri/src/agent/loop_runner.rs'),'utf8');
  assert.match(loop,/request_guide_lesson_snapshot\(/);
  assert.match(loop,/broad_source_recommendation\(&goal\)/);
  assert.match(rust,/requested_compound_page_entry_url\(goal\)/);
  assert.match(rust,/actual\.origin\(\)!=source\.origin\(\)/);
});
