'use strict';
const fs=require('node:fs'),crypto=require('node:crypto');
const {countConfirmedModelActions}=require('./model-route-contract.cjs');
// Unfamiliar-site acceptance: the REAL home chatbox dispatches the REAL native
// task. Neither the browser action nor the independent verifier is mocked.
// Requires an isolated Browsphere instance with remote debugging enabled.
// LUCIA_TEST_GOAL and LUCIA_EXPECTED_HOSTS configure the task under test.
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const goal=process.env.LUCIA_TEST_GOAL;
if(!goal || goal.length>1300)throw Error('Supply a bounded LUCIA_TEST_GOAL');
function selectedModel(key,fallback){
  const value=process.env[key]||fallback;
  if(!/^[a-z0-9][a-z0-9._:/-]{0,119}$/i.test(value))throw Error('Invalid '+key);
  return value;
}
const actionModel=selectedModel('LUCIA_TEST_ACTION_MODEL','qwen3.5:0.8b');
// All installed Ollama model names share the same native orchestration and
// independently verified action contract. The test must not whitelist brands.
const supervisorModel=selectedModel('LUCIA_TEST_SUPERVISOR_MODEL','lfm3:1.7b');
// Optional isolated diagnostic relay: only a loopback HTTP endpoint may receive
// public-site test observations. Native authorization stays unchanged.
const localOllamaUrl=process.env.LUCIA_TEST_LOCAL_OLLAMA_URL||'http://127.0.0.1:11434';
if(!/^http:\/\/127[.]0[.]0[.]1:[0-9]{2,5}$/.test(localOllamaUrl)) throw Error('Only loopback inference URLs are eligible for native test');
const expected=(process.env.LUCIA_EXPECTED_HOSTS||'').split(',').map(s=>s.trim().toLowerCase()).filter(Boolean);
const expectedSource=process.env.LUCIA_EXPECTED_SOURCE_URL||'';
const requireRecovery=process.env.LUCIA_REQUIRE_RECOVERY==='1';
const port=Number(process.env.LUCIA_CDP_PORT||9696);
const now=()=>new Date().toISOString();
// Only expose public, expected-site paths in diagnostics. Never log query
// strings, credentials, fragments or the user's unrelated browsing URLs.
function expectedPublicPath(value){
  try {
    const parsed=new URL(String(value||''));
    const host=parsed.hostname.toLowerCase();
    if(parsed.protocol!=='https:'||!expected.some(allowed=>host===allowed||host.endsWith('.'+allowed)))return null;
    return parsed.origin+parsed.pathname;
  } catch {return null}
}
async function main(){
 let target;
 for(let i=0;i<100;i++){
   try{
     const pages=await(await fetch('http://127.0.0.1:'+port+'/json',{signal:AbortSignal.timeout(3500)})).json();
     target=pages.find(p=>p.type==='page'&&p.url?.includes('tauri.localhost'));
     if(target)break;
   }catch{}
   await sleep(300);
 }
 if(!target)throw Error('No native app UI exposed over CDP');
 const ws=new WebSocket(target.webSocketDebuggerUrl);
 await new Promise((resolve,reject)=>{ws.onopen=resolve;ws.onerror=reject});
 let seq=0;const pending=new Map();
 ws.onmessage=e=>{
   const d=JSON.parse(e.data),p=pending.get(d.id);
   if(p){pending.delete(d.id);d.error?p.reject(Error(JSON.stringify(d.error))):p.resolve(d.result);}
 };
 async function evaluate(expression){
   const id=++seq;
   const value=await Promise.race([
     new Promise((resolve,reject)=>{pending.set(id,{resolve,reject});
       ws.send(JSON.stringify({id,method:'Runtime.evaluate',
         params:{expression,awaitPromise:true,returnByValue:true,userGesture:true}}));}),
     sleep(17000).then(()=>{if(pending.has(id)){pending.delete(id);throw Error('CDP evaluation timeout');}})
   ]);
   if(value.exceptionDetails)throw Error(JSON.stringify(value.exceptionDetails));
   return value.result?.value;
 }
 let taskTab;
 try{
   let ready=false;
   for(let i=0;i<55;i++){
     ready=await evaluate("Boolean(window.aetherBridge?.startLuciaSpecialistTask&&window.__TAURI__?.core?.invoke&&document.getElementById('newTabChatInput'))").catch(()=>false);
     if(ready)break;await sleep(300);
   }
   if(!ready)throw Error('Native chat input is not ready');
   const bridgeCheck=await evaluate('({bridgeNative:window.aetherBridge?.isNative===true,routeMethod:typeof window.aetherBridge?.routeLuciaIntent,runMethod:typeof window.aetherBridge?.startLuciaSpecialistTask,tauriInjected:Boolean(window.__TAURI__?.core?.invoke),inputDisabled:Boolean(document.getElementById("newTabChatInput")?.disabled)})');
   console.log('NATIVE_BRIDGE_PRECHECK',JSON.stringify(bridgeCheck));
   await evaluate(`(async()=>{
     window.__orchestratorProbe={launches:[],events:[],intents:[],inputEnters:0};
     document.addEventListener('keydown',ev=>{
       if(ev.target?.id==='newTabChatInput'&&ev.key==='Enter')
         window.__orchestratorProbe.inputEnters++;
     },true);
     const classify=window.aetherBridge.routeLuciaIntent;
     if(typeof classify==='function'){
       window.aetherBridge.routeLuciaIntent=async function(...args){
         const recorded={mode:null,failed:false};
         window.__orchestratorProbe.intents.push(recorded);
         try {const result=await classify.apply(this,args);recorded.mode=result?.mode||null;return result;}
         catch(err){recorded.failed=true;throw err;}
       };
     }
     const original=window.aetherBridge.startLuciaSpecialistTask;
     window.aetherBridge.startLuciaSpecialistTask=function(...args){
       const entry={goal:args[0],startOrigin:args[1],tab:args[3],runId:null};window.__orchestratorProbe.launches.push(entry);
       return Promise.resolve(original.apply(this,args)).then(runId=>{entry.runId=runId;return runId},error=>{entry.error=String(error);throw error});
     };
     for(const kind of ['agent:trace','agent:run_error','agent:run_status','agent:verification_report','agent:goal_progress','agent:objective_replan','agent:verification_recovery','agent:fact_dependencies','agent:document_artifact','agent:supervisor','agent:stage','agent:orchestration','agent:observation','agent:activity','agent:run_cancel_requested','agent:action_intelligence'])
       await window.__TAURI__.event.listen(kind,event=>
         window.__orchestratorProbe.events.push({kind,payload:event.payload}));
     const config=await window.__TAURI__.core.invoke('get_router_config');
     config.prefer_local_for_simple=true;config.lucia_cloud_only=false;
     config.ollama_url=${JSON.stringify(localOllamaUrl)};
     config.ollama_model=${JSON.stringify(actionModel)};
     config.planner_model=${JSON.stringify(actionModel)};
     config.supervisor_model=${JSON.stringify(supervisorModel)};
     await window.__TAURI__.core.invoke('update_router_config',{config});
     return true;
   })()`);
   await evaluate(`(()=>{
     const input=document.getElementById('newTabChatInput');
     input.value=${JSON.stringify(goal)};
     input.dispatchEvent(new Event('input',{bubbles:true}));
     input.dispatchEvent(new KeyboardEvent('keydown',
       {key:'Enter',code:'Enter',bubbles:true,cancelable:true}));
     return true;
   })()`);
   // Status probing is read-only. Retry one CDP transport timeout, but NEVER
   // retry mutable evaluate calls: an in-flight task launch may have succeeded.
   async function readProbe(){
     const expression='({launches:window.__orchestratorProbe.launches,events:window.__orchestratorProbe.events.slice(-160),intents:window.__orchestratorProbe.intents,inputEnters:window.__orchestratorProbe.inputEnters})';
     for(let attempt=0;attempt<2;attempt++){
       try{return await evaluate(expression)}
       catch(err){
         if(attempt===1||!String(err).includes('CDP evaluation timeout'))throw err;
         console.warn('CDP_READ_PROBE_RETRY','One read-only transport timeout');
         await sleep(500);
       }
     }
   }
   const started=Date.now();
   let runId=null,finalStatus=null,lastCount=0;
   while(Date.now()-started<280000){
     await sleep(1100);
     const d=await readProbe();
     if(d.launches.length){runId=d.launches[0].runId;taskTab=d.launches[0].tab;}
     const evs=d.events.filter(e=>e.payload?.run_id===runId);
     const traces=evs.filter(e=>e.kind==='agent:trace');
     if(traces.length>lastCount){
       for(const event of traces.slice(lastCount)){
         const e=event.payload;
         console.log('LIVE_ACTION',JSON.stringify({at:now(),action:e.action?.type,outcome:e.outcome,
           decision:e.decision,route:e.model_route,sourcePath:expectedPublicPath(e.active_origin),
           targetPath:expectedPublicPath(e.action?.url)}).slice(0,820));
       }
       lastCount=traces.length;
     }
     const ended=evs.find(e=>e.kind==='agent:run_status'&&
       ['completed','failed','cancelled','stopped','timed_out','unverified','rejected','resource_blocked','halted','max_steps','tab_missing'].includes(e.payload?.status));
     if(ended){finalStatus=ended.payload.status;break;}
     if(!runId&&d.launches.some(l=>l.error)){
       const error=String(d.launches.find(l=>l.error).error).slice(0,350);
       console.log('ADMISSION_DIAGNOSTIC',JSON.stringify({error}));
       throw Error('Native task admission rejected: '+error);
     }
     if(!runId&&Date.now()-started>40000){
       const bridgeAtDeadline=await evaluate('({bridgeNative:window.aetherBridge?.isNative===true,routeMethod:typeof window.aetherBridge?.routeLuciaIntent,tauriInjected:Boolean(window.__TAURI__?.core?.invoke),inputDisabled:Boolean(document.getElementById("newTabChatInput")?.disabled)})').catch(()=>null);
       console.log('ADMISSION_DIAGNOSTIC',JSON.stringify({
         bridgeAtDeadline,launches:d.launches.length,runId,inputEnters:d.inputEnters,
         intents:d.intents,agentEventCount:d.events.length,
         nativeStatuses:d.events.filter(e=>e.kind==='agent:run_status').map(e=>e.payload?.status).slice(-4)
       }));
       throw Error('No native task ID after 40 seconds');
     }
   }
   // The harness deadline is NOT a native Lucia cancellation receipt. Keep
   // it separate from the explicit teardown cancellation in finally.
   if(!finalStatus){
     console.log('NATIVE_ACCEPTANCE_DEADLINE',JSON.stringify({runStarted:Boolean(runId),elapsedMs:Date.now()-started}));
     finalStatus='harness_deadline';
   }
   // Give the independent report channel a bounded chance to arrive after status.
   await sleep(800);
   const final=await evaluate('window.__orchestratorProbe');
   // Explicit public-test diagnostics: inspect the live native task tab
   // before teardown. Report only bounded counts and expected-host paths;
   // never persist page text, labels, node IDs, or private URLs.
   if(process.env.LUCIA_TEST_W1_VERIFIER_DIAGNOSTIC==='1' && taskTab){
     const script=`(async()=>{const s=await window.__TAURI__.core.invoke('capture_tab_snapshot',{tabId:${JSON.stringify(taskTab)}});return {origin:s?.origin,controls:(s?.interactive_nodes||[]).slice(0,128).map(n=>({tag:n.tag,role:n.role,label:n.label,href:n.href,sensitive:n.is_sensitive}))}})()`;
     const snapshot=await evaluate(script).catch(()=>null);
     if(snapshot){
       const m=goal.match(/\bfollow(?: the site| the)? ([A-Za-z -]{3,64}) link\b/i);
       const label=m?.[1]?.trim().toLowerCase()||null;
       const links=(snapshot.controls||[]).filter(n=>n.tag==='a'||n.role==='link');
       const matches=links.filter(n=>{
         const href=expectedPublicPath(n.href);
         if(!href||!label||n.sensitive)return false;
         let slug='';try{slug=decodeURIComponent(new URL(href).pathname.split('/').filter(Boolean).at(-1)||'').toLowerCase()}catch{}
         return n.label?.trim().toLowerCase()===label||slug===label.replaceAll(' ','-');
       });
       console.log('NATIVE_CONTROL_DIAGNOSTIC',JSON.stringify({
         origin:expectedPublicPath(snapshot.origin),controls:(snapshot.controls||[]).length,
         links:links.length,requestedLabelPresent:Boolean(label),matchingLinks:matches.length,
         first24MatchingLinks:matches.filter(n=>snapshot.controls.indexOf(n)<24).length,
         status:finalStatus
       }));
     }else{console.log('NATIVE_CONTROL_DIAGNOSTIC',JSON.stringify({status:'snapshot_unavailable'}));}
   }
   const evs=final.events.filter(e=>e.payload?.run_id===runId);
   const report=evs.filter(e=>e.kind==='agent:verification_report'&&e.payload.report?.status==='evidence_checked').at(-1)?.payload?.report;
   const errors=evs.filter(e=>e.kind==='agent:run_error').map(e=>e.payload.message);
   const cancellationSources=evs.filter(e=>e.kind==='agent:run_cancel_requested').map(e=>e.payload.source);
   const observations=evs.filter(e=>e.kind==='agent:observation').map(e=>({phase:e.payload.phase,status:e.payload.status,changed:e.payload.changed,origin_changed:e.payload.origin_changed})).slice(-10);
   const replanCount=evs.filter(e=>e.kind==='agent:objective_replan').length;
   const supervisorReviews=evs.filter(e=>e.kind==='agent:supervisor'&&e.payload?.status==='reviewing').length;
   const stalledObservations=evs.filter(e=>e.kind==='agent:orchestration'&&e.payload?.stalled===true).length;
   const specialistStages=evs.filter(e=>e.kind==='agent:stage').map(e=>({name:e.payload?.specialist,status:e.payload?.status}));
   const failedActions=evs.filter(e=>e.kind==='agent:trace'&&e.payload?.outcome==='failed').length;
   const deniedActions=evs.filter(e=>e.kind==='agent:trace'&&e.payload?.outcome==='denied').length;
   // Configuring a model is insufficient. Require a confirmed native action
   // trace routed to that EXACT selected Ollama model. Do not count similarly
   // prefixed model identifiers or deterministic native navigation as model work.
   const modelCounts=countConfirmedModelActions(
     evs.filter(e=>e.kind==='agent:trace'),'ollama',actionModel,
     final.launches[0]?.startOrigin);
   const modelActions=modelCounts.chosen,modelProgressActions=modelCounts.progress;
   const observedRequestedLinkClicks=evs.filter(e=>e.kind==='agent:action_intelligence'
     && e.payload?.decision==='requested_link_clicked_from_observed_dom').length;
   const nativeLinkRecoveries=evs.filter(e=>e.kind==='agent:trace'
     && e.payload?.model_route?.includes('named_link:grounded_live_dom_recovery')
     && ['confirmed','ok','success'].includes(e.payload?.outcome)).length;
   const recoveryEvents=evs.filter(e=>e.kind==='agent:verification_recovery');
   const recoveryStages=recoveryEvents.map(e=>e.payload.status);
   const progress=evs.filter(e=>e.kind==='agent:goal_progress').map(e=>e.payload.progress).at(-1);
   const lastFactDependencies=evs.filter(e=>e.kind==='agent:fact_dependencies').map(e=>e.payload).at(-1);
   const factDependencyHistory=evs.filter(e=>e.kind==='agent:fact_dependencies').map(e=>({step:e.payload.step_index,missing:e.payload.missing,ready:e.payload.eligible_for_synthesis}));
   const hosts=[...new Set((report?.findings||[]).map(f=>{try{return new URL(f.url).hostname.toLowerCase().replace(/^www[.]/,'')}catch{return null}}).filter(Boolean))];
   const missingHosts=expected.filter(h=>!hosts.some(observed=>observed===h||observed.endsWith('.'+h)));
   const findings=report?.findings||[];
   // A recovery counts only when intervention follows a problem and the
   // independent evidence report arrives after that intervention.
   // Native wrong-action diagnosis is a first-class failure signal. A
   // different, freshly observed recovery tactic is a valid intervention,
   // but still needs independently checked evidence before it counts.
   const wrongActionDiagnoses=evs.filter(e=>e.kind==='agent:action_intelligence'
     &&e.payload?.decision==='wrong_action_diagnosed');
   const wrongActionAlternatives=evs.filter(e=>e.kind==='agent:action_intelligence'
     &&e.payload?.decision==='wrong_action_alternative_selected'
     &&e.payload?.fresh_observation===true);
   const wrongActionBlocks=evs.filter(e=>e.kind==='agent:action_intelligence'
     &&e.payload?.decision==='wrong_action_repeated_tactic_blocked');
   const problemIndex=evs.findIndex(e=>(e.kind==='agent:trace'&&e.payload?.outcome==='failed')||
     (e.kind==='agent:orchestration'&&e.payload?.stalled===true)||
     (e.kind==='agent:action_intelligence'&&e.payload?.decision==='wrong_action_diagnosed'));
   const interventionIndex=problemIndex<0?-1:evs.findIndex((e,i)=>i>problemIndex&&
     (e.kind==='agent:objective_replan'||(e.kind==='agent:supervisor'&&e.payload?.status==='reviewing')||
       (e.kind==='agent:action_intelligence'&&e.payload?.decision==='wrong_action_alternative_selected'
         &&e.payload?.fresh_observation===true)));
   const evidenceIndex=evs.findLastIndex(e=>e.kind==='agent:verification_report'&&
     e.payload.report?.status==='evidence_checked');
   const recoveryVerified=problemIndex>=0&&interventionIndex>problemIndex&&
     evidenceIndex>interventionIndex&&finalStatus==='completed';
   // A guide's homepage is not proof that the requested deep source was read.
   // Accept the exact user-supplied path or a descendant page of that guide.
   const sourcePathVerified=!expectedSource||findings.some(f=>{
     try{
       const want=new URL(expectedSource),got=new URL(f.url);
       const path=pathname=>pathname.split('/').filter(Boolean).join('/');
       const prefix=path(want.pathname),actual=path(got.pathname);
       return got.origin===want.origin&&(actual===prefix||actual.startsWith(prefix+'/'));
     }catch{return false}
   });
   const requiresFree=goal.split(/[^A-Za-z0-9]+/).some(w=>w.toLowerCase()==='free');
   const paidUpgradeQuote=requiresFree&&findings.some(f=>
     /everything (?:in|from) free(?: forever)?,\s*(?:plus|and)|per user\s*(?:\/|per)\s*month|billed annually|billed yearly/i.test(f.quote||''));
   const paidSummary=requiresFree&&(/everything (?:in|from) free(?: forever)?,\s*(?:plus|and)|per user\s*(?:\/|per)\s*month|paid (?:plan|tier|upgrade)|premium (?:plan|tier)|[$€£₹]\s*[1-9]\d*/i.test(report?.summary||''));
   const missingFreeProof=requiresFree?expected.filter(host=>!findings.some(f=>{
     try{const actual=new URL(f.url).hostname.toLowerCase();return (actual===host||actual.endsWith('.'+host))&&/\bfree\b/i.test(f.quote)}catch{return false}
   })):[];
   const teamLimitNeeded=requiresFree&&/\b(team|members?)\b/i.test(goal);
   const capacityQuote=quote=>{
     const tokens=String(quote||'').toLowerCase().split(/[^a-z0-9]+/).filter(Boolean);
     if(!tokens.includes('free')||/everything (?:in|from) free.*(?:plus|and)|per user\s*(?:\/|per)\s*month/i.test(quote))return false;
     return tokens.some((word,i)=>/^(member|collaborator|user|seat|guest|people|person)/.test(word)&&
       tokens.slice(Math.max(0,i-5),i+6).some(token=>(/^\d+$/.test(token)&&Number(token)>0)||
         ['unlimited','one','two','three','four','five','six','seven','eight','nine','ten','twenty'].includes(token)));
   };
   const missingCapacityProof=teamLimitNeeded?expected.filter(host=>!findings.some(f=>{
     try{const actual=new URL(f.url).hostname.toLowerCase().replace(/^www\./,'');return actual===host&&capacityQuote(f.quote)}catch{return false}
   })):[];
   const incompleteSummary=/need to compare|still need to compare|cannot determine|insufficient evidence|unclear whether|based on the free plan details/i.test(report?.summary||'');
   const requiresReport=/\b(?:write|create|prepare) a (?:research )?report\b/i.test(goal)&&/\b(?:research|sources|citations)\b/i.test(goal);
   const artifact=evs.filter(e=>e.kind==='agent:document_artifact'&&e.payload.status==='readback_verified').at(-1)?.payload?.artifact;
   let artifactReadbackVerified=false;
   if(requiresReport&&artifact){
     try{
       const raw=fs.readFileSync(artifact.path);
       const sha=crypto.createHash('sha256').update(raw).digest('hex');
       const text=raw.toString('utf8');
       artifactReadbackVerified=artifact.readback_verified===true&&artifact.source_count>=2
         &&sha===artifact.sha256&&raw.length===artifact.bytes
         &&findings.every(f=>text.includes(f.url)&&text.includes(
           String(f.quote).replaceAll('<','&lt;').replaceAll('>','&gt;').replace(/\r?\n/g,'\n> ')));
     }catch{};
   }
   // Separate a genuinely completed, source-checked task from the stronger
   // unfamiliar-site gate that additionally requires a grounded model action.
   // A deterministic user-URL bootstrap must never masquerade as model action.
   const verifiedTask=final.launches.length===1&&final.launches[0].goal===goal
     &&Boolean(runId)&&finalStatus==='completed'&&Boolean(report)
     &&findings.length>0&&findings.every(f=>f.url&&f.quote&&f.claim)
     &&!missingHosts.length&&sourcePathVerified
     &&!paidUpgradeQuote&&!paidSummary&&!missingFreeProof.length&&!missingCapacityProof.length&&!incompleteSummary
     &&(!requiresReport||artifactReadbackVerified)
     &&(problemIndex<0||recoveryVerified)&&(!requireRecovery||recoveryVerified);
   // A task that explicitly asks to follow a named on-page link must provide
   // a native pre-click DOM binding and post-click destination receipt. A
   // lucky direct navigation to the same URL cannot satisfy this benchmark.
   const requiresObservedLinkClick=/\bfollow\b[^.!?]*\blink\b/i.test(goal);
   const passed=verifiedTask&&modelProgressActions>0
     &&(!requiresObservedLinkClick||observedRequestedLinkClicks>0);
   console.log('ORCHESTRATOR_RESULT',JSON.stringify({passed,verifiedTask,requiresObservedLinkClick,status:finalStatus,runId,actionModel,modelActions,modelProgressActions,observedRequestedLinkClicks,nativeLinkRecoveries,actions:evs.filter(e=>e.kind==='agent:trace').length,errors,cancellationSources,observations,replans:replanCount,supervisorReviews,stalledObservations,specialistStages,failedActions,deniedActions,recoveryStages,requireRecovery,recoveryVerified,wrongActionDiagnoses:wrongActionDiagnoses.length,wrongActionAlternatives:wrongActionAlternatives.length,wrongActionBlocks:wrongActionBlocks.length,progress,lastFactDependencies,factDependencyHistory:factDependencyHistory.slice(-8),findings:findings.length,hosts,missingHosts,expectedSource,sourcePathVerified,paidUpgradeQuote,paidSummary,missingFreeProof,missingCapacityProof,incompleteSummary,requiresReport,artifactReadbackVerified,summary:report?.summary?.slice(0,500)}));
   if(!passed)throw Error('Native task failed one or more end-to-end criteria');
 }finally{
   try{await evaluate("window.__TAURI__.core.invoke('cancel_agent_run')")}catch{}
   if(taskTab)try{await evaluate('window.browsphereApp.closeTab('+JSON.stringify(taskTab)+')')}catch{}
   ws.close();
 }
}
main().catch(e=>{console.error('ORCHESTRATOR_LIVE_FAIL',e.stack||String(e));process.exitCode=1});
