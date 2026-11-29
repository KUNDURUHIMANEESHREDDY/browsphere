"""Reproduce the restricted native model response schema from the vendored upstream class."""
import argparse,json
from pathlib import Path
from proposal import Proposal

TARGET=Path(__file__).resolve().parents[2]/'src-tauri/src/router/browser_use_click_schema.json'

def schema():
    raw=Proposal.model_json_schema();click=raw['$defs']['ObservedClick'];idx=click['properties']['index']
    integer=next(v for v in idx['anyOf'] if v['type']=='integer')
    integer=dict(integer,description=idx['description'])
    return {'type':raw['type'],'properties':{'click':{'type':click['type'],'properties':{'index':integer},'required':['index'],'additionalProperties':False}},'required':raw['required'],'additionalProperties':raw['additionalProperties']}

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--check',action='store_true');args=parser.parse_args()
    expected=json.dumps(schema(),indent=2)+'\n'
    if args.check:
        if TARGET.read_text(encoding='utf-8')!=expected:raise SystemExit('Upstream schema differs from reviewed native schema')
        print('Upstream-generated schema matches native schema')
    else:
        if TARGET.exists():raise SystemExit('Review existing schema before regeneration')
        TARGET.write_text(expected,encoding='utf-8')
