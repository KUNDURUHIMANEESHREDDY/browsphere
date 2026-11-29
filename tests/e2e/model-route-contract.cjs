'use strict';
// A model tag may contain '/', ':', dots or a provider namespace.
// Only whitespace-delimited orchestrator stage separators may split routes.
function traceRouteMatchesModel(route, provider, model) {
  if (!route || !provider || !model) return false;
  const expected=(String(provider)+':'+String(model)).toLowerCase();
  return String(route).toLowerCase().split(/\s+\/\s+/)
    .some(part=>part===expected || part.startsWith(expected+' '));
}
// Pure acceptance accounting; a successful response from the model is not
// proof that its action changed the observed browser state. A model completion,
// scroll, or self-navigation cannot satisfy the autonomous-action gate.
function countConfirmedModelActions(traces,provider,model,startOrigin){
  let chosen=0,progress=0,previous=String(startOrigin||'browsphere://start');
  for(const event of traces||[]){
    const p=event?.payload||event||{},type=p.action?.type;
    const confirmed=['confirmed','ok','success'].includes(p.outcome);
    if(confirmed&&traceRouteMatchesModel(p.model_route,provider,model)){
      chosen++;
      const newUrl=type==='navigate'&&p.active_origin&&String(p.active_origin)!==previous;
      const interaction=['click','type_text','press_key','select_option','set_checked'].includes(type);
      if(newUrl||interaction)progress++;
    }
    if(p.active_origin)previous=String(p.active_origin);
  }
  return {chosen,progress};
}
module.exports={traceRouteMatchesModel,countConfirmedModelActions};
