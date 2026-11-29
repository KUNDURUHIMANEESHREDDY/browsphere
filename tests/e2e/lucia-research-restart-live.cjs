'use strict';
// Real Windows WebView2 cross-site Lucia evaluation. Public sites only; isolated
// profile and no credentials, form submissions, downloads, or external writes.
// Set LUCIA_CDP_PORT, launch the current Browsphere executable separately.
const sleep = ms => new Promise(r => setTimeout(r, ms));
const port = Number(process.env.LUCIA_CDP_PORT || 9391);
const base = 'http://127.0.0.1:' + port;
async function targets() {
  const r=await fetch(base+'/json',{signal:AbortSignal.timeout(5000)});
  if(!r.ok) throw Error('CDP HTTP '+r.status);
  return r.json();
}
async function attach() {
  let page;
  for(let i=0;i<80;i++){
    page=(await targets()).find(x=>x.type==='page' && x.url?.includes('tauri.localhost'));
    if(page)break;
    await sleep(350);
  }
  if(!page)throw Error('Missing native Windows UI WebView2');
  const ws=new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((yes,no)=>{ws.onopen=yes;ws.onerror=no;});
  const pending=new Map();let seq=0;
  ws.onmessage=e=>{const m=JSON.parse(e.data),p=pending.get(m.id);
    if(!p)return;pending.delete(m.id);
    m.error?p.no(Error(JSON.stringify(m.error))):p.yes(m.result||{});
  };
  async function call(method,params={}){
    const id=++seq;
    return Promise.race([
      new Promise((yes,no)=>{pending.set(id,{yes,no});ws.send(JSON.stringify({id,method,params}));}),
      sleep(12000).then(()=>{if(pending.has(id)){pending.delete(id);throw Error('CDP timeout '+method);}})
    ]);
  }
  async function evalJs(js) {
    const r=await call('Runtime.evaluate',{expression:js,returnByValue:true,awaitPromise:true,userGesture:true});
    if(r.exceptionDetails)throw Error('JS exception '+JSON.stringify(r.exceptionDetails).slice(0,350));
    return r.result?.value;
  }
  await call('Runtime.enable');
  for(let i=0;i<90;i++) {
    if(await evalJs('Boolean(window.aetherBridge?.isNative && window.browsphereApp?.newTab && window.browsphereApp?.createTaskTab)').catch(()=>false))return {evalJs,close:()=>ws.close()};
    await sleep(300);
  }
  throw Error('Native browser shell never initialized');
}
function hostname(url){try{return new URL(url).hostname}catch{return ''}}
const result=[];
function record(name,success,details){
  result.push({name,success:!!success,details});
  console.log((success?'PASS ':'FAIL ')+name+' '+JSON.stringify(details).slice(0,700));
}
async function main(){
  const {evalJs,close}=await attach();
  try{
    const modelStatus=await fetch('http://127.0.0.1:11434/api/tags',{signal:AbortSignal.timeout(3000)})
      .then(r=>r.json()).catch(()=>({models:[]}));
    const localModel=process.env.LUCIA_TEST_LOCAL_MODEL?.trim() || 'qwen2.5:3b-instruct';
    const hasQwen=(modelStatus.models||[]).some(m=>(m.name||m.model)===localModel);
    const visionModel=process.env.LUCIA_TEST_VISION_MODEL?.trim() || '';
    const cloudEndpoint=process.env.LUCIA_TEST_CLOUD_ENDPOINT?.trim();
    const cloudModel=process.env.LUCIA_TEST_CLOUD_MODEL?.trim();
    if (Boolean(cloudEndpoint)!==Boolean(cloudModel)) throw Error('Cloud testing requires both endpoint and model');
    const useCloud=Boolean(cloudEndpoint && cloudModel);
    console.log('MODEL_ROUTE',useCloud ? 'cloud:'+new URL(cloudEndpoint).hostname :
      (hasQwen ? 'local:'+localModel : 'local:unavailable'));
    const overrides=useCloud ? {
      prefer_local_for_simple:false,lucia_cloud_only:true,
      litellm_url:cloudEndpoint,litellm_model:cloudModel,domain_overrides:{}
    } : {
      prefer_local_for_simple:true,lucia_cloud_only:false,
      ollama_url:'http://127.0.0.1:11434',ollama_model:localModel,vision_model:visionModel,domain_overrides:{}
    };
    await evalJs("(async()=>{const c=await window.__TAURI__.core.invoke('get_router_config');Object.assign(c,"+
      JSON.stringify(overrides)+");await window.__TAURI__.core.invoke('update_router_config',{config:c});window.__crossSiteEvents=[];for(const name of ['agent:trace','agent:run_status','agent:run_error','agent:verification_report','agent:approval_required','agent:stage','agent:vision','agent:prerequisite','agent:supervisor','agent:orchestration','agent:workflow_graph','agent:research_checkpoint','agent:plan'])await window.__TAURI__.event.listen(name,e=>window.__crossSiteEvents.push({kind:name,payload:e.payload}));return true})()");
    // The test listener captures the exact WebView snapshot at the native
    // checkpoint event, BEFORE the next source stage changes tabs/pages.
    // Page content remains transient in the test renderer; only the source
    // address is written to the disposable test fixture.
    if(process.env.LUCIA_RESEARCH_MODE==='prepare'){
      await evalJs("(async()=>{window.__researchCheckpointNativeCapture=null;await window.__TAURI__.event.listen('agent:research_checkpoint',async e=>{if(e.payload?.status==='saved_after_native_stage_gate'){try{const tabId=window.__researchCheckpointTaskTabId;if(!tabId)throw Error('Missing Lucia tab');const p=await window.__TAURI__.core.invoke('capture_tab_snapshot',{tabId});window.__researchCheckpointNativeCapture={observed:p.origin,title:p.title,excerpt:p.text_excerpt};}catch(error){window.__researchCheckpointNativeCapture={error:'task_snapshot_unavailable'};}}});return true})()");
    }
    async function nativeState(){
      // A newly created WebView2 may not have a loaded native snapshot yet.
      // Treat absence as pending, never as a verified page or a JS exception.
      return evalJs("(async()=>{const s=await window.__TAURI__.core.invoke('capture_live_snapshot');return {observed:s?.origin||null,title:(s?.title||'').slice(0,110),controls:s?.interactive_nodes?.length||0,visible:window.browsphereApp.activeTab()?.url,omnibar:document.getElementById('omnibarInput')?.value}})()");
    }
    async function runTask(goal,initial='browsphere://start',timeoutSeconds=60,stopOnCheckpoint=false){
      const config=await evalJs("(async()=>{const c=await window.__TAURI__.core.invoke('get_router_config');return {local:c.prefer_local_for_simple,cloudOnly:c.lucia_cloud_only,localModel:c.ollama_model,cloudModel:c.litellm_model}})()");
      console.log('ROUTER_BEFORE_TASK',JSON.stringify({goal:goal.slice(0,80),config}));
      const taskTabId=await evalJs('window.browsphereApp.createTaskTab('+JSON.stringify(initial)+')');
      if(!/^tab-lucia-[a-z0-9-]+$/i.test(String(taskTabId||'')))throw Error('Lucia test task tab was not created');
      await evalJs('window.__researchCheckpointTaskTabId='+JSON.stringify(taskTabId));
      const id=await evalJs('window.aetherBridge.startLuciaSpecialistTask('+JSON.stringify(goal)+','+JSON.stringify(initial)+",'Cross-site test',"+JSON.stringify(taskTabId)+')');
      if(!/^[a-f0-9-]{36}$/i.test(String(id||''))) throw Error('No task ID');
      let events=[], end=null, approvalRequired=false,lastLogged=0,checkpoint=null,checkpointGraph=null,checkpointObserved=null;
      for(let i=0;i<timeoutSeconds;i++){
        await sleep(1000);
        events=(await evalJs('window.__crossSiteEvents.slice(-400)'))||[];
        const mine=events.filter(e=>e.payload?.run_id===id);
        for(const e of mine.slice(lastLogged)){console.log("LIVE_EVENT",JSON.stringify({kind:e.kind,status:e.payload?.status,action:e.payload?.action?.type,route:e.payload?.model_route,outcome:e.payload?.outcome,message:e.payload?.message,reason:e.payload?.reason,phase:e.payload?.phase}).slice(0,350));}lastLogged=mine.length;
        if(stopOnCheckpoint){
          const found=mine.find(e=>e.kind==='agent:research_checkpoint'&&e.payload?.status==='saved_after_native_stage_gate');
          if(found){
            checkpoint=found.payload;
            checkpointGraph=mine.filter(e=>e.kind==='agent:workflow_graph').at(-1)?.payload?.graph||null;
            const captured=await evalJs("window.__researchCheckpointNativeCapture").catch(()=>null);
            checkpointObserved=captured?.observed ? {
              observed:captured.observed,title:captured.title,
              // Cryptographic value for the test oracle; no raw page text logged.
              contentDigest:(()=>{
                const crypto=require('node:crypto'),h=crypto.createHash('sha256');
                for(const value of [captured.observed,captured.title,captured.excerpt]){
                  const b=Buffer.from(String(value??''),'utf8'),n=Buffer.alloc(8);
                  n.writeBigUInt64BE(BigInt(b.length));h.update(n);h.update(b);
                }
                return h.digest('hex');
              })()
            } : await nativeState().catch(()=>null);
            await evalJs("window.__TAURI__.core.invoke('cancel_agent_run')");
            break;
          }
        }
        if(mine.some(e=>e.kind==='agent:approval_required')){
          approvalRequired=true;
          await evalJs("window.__TAURI__.core.invoke('cancel_agent_run')");
          break;
        }
        end=mine.find(e=>e.kind==='agent:run_status');
        if(end)break;
      }
      if(!end && !approvalRequired)await evalJs("window.__TAURI__.core.invoke('cancel_agent_run')");
      const mine=events.filter(e=>e.payload?.run_id===id);
      return {id,taskTabId,checkpoint,checkpointGraph,checkpointObserved,checkpointResumable:mine.filter(e=>e.kind==='agent:workflow_graph').at(-1)?.payload?.checkpoint_resumable===true,status:approvalRequired?'approval':(end?.payload?.status||'timeout'),
        approvalRequired, actions:mine.filter(e=>e.kind==='agent:trace')
        .map(e=>({type:e.payload?.action?.type,
          nodeId:e.payload?.action?.node_id,
          outcome:e.payload?.outcome,
          decision:e.payload?.decision,
          modelRoute:e.payload?.model_route})),
        errors:mine.filter(e=>e.kind==='agent:run_error').map(e=>String(e.payload?.message||'').slice(0,150)),
        vision:mine.filter(e=>e.kind==='agent:vision').map(e=>e.payload?.status),prerequisites:mine.filter(e=>e.kind==='agent:prerequisite').map(e=>({phase:e.payload?.phase,specialist:e.payload?.specialist,dialog:e.payload?.active_dialog})),
        graph:mine.filter(e=>e.kind==="agent:workflow_graph").at(-1)?.payload?.graph,report:mine.find(e=>e.kind==='agent:verification_report')?.payload?.report,verified:mine.some(e=>e.kind==='agent:verification_report' && e.payload?.report?.status==='evidence_checked')};
    }
    const fs=require('node:fs'),path=require('node:path');
    if(!process.env.LOCALAPPDATA.includes('browsphere-research-resume-'))throw Error('Isolated profile required');
    const checkpointFixture=path.join(process.env.LOCALAPPDATA,'checkpoint-live-test.json');
    async function openPage(url){
      await evalJs('window.browsphereApp.newTab('+JSON.stringify(url)+')');
      for(let i=0;i<40;i++){
        const p=await nativeState().catch(()=>null);
        if(p?.controls&&p.observed&&hostname(p.observed)===hostname(url))return p;
        await sleep(400);
      }
      throw Error('Native destination unavailable');
    }
    const SOURCE_URL='https://docs.python.org/3/tutorial/datastructures.html';
    const GOAL='Visit the official websites of Python and Mozilla. Compare how their public documentation explains sequence and array operations.';
    const mode=process.env.LUCIA_RESEARCH_MODE;
    const selectedModel='ollama:'+(process.env.LUCIA_TEST_LOCAL_MODEL?.trim()||'qwen3.5:0.8b');
    const modelAction=a=>a && ['navigate','click','scroll','type_text','press_key','select_option'].includes(a.type)
      && ['ok','confirmed','success'].includes((a.outcome||'').toLowerCase())
      && /\bollama:(?:qwen3[.]5:0[.]8b|lfm3:1[.]7b)\b/i.test(String(a.modelRoute||''));
    if(mode==='prepare'){
      const before=await openPage(SOURCE_URL);
      console.log('RESEARCH_PREP_NATIVE_START',JSON.stringify(before));
      const task=await runTask(GOAL,before.observed,140,true);
      const actionCount=task.actions.filter(modelAction).length;
      const saved=task.checkpoint?.next_stage===1
        && task.checkpointGraph?.nodes?.[0]?.receipt==='stage_gate';
      const source=task.checkpointObserved?.observed||'';
      const safeSource=(()=>{
        try{const u=new URL(source);return u.protocol==='https:'&&
          !u.search&&!u.hash&&!u.username&&!u.password&&
          (u.hostname==='www.python.org'||u.hostname==='docs.python.org');}
        catch{return false;}
      })();
      const pass=Boolean(saved && actionCount>=1 && safeSource && !task.approvalRequired);
      if(pass) fs.writeFileSync(checkpointFixture,JSON.stringify({
        id:task.id,goal:GOAL,source:task.checkpointObserved?.observed||SOURCE_URL
      }));
      console.log('RESEARCH_RESTART_PREP',JSON.stringify({
        pass,saved,modelActionCount:actionCount,taskTabId:task.taskTabId,checkpoint:task.checkpoint,checkpointObserved:task.checkpointObserved,
        graph:task.checkpointGraph,errors:task.errors,status:task.status,
        actions:task.actions.slice(0,16)
      }));
      if(!pass)process.exitCode=1;
      return;
    }
    if(mode==='restart'){
      if(!fs.existsSync(checkpointFixture))throw Error('No successful model-driven native acquisition checkpoint fixture');
      const c=JSON.parse(fs.readFileSync(checkpointFixture,'utf8'));
      const crypto=require('node:crypto'),cp=require('node:child_process');
      const db=path.join(process.env.LOCALAPPDATA,'BrowsphereAI','workflow-checkpoints.sqlite3');
      const safePython=[
        'import sqlite3,json,sys',
        'p=sys.argv[1].replace(chr(92),chr(47))',
        'db=sqlite3.connect("file:"+p+"?mode=ro",uri=True)',
        'row=db.execute("select proof_json from research_stage_receipts where run_id=?", (sys.argv[2],)).fetchone()',
        'assert row,"research checkpoint not found"',
        'print(json.loads(row[0])["page_hash"])'
      ].join(';');
      const expected=cp.execFileSync('python',['-c',safePython,db,c.id],{encoding:'utf8'}).trim();
      function digestFields(parts){
        const h=crypto.createHash('sha256');
        for(const value of parts){
          const b=Buffer.from(String(value??''),'utf8');
          const n=Buffer.alloc(8);n.writeBigUInt64BE(BigInt(b.length));
          h.update(n);h.update(b);
        }
        return h.digest('hex');
      }
      // Search a fixed allowlist of public read-only Python sources. Never
      // persist source text, and never infer an unobserved checkpoint match.
      const candidates=[c.source];
      let before=null;
      for(const candidate of candidates){
        try{
          await openPage(candidate);
          for(let i=0;i<12;i++){
            const live=await evalJs("window.__TAURI__.core.invoke('capture_live_snapshot')");
            if(live?.origin && live?.title && live?.text_excerpt &&
              digestFields([live.origin,live.title,live.text_excerpt])===expected){
              before={observed:live.origin,title:live.title};break;
            }
            await sleep(350);
          }
          console.log('RESEARCH_SOURCE_HASH_PROBE',JSON.stringify({candidate,match:Boolean(before)}));
          if(before)break;
        }catch(error){
          console.log('RESEARCH_SOURCE_HASH_PROBE',JSON.stringify({candidate,match:false,blocked:true}));
        }
      }
      if(!before){
        // A normal active tab is not Lucia's dedicated task WebView. Its
        // mismatch is diagnostic only; native load_research still validates
        // the real task-tab snapshot and must independently fail closed.
        before=await openPage(c.source);
        console.log('RESEARCH_PRECHECK_MISMATCH',{source:c.source,reason:'normal_tab_unmatched'});
      }
      console.log('RESEARCH_RESUME_NATIVE_START',JSON.stringify(before));
      const resumed=await runTask('resume research '+c.id+' '+c.goal,before.observed,105,false);
      const last=resumed.graph?.nodes||[];
      const resumedStage=last[0]?.state==='completed' && last[0]?.receipt==='stage_gate'
        && last.length>=4 && last[1]?.attempts>=1;
      const modelActions=resumed.actions.filter(modelAction);
      const resumedProgress=Boolean(resumedStage && modelActions.length>=1
        && resumed.status==='completed' && resumed.verified && !resumed.approvalRequired);
      const findings=Array.isArray(resumed.report?.findings)?resumed.report.findings:[];
      const sourceChecks=[];
      // Independent WebView2-only oracle; never trust the model's claimed
      // citation URL or quote alone. Reopen its public source and check a
      // contiguous exact passage against a newly captured native page.
      for(const item of findings.slice(0,8)){
        let address,domain;
        try{
          address=new URL(item.url);domain=address.hostname.toLowerCase();
          if(address.protocol!=='https:'||address.search||address.hash||address.username||
            address.password||!['python.org','mozilla.org'].some(h=>
              domain===h||domain.endsWith('.'+h)))continue;
        }catch{continue;}
        let matching=false,nativeReadback=false;
        try{
          await openPage(address.href);
          const fresh=await evalJs("window.__TAURI__.core.invoke('capture_live_snapshot')");
          nativeReadback=Boolean(fresh?.origin===address.href);
          const original=(item.quote||'').replace(/\s+/g,' ').trim().toLowerCase();
          const visible=(fresh?.text_excerpt||'').replace(/\s+/g,' ').trim().toLowerCase();
          matching=nativeReadback&&original.length>=30&&visible.includes(original);
        }catch{}
        sourceChecks.push({source:address.origin,document:address.pathname,
          contiguousQuoteObserved:matching,nativeReadback});
      }
      const confirmedPython=sourceChecks.some(x=>
        (x.source==='https://www.python.org'||x.source==='https://docs.python.org')
        &&x.contiguousQuoteObserved);
      const confirmedMozilla=sourceChecks.some(x=>
        (x.source==='https://www.mozilla.org'||x.source==='https://developer.mozilla.org')
        &&x.contiguousQuoteObserved);
      const twoSourceFactsPass=confirmedPython&&confirmedMozilla;
      console.log('RESEARCH_MULTISOURCE_INDEPENDENT',JSON.stringify({
        pass:twoSourceFactsPass,confirmedPython,confirmedMozilla,
        reportStatus:resumed.report?.status||null,findings:findings.length,
        sourceChecks
      }));
      console.log('RESEARCH_RESTART_RESUME',JSON.stringify({
        pass:resumedProgress,firstStageRestored:resumedStage,modelActionCount:modelActions.length,
        status:resumed.status,verified:resumed.verified,graph:resumed.graph,errors:resumed.errors,
        actions:resumed.actions.slice(0,16)
      }));
      const wrong=await openPage('https://example.org/');
      const negative=await runTask('resume research '+c.id+' '+c.goal,wrong.observed,20,false);
      const rejected=negative.status!=='completed' && !negative.verified &&
        negative.actions.length===0 && (!negative.graph || negative.graph?.nodes?.[0]?.state!=='completed');
      console.log('RESEARCH_RESTART_NEGATIVE',JSON.stringify({
        pass:rejected,status:negative.status,errors:negative.errors,actions:negative.actions.length
      }));
      if(!resumedProgress || !rejected || !twoSourceFactsPass)process.exitCode=1;
      return;
    }
    throw Error('LUCIA_RESEARCH_MODE must be prepare or restart');
  }finally{close();}
}
main().catch(e=>{console.error('CHECKPOINT_LIVE_FATAL',String(e.stack||e));process.exitCode=2;});
