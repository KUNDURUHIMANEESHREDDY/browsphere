"""Download exactly the locked Windows wheel artifacts; never install or execute them."""
import hashlib,json,sys,urllib.request
from pathlib import Path
ROOT=Path(__file__).resolve().parent

def main():
    lock=json.loads((ROOT/'windows-wheel-lock.json').read_text(encoding='utf-8'))
    assert lock['platform']=='win_amd64' and lock['python']=='3.11.9' and lock['langgraph']=='1.2.20'
    out=Path(sys.argv[1]);out.mkdir(parents=True,exist_ok=True)
    assert len(lock['wheels'])<=64 and sum(e['bytes'] for e in lock['wheels'])<=64*1024*1024
    for e in lock['wheels']:
        name=e['filename'];assert Path(name).name==name and name.endswith('.whl')
        target=out/name
        if target.exists():
            assert target.stat().st_size==e['bytes'] and hashlib.sha256(target.read_bytes()).hexdigest()==e['sha256'];continue
        meta=f"https://pypi.org/pypi/{e['name']}/{e['version']}/json"
        with urllib.request.urlopen(meta,timeout=10) as r:
            assert r.geturl()==meta;data=json.loads(r.read(2_000_001))
        matches=[f for f in data['urls'] if f['filename']==name and f['size']==e['bytes'] and f['digests']['sha256']==e['sha256'] and not f['yanked'] and f['packagetype']=='bdist_wheel']
        assert len(matches)==1
        url=matches[0]['url'];assert url.startswith('https://files.pythonhosted.org/')
        with urllib.request.urlopen(url,timeout=15) as r:
            assert r.geturl()==url;blob=r.read(e['bytes']+1)
        assert len(blob)==e['bytes'] and hashlib.sha256(blob).hexdigest()==e['sha256']
        with target.open('xb') as f:f.write(blob)
    print(json.dumps({'verified_wheels':len(lock['wheels']),'verified_bytes':sum(e['bytes'] for e in lock['wheels']),'installed':False}))
if __name__=='__main__':main()
