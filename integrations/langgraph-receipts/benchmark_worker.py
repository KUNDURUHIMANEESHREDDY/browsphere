"""Measure one-shot and task-scoped LangGraph scheduling on identical graph input."""
import json,subprocess,sys,time,statistics,os,threading,queue
from pathlib import Path
ROOT=Path(__file__).resolve().parent
G={'revision':0,'nodes':[{'id':0,'kind':'browser','state':'pending','depends_on':[],'attempts':0,'receipt':None}]}
EXPECTED={'revision':0,'kind':'start','node_id':0,'task_verified':False}

def main():
    env={k:v for k,v in os.environ.items() if k.lower() in {'systemroot','windir','temp','tmp'}}
    env.update(LANGSMITH_TRACING='false',LANGCHAIN_TRACING_V2='false')
    cold=[]
    for _ in range(3):
        start=time.perf_counter();p=subprocess.run([sys.executable,'-I','-B',str(ROOT/'runtime_cli.py')],input=json.dumps(G),text=True,capture_output=True,env=env,timeout=12);elapsed=(time.perf_counter()-start)*1000
        assert p.returncode==0 and json.loads(p.stdout)==EXPECTED;cold.append(elapsed)
    start=time.perf_counter()
    p=subprocess.Popen([sys.executable,'-I','-B',str(ROOT/'worker.py')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,env=env)
    warm=[]
    lines=queue.Queue()
    threading.Thread(target=lambda:[lines.put(line) for line in p.stdout],daemon=True).start()
    try:
        for i in range(1,22):
            tick=start if i==1 else time.perf_counter()
            p.stdin.write(json.dumps({'id':i,'op':'schedule','payload':G})+'\n');p.stdin.flush()
            reply=json.loads(lines.get(timeout=8));assert reply=={'id':i,'result':EXPECTED}
            elapsed=(time.perf_counter()-tick)*1000
            if i==1:first=elapsed
            else:warm.append(elapsed)
        p.stdin.close();assert p.wait(timeout=5)==0
    finally:
        if p.poll() is None:p.kill();p.wait(timeout=5)
    print(json.dumps({'scope':'scheduler IPC only; not browser or model latency','cold_ms':[round(x,2) for x in cold],'cold_median_ms':round(statistics.median(cold),2),'worker_first_ms':round(first,2),'worker_warm_count':len(warm),'worker_warm_median_ms':round(statistics.median(warm),2),'worker_warm_p95_ms':round(sorted(warm)[18],2)},indent=2))
if __name__=='__main__':main()
