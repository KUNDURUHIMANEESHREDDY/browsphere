'use strict';
// A model tag may contain '/', ':', dots or a provider namespace.
// Only whitespace-delimited orchestrator stage separators may split routes.
function traceRouteMatchesModel(route, provider, model) {
  if (!route || !provider || !model) return false;
  const expected=(String(provider)+':'+String(model)).toLowerCase();
  return String(route).toLowerCase().split(/\s+\/\s+/)
    .some(part=>part===expected || part.startsWith(expected+' '));
}
// The native trace's "ok" is dispatch success, not an observed effect.
const browserActions=new Set(['navigate','click','type_text','press_key','select_option','set_checked','scroll']);
function countConfirmedModelActions(traces,provider,model){
  let chosen=0,progress=0;
  for(const event of traces||[]){
    const p=event?.payload||event||{};
    if(!traceRouteMatchesModel(p.model_route,provider,model)||!browserActions.has(p.action?.type))continue;
    if(!['confirmed','ok'].includes(p.outcome))continue;
    chosen++;
    // URLs in sanitized traces contain only origins: do not infer a
    // navigation from their comparison (same-origin paths are redacted).
    if(p.outcome==='confirmed')progress++;
  }
  return {chosen,progress};
}
module.exports={traceRouteMatchesModel,countConfirmedModelActions};
