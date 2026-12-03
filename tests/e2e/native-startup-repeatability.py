import argparse, hashlib, json, os, socket, subprocess, tempfile, time, urllib.request
from pathlib import Path
from test_profile_storage import create_profile, finish_profile
import psutil
from playwright.sync_api import sync_playwright
def wait(fn, limit=30):
    deadline=time.monotonic()+limit
    last=None
    while time.monotonic()<deadline:
        try:
            r=fn()
            if r:return r
        except Exception as e:last=type(e).__name__
        time.sleep(.2)
    raise RuntimeError("readiness deadline; last="+str(last))
def tree(pid):
    try:
        root=psutil.Process(pid); procs=[root]+root.children(recursive=True)
        live=[]
        for p in procs:
            try:live.append((p.name().lower(),p.memory_info().rss))
            except psutil.Error:pass
        return {"rss_mib":round(sum(m for _,m in live)/1048576,2),"webview2_count":sum(n=="msedgewebview2.exe" for n,_ in live)}
    except psutil.Error:return {"rss_mib":0,"webview2_count":0}
def main():
    ap=argparse.ArgumentParser();ap.add_argument("exe");ap.add_argument("report");a=ap.parse_args()
    exe=Path(a.exe).resolve(); report=Path(a.report).resolve()
    sites=["https://go.dev/doc/effective_go","https://www.sqlite.org/foreignkeys.html","https://docs.djangoproject.com/en/5.2/topics/testing/"]
    out={"exe_sha256":hashlib.sha256(exe.read_bytes()).hexdigest(),"trials":[]}
    for url in sites:
        profile=create_profile("browsphere-startup-perf-")
        env=os.environ.copy()
        for key,name in [("APPDATA","Roaming"),("LOCALAPPDATA","Local"),("WEBVIEW2_USER_DATA_FOLDER","WebView2")]:
            folder=profile/name;folder.mkdir();env[key]=str(folder)
        with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
        env.pop("BROWSPHERE_E2E_CDP",None)
        env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"]=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
        env["LUCIA_CDP_PORT"]=str(port)
        endpoint=f"http://127.0.0.1:{port}"
        rec={"site":url,"profile":str(profile),"passed":False}
        with (profile/"native.log").open("wb") as log:
            start=time.monotonic();p=subprocess.Popen([str(exe)],env=env,stdout=log,stderr=subprocess.STDOUT)
            try:
                def targets():
                    if p.poll() is not None:raise RuntimeError("native process exited")
                    with urllib.request.urlopen(endpoint+"/json/list",timeout=1) as f:return any("tauri.localhost" in x.get("url","") for x in json.load(f))
                wait(targets)
                rec["cdp_seconds"]=round(time.monotonic()-start,3)
                with sync_playwright() as pw:
                    b=pw.chromium.connect_over_cdp(endpoint,timeout=10000)
                    page=next(p for c in b.contexts for p in c.pages if "tauri.localhost" in p.url)
                    wait(lambda:page.evaluate("() => !!(window.aetherBridge?.isNative && document.querySelector('.tt-tab'))"))
                    rec["native_shell_seconds"]=round(time.monotonic()-start,3)
                    samples=[]
                    for _ in range(5):
                        samples.append(tree(p.pid));time.sleep(.2)
                    rec["idle_rss_mib_peak"]=max(x["rss_mib"] for x in samples)
                    rec["idle_webview2_count_peak"]=max(x["webview2_count"] for x in samples)
                    if not rec["idle_webview2_count_peak"]:raise RuntimeError("No owned WebView2 descendants")
                    begin=time.monotonic();page.locator("#omnibarInput").fill(url);page.locator("#omnibarInput").press("Enter")
                    host=urllib.parse.urlsplit(url).hostname
                    wait(lambda:page.evaluate("""async (host) => {
                        const s=await window.__TAURI__.core.invoke('capture_live_snapshot');
                        try { return new URL(s.origin).hostname===host && !!s.title && (s.text_excerpt||'').length>50; } catch {return false;}
                    }""",host),40)
                    rec["native_navigation_seconds"]=round(time.monotonic()-begin,3)
                    samples=[]
                    for _ in range(5):samples.append(tree(p.pid));time.sleep(.2)
                    rec["navigation_rss_mib_peak"]=max(x["rss_mib"] for x in samples)
                    page.locator('[data-window-action="close"]').click(timeout=5000,no_wait_after=True)
                    p.wait(timeout=10)
                    rec["exit_code"]=p.returncode
                    rec["passed"]=p.returncode==0
            except Exception as e:rec["error"]=str(e)[:500]
            finally:
                if p.poll() is None:
                    p.terminate()
                    try:p.wait(5)
                    except subprocess.TimeoutExpired:p.kill();p.wait()
                finish_profile(profile)
                out["trials"].append(rec)
                report.write_text(json.dumps(out,indent=2),encoding="utf-8")
                print(json.dumps(rec),flush=True)
    print("STARTUP_PASSES="+str(sum(r["passed"] for r in out["trials"]))+"/"+str(len(sites)),flush=True)
    raise SystemExit(0 if all(r["passed"] for r in out["trials"]) else 1)
if __name__=="__main__":main()
