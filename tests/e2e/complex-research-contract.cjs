'use strict';
// Independent read-only cross-site research acceptance. A model's claim or
// deterministic two-URL source handoff is not autonomous browser completion.
const {traceRouteMatchesModel}=require('./model-route-contract.cjs');
const modelBrowserActions=new Set(['navigate','click','press_key','type_text','select_option','set_checked']);
function exactPage(value,expected) {
  try {
    const got=new URL(value),want=new URL(expected);
    return got.protocol==='https:' && got.hostname===want.hostname
      && got.pathname.replace(/\/$/,'')===want.pathname.replace(/\/$/,'');
  } catch { return false; }
}
function assessComplexResearch(task,model,pythonUrl,jsUrl) {
  const findings=Array.isArray(task?.report?.findings)?task.report.findings:[];
  const forSource=source=>findings.filter(f=>f && exactPage(f.url,source)
    && typeof f.claim==='string' && typeof f.quote==='string' && f.quote.trim().length>18);
  const py=forSource(pythonUrl),js=forSource(jsUrl);
  const actions=Array.isArray(task?.actions)?task.actions:[];
  const selected=actions.filter(a=>modelBrowserActions.has(a?.type)
    && ['ok','confirmed','success'].includes(a?.outcome)
    && traceRouteMatchesModel(a?.modelRoute,'ollama',model));
  const checks={
    completed:task?.status==='completed',
    independentlyVerified:task?.verified===true && task?.report?.status==='evidence_checked'
      && task?.verificationReports===1,
    noApproval:task?.approvalRequired===false,
    correctPythonSource:py.some(f=>/list comprehens/i.test(f.quote)&&/list/i.test(f.claim)&&/creat|produc|result|build/i.test(f.quote)),
    correctJavaScriptSource:js.some(f=>/new array/i.test(f.quote)&&/array/i.test(f.claim)),
    distinctTechnicalFindings:py.some(f=>/condition|filter|if clause|for clause/i.test(f.quote))
      && js.some(f=>/callback|sparse|side.effect|return/i.test(f.quote)),
    genuineMultiStepModelActions:selected.length>=2,
    nativeObservedProgress:Array.isArray(task?.observations)
      && task.observations.some(o=>o.status==='observed' && o.changed===true),
    distinctVerifiedSources:py.length>0 && js.length>0
  };
  return {pass:Object.values(checks).every(Boolean),checks,modelActions:selected.length,
    observedSources:[...new Set([...py.map(x=>x.url),...js.map(x=>x.url)])]};
}
module.exports={assessComplexResearch,exactPage};
