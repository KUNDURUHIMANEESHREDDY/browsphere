const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Exercise the actual injected helper, not a parallel reimplementation.
// Mock anchors only: this is a regression, not a live WebView2 task.
const src = fs.readFileSync(path.join(__dirname,'../src-tauri/src/agent/dom_extractor.rs'),'utf8');
const begin = src.indexOf('  function publicBingResultDestination(el)');
const end = src.indexOf('  function publicNamedResearchLink(el)',begin);
assert.ok(begin>=0 && end>begin);
const code = src.slice(begin,end).replaceAll('{{','{').replaceAll('}}','}');
const resolver = new Function('location','isVisible',code+';return publicBingResultDestination;')(
    {origin:'https://www.bing.com',pathname:'/search'}, el=>el.visible);
const wrap = u=>'https://www.bing.com/ck/a?u=a1'+Buffer.from(u).toString('base64url');
const anchor = (href,overrides={})=>({href,visible:true,matches:()=>true,
    closest:s=>s.includes('li.b_algo')?true:false,hasAttribute:()=>false,...overrides});
const url = 'https://doc.rust-lang.org/book/ch18-03-pattern-syntax.html';
test('retain only canonical observed public destination',()=>{
    assert.equal(resolver(anchor(wrap(url))),url);
});
test('reject unsafe destination shapes without stripping sensitive parameters',()=>{
    for(const bad of ['https://127.0.0.1/','https://user:pass@doc.rust-lang.org/',
      'https://doc.rust-lang.org/?token=secret','https://doc.rust-lang.org/account',
      'https://doc.rust-lang.org/#x','http://doc.rust-lang.org/','https://server.internal/'])
      assert.equal(resolver(anchor(wrap(bad))),null,bad);
});
test('reject duplicate parameters, hidden or non-organic anchors',()=>{
    assert.equal(resolver(anchor(wrap(url)+'&u=a1YWJj')),null);
    assert.equal(resolver(anchor(wrap(url),{visible:false})),null);
    assert.equal(resolver(anchor(wrap(url),{closest:()=>false})),null);
});
