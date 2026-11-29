'use strict';
// Opt-in, loopback-only model-verifier diagnostic relay for disposable,
// credential-free, public-website E2E sessions. Not part of Browsphere runtime.
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..', '..');
const port = Number(process.env.LUCIA_DIAGNOSTIC_OLLAMA_PORT || 11546);
if (!Number.isInteger(port) || port < 1024 || port > 65535) throw Error('Invalid diagnostic port');
const logFile = path.join(root, 'logs', 'local-verifier-diagnostic.jsonl');
fs.mkdirSync(path.dirname(logFile), {recursive:true});
function summarize(body, reply) {
  try {
    const request = JSON.parse(body.toString('utf8'));
    const messages = request.messages || [];
    const system = messages.find(m=>m.role==='system')?.content || '';
    if (!String(system).includes('Check whether these source-backed findings answer the user')) return;
    const user = messages.findLast(m=>m.role==='user')?.content || '';
    const input=JSON.parse(user);
    const replyBody=JSON.parse(reply.toString('utf8'));
    const text=replyBody.message?.content || replyBody.response || '';
    let verdict;
    try{verdict=JSON.parse(String(text).match(/\{[\s\S]*\}/)?.[0]||'{}')}catch{verdict={parse_error:true}}
    const findings=(input.findings_untrusted||[]).slice(0,12).map(f=>({
      id:f.id,
      // Public-site E2E only; bounded excerpts from the evidence selector.
      quote_start:String(f.quote||'').slice(0,180),
      claim_start:String(f.claim||'').slice(0,180),
      quote_length:String(f.quote||'').length,
      url_host:(()=>{try{return new URL(f.url).hostname}catch{return 'invalid'}})()
    }));
    const result={
      at:new Date().toISOString(),model:request.model,
      goal:String(input.original_goal||'').slice(0,240),
      findings,verdict:verdict.verdict||null,
      relevant_ids:verdict.relevant_ids||[],
      missing:(verdict.missing||[]).slice?.(0,8)||[],
      parse_error:Boolean(verdict.parse_error)
    };
    fs.appendFileSync(logFile,JSON.stringify(result)+'\n',{encoding:'utf8'});
  }catch(error){
    fs.appendFileSync(logFile,JSON.stringify({at:new Date().toISOString(),parse_error:true,kind:'diagnostic_error'})+'\n');
  }
}
const allowed=new Set(['/api/tags','/api/show','/api/generate','/api/chat','/api/ps','/api/version']);
const server=http.createServer((req,res)=>{
  if (!['127.0.0.1','::ffff:127.0.0.1'].includes(req.socket.remoteAddress)||!allowed.has(req.url)){
    res.writeHead(403);res.end();return;
  }
  const chunks=[];let captured=0;
  const reqHeaders={...req.headers,host:'127.0.0.1:11434'};
  delete reqHeaders.connection;
  const upstream=http.request({hostname:'127.0.0.1',port:11434,method:req.method,path:req.url,headers:reqHeaders},reply=>{
    res.writeHead(reply.statusCode||502,reply.headers);
    const replyChunks=[];let replyCaptured=0;
    reply.on('data',chunk=>{if(replyCaptured<1024*1024){replyChunks.push(chunk);replyCaptured+=chunk.length}});
    reply.on('end',()=>{
      if(req.url==='/api/chat'&&captured<2*1024*1024&&replyCaptured<1024*1024){
        summarize(Buffer.concat(chunks),Buffer.concat(replyChunks));
      }
    });
    reply.pipe(res);
  });
  upstream.on('error',()=>{
    if(!res.headersSent)res.writeHead(502);
    res.end();
  });
  req.on('data',chunk=>{
    if(captured<2*1024*1024){chunks.push(chunk);captured+=chunk.length}
  });
  req.pipe(upstream);
});
server.listen(port,'127.0.0.1',()=>{
  console.log('DIAGNOSTIC_PROXY_READY '+port);
});
