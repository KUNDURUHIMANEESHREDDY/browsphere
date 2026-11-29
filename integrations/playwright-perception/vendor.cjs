'use strict';
// Deterministic extraction of the audited Playwright package's generated JS.
// No downloaded or model-written code is evaluated. Only the pinned bundle's
// string literal is decoded; the resulting helper is embedded as static source.
const fs=require('node:fs'),vm=require('node:vm'),crypto=require('node:crypto'),path=require('node:path');
const packageRoot=process.argv[2];if(!packageRoot)throw Error('Pass the verified playwright-core package directory');
const pkg=JSON.parse(fs.readFileSync(path.join(packageRoot,'package.json'),'utf8'));
if(pkg.name!=='playwright-core'||pkg.version!=='1.65.1')throw Error('Unexpected upstream package');
const bytes=fs.readFileSync(path.join(packageRoot,'lib/coreBundle.js'));
const hash=b=>crypto.createHash('sha256').update(b).digest('hex');
if(hash(bytes)!=='874451b4e7acf90cda4330be42db2259c9e5036c22150f18016f04768434234c')throw Error('Unexpected upstream bundle hash; review before updating');
const bundled=bytes.toString('utf8');const start=bundled.indexOf('    source5 = ')+14;const end=bundled.indexOf("';\n",start)+1;const literal=bundled.slice(start,end);
if(!literal.startsWith("'\\nvar __commonJS")||!literal.endsWith("\\n'"))throw Error('Unexpected bundled source');
const src=vm.runInNewContext(literal,{}, {timeout:1000});
const modules=[...src.matchAll(/^\/\/ packages\/[^\n]+/gm)];
const wanted=['// packages/isomorphic/stringUtils.ts','// packages/isomorphic/cssTokenizer.ts','// packages/injected/src/domUtils.ts','// packages/injected/src/roleUtils.ts'];
const parts=wanted.map(name=>{const i=modules.findIndex(m=>m[0]===name);if(i<0)throw Error('Missing '+name);return src.slice(modules[i].index,modules[i+1]?.index??src.length).trimEnd()+'\n';});
const out=path.resolve(__dirname,'../../src-tauri/src/agent/upstream');fs.mkdirSync(out,{recursive:true});
const wrapper=fs.readFileSync(path.join(__dirname,'link-wrapper.js'),'utf8').trimEnd();
const output='// Upstream Playwright 1.65.1 generated role/DOM utilities (Apache-2.0).\n// See PLAYWRIGHT-LICENSE and PLAYWRIGHT-PROVENANCE.json.\n(() => {\n'+parts.join('\n')+'\n'+wrapper+'\n})()\n';
const make=vm.runInNewContext(output,{}, {timeout:1000});if(typeof make!=='function')throw Error('Invalid upstream wrapper');
const target=path.join(out,'playwright_link_semantics.js');if(fs.existsSync(target)&&fs.readFileSync(target,'utf8')!==output)throw Error('Existing artifact differs; review rather than overwrite');
fs.writeFileSync(target,output);fs.copyFileSync(path.join(packageRoot,'LICENSE'),path.join(out,'PLAYWRIGHT-LICENSE'));
fs.writeFileSync(path.join(out,'PLAYWRIGHT-PROVENANCE.json'),JSON.stringify({version:pkg.version,source:'https://github.com/microsoft/playwright',package:'playwright-core (Python driver distribution)',bundleSha256:hash(bytes),modules:wanted.map((name,i)=>({name,sha256:hash(parts[i])})),vendoredSha256:hash(output),scope:'Read-only link role/name computation; native DOM and policy remain authoritative'},null,2)+'\n');
console.log('Actual upstream generated modules copied:',parts.length,'bytes',Buffer.byteLength(output),'sha256',hash(output));
