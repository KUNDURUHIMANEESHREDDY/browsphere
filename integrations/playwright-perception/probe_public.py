"""Real public-site comparison of vendored Playwright link semantics and native snapshot template.
No model, no WebView2 session, no login, no writes. Perception probe only.
"""
import json,re,time
from pathlib import Path
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright
ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT/'src-tauri/src/agent/dom_extractor.rs'
UPSTREAM=SOURCE.parent/'upstream/playwright_link_semantics.js'

def script():
    raw=SOURCE.read_text(encoding='utf-8')
    template=re.search(r'r#"\(function\(\) \{\{(.*?)\}\}\)\(\);"#',raw,re.S).group(0)[3:-2]
    return template.replace('{request_id}','public-upstream-perception').replace('{max_nodes}','120').replace('{max_text_chars}','24000').replace('{{','{').replace('}}','}').replace('{playwright_accessibility}',UPSTREAM.read_text(encoding='utf-8'))

def main():
    results=[]
    with sync_playwright() as p:
        browser=p.chromium.launch(channel="msedge",headless=True,args=['--disable-background-networking','--disable-sync','--no-first-run'])
        try:
            for url,selector,expected in [
                ('https://docs.python.org/3/search.html?q=list+comprehension','#search-results a[href]','list comprehension'),
                ('https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Array/map','main a[href]','array'),
            ]:
                host=urlsplit(url).hostname
                ctx=browser.new_context(accept_downloads=False,ignore_https_errors=False,service_workers='block')
                phase="navigation"
                try:
                    ctx.route('**/*',lambda r: r.continue_() if r.request.method=='GET' and urlsplit(r.request.url).scheme=='https' and urlsplit(r.request.url).hostname==host else r.abort())
                    page=ctx.new_page();response=page.goto(url,wait_until='domcontentloaded',timeout=25000)
                    if not response or response.status!=200 or urlsplit(page.url).hostname!=host:raise RuntimeError('Unexpected public source response')
                    phase="visible_relevant_link"
                    page.wait_for_function('([selector,word])=>Array.from(document.querySelectorAll(selector)).some(a=>a.checkVisibility?.({checkOpacity:true,checkVisibilityCSS:true})&&(a.innerText||"").toLowerCase().includes(word))',arg=[selector,expected],timeout=16000)
                    # The actual upstream helper; a named link must be observed without
                    # reading any input value or issuing a browser action.
                    phase="upstream_link_semantics"
                    js=UPSTREAM.read_text(encoding='utf-8')
                    probes=page.evaluate('([selector,word])=>{const semantic='+js+';return Array.from(document.querySelectorAll(selector)).filter(a=>(a.innerText||"").toLowerCase().includes(word)).slice(0,12).map(a=>semantic(a)).filter(x=>x&&x.name)}',[selector,expected])
                    if not probes:raise AssertionError('No upstream role/name result')
                    matching=sum(page.get_by_role('link',name=x['name'],exact=True).count()>0 for x in probes)
                    phase="native_snapshot_template"
                    start=time.perf_counter();snap=page.evaluate(script());elapsed=round((time.perf_counter()-start)*1000,1)
                    visible=[n for n in snap['interactive_nodes'] if n['tag']=='a' and n['role']=='link' and not n['is_sensitive'] and expected in n['label'].lower()]
                    if not matching or not visible:raise AssertionError('Native snapshot omitted relevant upstream links')
                    results.append({'host':host,'http':response.status,'upstream_named_links':len(probes),'playwright_role_agreements':matching,'native_relevant_links':len(visible),'snapshot_ms':elapsed,'passed':True})
                except Exception as e:
                    results.append({'host':host,'passed':False,'error_type':type(e).__name__,'phase':phase})
                finally:ctx.close()
        finally:browser.close()
    print(json.dumps({'scope':'real public perception only; no Lucia model or native WebView2 acceptance','results':results,'passed':len(results)==2 and all(r['passed'] for r in results)},indent=2))
    return 0 if len(results)==2 and all(r['passed'] for r in results) else 1
if __name__=='__main__':raise SystemExit(main())
