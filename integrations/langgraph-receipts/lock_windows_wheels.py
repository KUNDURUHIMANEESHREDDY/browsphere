"""Resolve a reviewed local LangGraph version into a Windows wheel hash lock.
No installation, imports of packages being locked, or arbitrary build scripts.
Re-run only as an explicit dependency update, then review the resulting lock.
"""
import importlib.metadata as md
import json
import platform
import sys
import urllib.request
from pathlib import Path
from packaging.requirements import Requirement
from packaging.tags import sys_tags
from packaging.utils import canonicalize_name, parse_wheel_filename

ROOT=Path(__file__).resolve().parent

def closure():
    extras={'langgraph':set()}; pending=['langgraph']; processed={}; versions={}
    while pending:
        name=pending.pop(); requested=extras[name]
        if name in processed and requested==processed[name]:continue
        processed[name]=set(requested)
        dist=md.distribution(name);versions[name]=dist.version
        for text in dist.requires or []:
            req=Requirement(text)
            if req.marker and not any(req.marker.evaluate({'extra':x}) for x in requested|{''}):continue
            if req.url:raise ValueError('Direct dependency URL not allowed')
            key=canonicalize_name(req.name)
            if req.specifier and not req.specifier.contains(md.version(key),prereleases=True):raise ValueError('Unsatisfied dependency: '+key)
            if key not in extras or not req.extras<=extras[key]:
                extras.setdefault(key,set()).update(req.extras);pending.append(key)
    if versions.get('langgraph')!='1.2.20':raise ValueError('Unexpected LangGraph version')
    return versions

def main():
    if sys.platform!='win32' or sys.version_info[:3]!=(3,11,9) or platform.machine().upper()!='AMD64':raise ValueError('Lock targets Windows x64 Python 3.11.9 only')
    ranks={t:i for i,t in enumerate(sys_tags())};entries=[]
    for name,version in sorted(closure().items()):
        with urllib.request.urlopen(f'https://pypi.org/pypi/{name}/{version}/json',timeout=8) as r:
            if r.geturl()!=f'https://pypi.org/pypi/{name}/{version}/json':raise ValueError('Unexpected package metadata redirect')
            data=json.loads(r.read(2_000_001))
        candidates=[]
        for f in data['urls']:
            if f['packagetype']!='bdist_wheel' or f['yanked']:continue
            n,v,_,tags=parse_wheel_filename(f['filename']);compatible=[ranks[t] for t in tags if t in ranks]
            if n!=name or str(v)!=version or not compatible:continue
            if not f['url'].startswith('https://files.pythonhosted.org/') or len(f['digests']['sha256'])!=64:continue
            candidates.append((min(compatible),f['filename'],f))
        if not candidates:raise ValueError('No compatible reviewed wheel: '+name)
        f=min(candidates,key=lambda c:(c[0],c[1]))[2]
        entries.append({'name':name,'version':version,'filename':f['filename'],'sha256':f['digests']['sha256'],'bytes':f['size']})
    result={'platform':'win_amd64','python':'3.11.9','langgraph':'1.2.20','source':'PyPI HTTPS release metadata; artifact download/review still required','wheels':entries}
    manifest=ROOT/'windows-wheel-lock.json';requirements=ROOT/'requirements-win-amd64.lock'
    if manifest.exists() or requirements.exists():raise FileExistsError('Review existing lock before replacing')
    manifest.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');requirements.write_text(''.join(f"{e['name']}=={e['version']} --hash=sha256:{e['sha256']}\n" for e in entries),encoding='utf-8')
    print('Locked',len(entries),'wheel artifacts;',sum(e['bytes'] for e in entries),'compressed bytes')
if __name__=='__main__':main()
