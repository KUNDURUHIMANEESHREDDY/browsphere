'use strict';

// Upstream Playwright WebView2 CDP attach. Never visits a third-party page,
// reads user profiles, or starts a new browser. Restricted to disposable CI.
const assert=require('node:assert/strict');
const {chromium}=require('playwright-core');
const {localCdpEndpoint}=require('./playwright-ci-policy.cjs');
const endpoint=localCdpEndpoint(process.env.LUCIA_CDP_PORT,process.env.GITHUB_ACTIONS);
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
(async()=>{
  const browser=await chromium.connectOverCDP(endpoint,{timeout:20000});
  try {
    let target,ready=false;
    // A CDP target can exist before Tauri's bridge and the home chatbox finish
    // initializing. Poll the actual task surface instead of treating <body> as
    // application readiness; this prevents fresh-profile startup races from
    // being misclassified as Lucia/model failures.
    for(let i=0;i<120;i++){
      target=browser.contexts().flatMap(c=>c.pages())
        .find(p=>p.url().includes('tauri.localhost'));
      if(target){
        ready=await target.evaluate(()=>Boolean(
          window.__TAURI__?.core?.invoke &&
          window.aetherBridge?.startLuciaSpecialistTask &&
          document.getElementById('newTabChatInput')
        )).catch(()=>false);
        if(ready)break;
      }
      await delay(250);
    }
    assert.ok(target,'No real Tauri WebView2 shell observed');
    assert.equal(ready,true,'Native shell did not finish Lucia chatbox initialization');
    console.log('PLAYWRIGHT_NATIVE_SHELL_PASS '+JSON.stringify({
      attached:true,tauri_shell:true,lucia_task_bridge:true,
      adapter:'microsoft/playwright-core'
    }));
  } finally {
    await browser.close(); // Disconnect CDP client, never close the application.
  }
})().catch(error=>{console.error('PLAYWRIGHT_NATIVE_SHELL_FAILED '+error.message);process.exitCode=1;});
