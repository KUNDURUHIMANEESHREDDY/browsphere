"""Generate bounded upstream no-thinking decision envelope; native actions remain host-defined."""
import argparse,json
from pathlib import Path
from pydantic import create_model
from upstream_models import ActionModel
from upstream_agent_output import AgentOutput
TARGET=Path(__file__).resolve().parents[2]/'src-tauri/src/router/browser_use_step_schema.json'
def schema():
    action=create_model('NativeProposal',__base__=ActionModel,propose_browser_action=(dict,...))
    upstream=AgentOutput.type_with_custom_actions_no_thinking(action).model_json_schema()
    fields={}
    for name in ('evaluation_previous_goal','memory','next_goal'):
        assert any(x.get('type')=='string' for x in upstream['properties'][name]['anyOf'])
        fields[name]={'type':'string','maxLength':180}
    assert upstream['properties']['action']['type']=='array'
    fields['action']={'type':'array','minItems':1,'maxItems':1,'items':{'type':'object','properties':{'propose_browser_action':{}},'required':['propose_browser_action'],'additionalProperties':False}}
    return {'type':'object','properties':fields,'required':upstream['required'],'additionalProperties':False}
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');a=p.parse_args();raw=json.dumps(schema(),indent=2)+'\n'
    if a.check:assert TARGET.read_text(encoding='utf-8')==raw;print('Upstream decision envelope reproduced')
    else:
        if TARGET.exists():raise FileExistsError(TARGET)
        TARGET.write_text(raw,encoding='utf-8');print('Generated upstream decision envelope')
