// Real child-runtime routing/TLS regressions; explicit integration profile only.
import http from 'node:http';
import https from 'node:https';
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFile,spawnSync} from 'node:child_process';
import {promisify} from 'node:util';
import assert from 'node:assert/strict';
import {root} from '../../scripts/common.mjs';
const execute=promisify(execFile);
export async function testOllamaTransport({origin,model,digest,directory,check}){
 let proxyRequests=0;const proxy=http.createServer((req,res)=>{proxyRequests++;res.writeHead(503);res.end();});proxy.on('connect',(_req,socket)=>{proxyRequests++;socket.end('HTTP/1.1 503 Unavailable\r\n\r\n');});
 let secure,files=[];const privateDirectory=fs.mkdtempSync(path.join(directory,'ollama-transport-'));
 await new Promise(resolve=>proxy.listen(0,'127.0.0.1',resolve));
 const proxyURL='http://127.0.0.1:'+proxy.address().port;
 const baseEnv={...process.env,NODE_USE_ENV_PROXY:'1',HTTP_PROXY:proxyURL,HTTPS_PROXY:proxyURL,ALL_PROXY:proxyURL,http_proxy:proxyURL,https_proxy:proxyURL,all_proxy:proxyURL,NO_PROXY:'',no_proxy:'',CLICKSTACK_OLLAMA_MODEL:model,CLICKSTACK_OLLAMA_MODEL_DIGEST:digest};
 async function child(url,extra={}){
  const code=`import {createOllama} from ${JSON.stringify(pathToFileURL(path.join(root,'tools/team-memory/ollama.mjs')).href)};try{const result=await createOllama().status();console.log(JSON.stringify({ok:result.ok}));}catch(e){console.log(JSON.stringify({ok:false,error:e.message}));}`;
  const result=await execute(process.execPath,['--input-type=module','-e',code],{env:{...baseEnv,...extra,CLICKSTACK_OLLAMA_URL:url},timeout:15000,maxBuffer:16384});return JSON.parse(result.stdout);
 }
 try{
  assert.equal((await child(origin)).ok,true);assert.equal(proxyRequests,0);check('child Node ignores enabled ambient HTTP/HTTPS proxy and connects directly');
  const key=path.join(privateDirectory,'key.pem'),cert=path.join(privateDirectory,'cert.pem');files=[key,cert];
  const generated=spawnSync('openssl',['req','-x509','-newkey','rsa:2048','-sha256','-nodes','-days','1','-subj','/CN=localhost','-addext','subjectAltName=DNS:localhost','-keyout',key,'-out',cert],{encoding:'utf8',timeout:30000});assert.equal(generated.status,0,'local provider TLS fixture certificate');
  secure=https.createServer({key:fs.readFileSync(key),cert:fs.readFileSync(cert)},(req,res)=>{res.setHeader('content-type','application/json');res.end(JSON.stringify(req.url==='/api/version'?{version:'0.32.15'}:{models:[{name:model,digest}]}));});
  await new Promise(resolve=>secure.listen(0,'127.0.0.1',resolve));const port=secure.address().port;
  const bypass={NODE_TLS_REJECT_UNAUTHORIZED:'0'};
  assert.equal((await child('https://localhost:'+port,bypass)).error,'CM_OLLAMA_UNAVAILABLE');assert.equal(proxyRequests,0);check('child TLS environment override cannot accept an untrusted provider certificate');
  const trusted={...bypass,NODE_EXTRA_CA_CERTS:cert};
  assert.equal((await child('https://localhost:'+port,trusted)).ok,true);assert.equal(proxyRequests,0);
  assert.equal((await child('https://127.0.0.1:'+port,trusted)).error,'CM_OLLAMA_UNAVAILABLE');assert.equal(proxyRequests,0);check('explicit trusted provider TLS succeeds directly and wrong hostname still fails under ambient TLS override');
 }finally{
  if(secure){secure.closeAllConnections();await new Promise(resolve=>secure.close(resolve));}
  proxy.closeAllConnections();await new Promise(resolve=>proxy.close(resolve));for(const file of files)if(fs.existsSync(file))fs.unlinkSync(file);fs.rmdirSync(privateDirectory);
 }
}
