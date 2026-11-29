"""One bounded LangGraph worker per native debug task; no persistent state or browser access."""
import importlib.metadata
import json
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
if importlib.metadata.version('langgraph')!='1.2.20':raise SystemExit(2)
from schedule import schedule
from tactic import choose_tactic

MAX_REQUEST=32768
MAX_REQUESTS=128

def dispatch(req):
    if not isinstance(req,dict) or set(req)!={'id','op','payload'} or type(req['id']) is not int or not 1<=req['id']<=MAX_REQUESTS:raise ValueError('Invalid request')
    if req['op']=='schedule':result=schedule(req['payload'])
    elif req['op']=='tactic':result=choose_tactic(req['payload'])
    else:raise ValueError('Unknown operation')
    return {'id':req['id'],'result':result}

def main():
    for i in range(MAX_REQUESTS):
        raw=sys.stdin.buffer.readline(MAX_REQUEST+2)
        if not raw:return
        if len(raw)>MAX_REQUEST+1 or not raw.endswith(b'\n'):raise ValueError('Invalid framing')
        req=json.loads(raw)
        if req.get('id')!=i+1:raise ValueError('Out-of-order request')
        out=json.dumps(dispatch(req),separators=(',',':'))
        if len(out)>4095:raise ValueError('Oversized response')
        print(out,flush=True)
if __name__=='__main__':main()
