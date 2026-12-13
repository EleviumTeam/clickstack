import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {root,canonical,sha} from '../scripts/common.mjs';
import {ollamaConfig,createOllama,floatVector,inputText} from '../tools/team-memory/ollama.mjs';
import {sourceChunks} from '../tools/team-memory/retrieval.mjs';
import {inspectSource} from '../tools/team-memory/source.mjs';
const env={CLICKSTACK_OLLAMA_URL:'http://127.0.0.1:11434',CLICKSTACK_OLLAMA_MODEL:'fixture:latest',CLICKSTACK_OLLAMA_MODEL_DIGEST:'a'.repeat(64)};
const vector=()=>[1,...Array(1023).fill(0)];
test('Ollama requires explicit pinned configuration and protects plaintext routes',()=>{
 assert.throws(()=>ollamaConfig({}),/CM_OLLAMA_CONFIG_REQUIRED/);
 for(const value of ['http://example.org','http://10.2.3.4','https://user:pass@example.org','https://example.org/api','https://example.org/?token=x','https://example.org/#x'])assert.throws(()=>ollamaConfig({...env,CLICKSTACK_OLLAMA_URL:value}),/CM_OLLAMA_/);
 assert.equal(ollamaConfig({...env,CLICKSTACK_OLLAMA_URL:'http://10.2.3.4',CLICKSTACK_OLLAMA_ALLOW_PRIVATE_HTTP:'1'}).origin,'http://10.2.3.4');
 assert.equal(ollamaConfig({...env,CLICKSTACK_OLLAMA_URL:'https://example.org'}).origin,'https://example.org');
 assert.throws(()=>ollamaConfig({...env,CLICKSTACK_OLLAMA_MODEL_DIGEST:'mutable-tag'}),/CM_OLLAMA_MODEL_PIN/);
});
test('embedding validation refuses malformed dimensions, zero/nonfinite and float32 overflow',()=>{
 for(const v of [[],[1],Array(1024).fill(0),[NaN,...Array(1023).fill(0)],[1e100,...Array(1023).fill(0)],[1001,...Array(1023).fill(0)],[1e-100,...Array(1023).fill(0)],['1',...Array(1023).fill(0)]])assert.throws(()=>floatVector(v),/CM_EMBED_VECTOR/);
 assert.deepEqual(floatVector(vector()),vector());assert.equal(floatVector([0.1,...Array(1023).fill(0)])[0],Math.fround(0.1));
 for(const text of ['', 'x'.repeat(8193),'\ud800'])assert.throws(()=>inputText(text),/CM_EMBED_INPUT_LIMIT/);
});
test('protocol checks preexisting model on each batch, disables truncation and never calls model management',async()=>{
 const calls=[];const provider=createOllama(env,{request:async(config,route,body)=>{
  calls.push({route,body});assert.ok(['/api/version','/api/tags','/api/embed'].includes(route));
  if(route==='/api/version')return{version:'0.32.15'};
  if(route==='/api/tags')return{models:[{name:config.model,digest:config.digest}]};
  assert.equal(body.truncate,false);assert.equal(body.keep_alive,'0s');assert.ok(body.input.length<=16);return{model:config.model,embeddings:body.input.map(vector)};
 }});
 assert.equal((await provider.embed(Array(17).fill('synthetic input'))).length,17);
 assert.equal(calls.filter(c=>c.route==='/api/embed').length,2);assert.equal(calls.filter(c=>c.route==='/api/tags').length,4);
 const count=calls.length;await assert.rejects(provider.embed(['too long'.repeat(2048)]),/CM_EMBED_INPUT_LIMIT/);assert.equal(calls.length,count);
});
test('changed or missing model and malformed/partial embedding data cannot produce vectors',async()=>{
 for(const mode of ['missing','duplicate','changed','remote','wrong-name','short','zero','after-change']){
  let tags=0;const p=createOllama(env,{request:async(config,route,body)=>{
   if(route==='/api/version')return{version:'0.32.15'};
   if(route==='/api/tags'){tags++;const m={name:config.model,digest:mode==='changed'||mode==='after-change'&&tags>1?'b'.repeat(64):config.digest,...(mode==='remote'?{remote_host:'cloud.example'}:{})};return{models:mode==='missing'?[]:mode==='duplicate'?[m,m]:[m]};}
   return{model:mode==='wrong-name'?'other':config.model,embeddings:mode==='short'?[]:[mode==='zero'?Array(1024).fill(0):vector()]};
  }});await assert.rejects(p.embed(['synthetic']),/CM_(OLLAMA_MODEL_|EMBED_)/,mode);
 }
});
test('complete accepted source chunks bind source and record identity without changing mandatory knowledge',()=>{
 const bytes=fs.readFileSync(path.join(root,'docs/v2/project-source.fixture.json')),checked=inspectSource(bytes,'counter');const before=sha(checked.bytes),knowledge=sha(checked.knowledge),chunks=sourceChunks(checked);
 assert.equal(chunks.length,2);for(const chunk of chunks){const v=JSON.parse(chunk.text);assert.equal(v.project_root,before);assert.equal(v.record_sha256,sha(chunk.canonical_record));assert.equal(chunk.chunk_sha256,sha(chunk.text));assert.equal(v.record.status,'accepted');}
 assert.equal(sha(checked.bytes),before);assert.equal(sha(checked.knowledge),knowledge);
 const c={...checked,records:checked.records.map(r=>({...r}))};c.records[0].status='proposed';assert.equal(sourceChunks(c).length,1);
 const long={...checked,records:checked.records.map(r=>({...r}))};long.records[0].canonical_record=Buffer.from(canonical({id:'oversize',reason:'x'.repeat(8192)}));assert.throws(()=>sourceChunks(long),/CM_EMBED_INPUT_LIMIT/);
});
