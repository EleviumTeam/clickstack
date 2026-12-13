// Explicit real-SQL and local HTTP protocol fixture profile. No real model here.
import http from 'node:http';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import pg from 'pg';
import {createOllama} from '../../tools/team-memory/ollama.mjs';
import {migrateMemory} from '../../tools/team-memory/migrate.mjs';
import {openMemory} from '../../tools/team-memory/postgres.mjs';
import {sha,canonical,root} from '../../scripts/common.mjs';
import {inspectSource} from '../../tools/team-memory/source.mjs';
import {runMemory} from '../../tools/team-memory/cli.mjs';
import {testOllamaTransport} from './ollama-transport.mjs';
export async function runRetrievalProfile(c){
 const {admin,adminEnv,envA,envB,envReader,rawA,rawB,savedA,bytesA,bytesB,memory,check,directory}=c;
 let mode='normal',digest='a'.repeat(64),requests=0,embedCalls=0;
 const fixture=http.createServer(async(req,res)=>{
  requests++;if(mode==='redirect'){res.writeHead(302,{location:'http://127.0.0.1:1/forbidden'});res.end();return;}
  if(mode==='http-error'){res.writeHead(503);res.end('{}');return;}
  if(mode==='malformed'){res.end('{');return;}
  if(mode==='big-length'){res.writeHead(200,{'content-length':'3000000'});res.end();return;}
  if(mode==='big-stream'){res.writeHead(200);res.end('x'.repeat(1048577));return;}
  if(mode==='timeout')return;
  res.setHeader('content-type','application/json');
  if(req.url==='/api/version'){assert.equal(req.method,'GET');res.end(JSON.stringify({version:'0.32.15'}));return;}
  if(req.url==='/api/tags'){res.end(JSON.stringify({models:[{name:'fixture:latest',digest}]}));return;}
  assert.equal(req.url,'/api/embed');assert.equal(req.method,'POST');const body=[];for await(const b of req)body.push(b);const input=JSON.parse(Buffer.concat(body));assert.equal(input.truncate,false);assert.equal(input.keep_alive,'0s');embedCalls++;
  const embeddings=input.input.map(text=>{const values=Array(1024).fill(0);let record;try{record=JSON.parse(text);}catch{}
   const index=mode==='different-vector'?2:record?record.kind==='decision'?0:1:text==='rule'?1:0;values[index]=1;return values;
  });res.end(JSON.stringify({model:'fixture:latest',embeddings}));
 });
 await new Promise((resolve,reject)=>{fixture.once('error',reject);fixture.listen(0,'127.0.0.1',resolve);});
 const ollamaEnv=()=>({CLICKSTACK_OLLAMA_URL:'http://127.0.0.1:'+fixture.address().port,CLICKSTACK_OLLAMA_MODEL:'fixture:latest',CLICKSTACK_OLLAMA_MODEL_DIGEST:digest});
 const provider=()=>createOllama(ollamaEnv());
 try{
  const before=await memory('counter',envA);assert.equal((await before.status()).schema_version,1);const calls=requests;
  await assert.rejects(before.indexRevision(savedA.project_root,{provider:provider()}),/CM_RETRIEVAL_MIGRATION_REQUIRED/);assert.equal(requests,calls);assert.deepEqual((await before.getRevision(savedA.project_root)).bytes,bytesA);
  await admin.query('CREATE TABLE clickstack_memory.retrieval_embeddings(test_collision integer)');await assert.rejects(migrateMemory({env:adminEnv,targetVersion:2}),/CM_DB_42P07/);
  assert.deepEqual((await admin.query('SELECT version FROM clickstack_memory.schema_versions ORDER BY version')).rows,[{version:1}]);await assert.rejects(admin.query("INSERT INTO clickstack_memory.schema_versions VALUES(2,repeat('a',64))"),e=>e.code==='23514');await admin.query('DROP TABLE clickstack_memory.retrieval_embeddings');check('failed v2 migration rolls back version metadata and the v1 CHECK constraint');
  assert.equal((await migrateMemory({env:adminEnv,targetVersion:2})).result,'UPGRADED');assert.equal((await migrateMemory({env:adminEnv,targetVersion:2})).result,'ALREADY_MIGRATED');const a=await memory('counter',envA),b=await memory('other',envB),reader=await memory('counter',envReader);assert.equal((await a.status()).schema_version,2);assert.deepEqual((await a.getRevision(savedA.project_root)).bytes,bytesA);check('explicit v1-to-v2 migration/retry preserves original source bytes and v1 connection behavior');
  const other=await b.putRevision(bytesB),p=provider();
  await assert.rejects(a.searchRevision(savedA.project_root,'reason',{provider:p}),/CM_INDEX_INCOMPLETE/);
  const indexed=await a.indexRevision(savedA.project_root,{provider:p});assert.equal(indexed.result,'INDEXED');assert.equal(indexed.records,2);assert.equal((await a.indexRevision(savedA.project_root,{provider:p})).result,'ALREADY_INDEXED');
  const result=await reader.searchRevision(savedA.project_root,'reason',{provider:p,limit:1});assert.equal(result.records.length,1);assert.equal(result.records[0].kind,'decision');assert.equal(result.authority,'ADVISORY_ONLY');assert.equal(result.mandatory_context_modified,false);assert.equal(result.release_authorized,false);
  assert.equal((await a.searchRevision(savedA.project_root,'rule',{provider:p,limit:1})).records[0].kind,'rule');assert.deepEqual((await a.getRevision(savedA.project_root)).bytes,bytesA);check('real pgvector exact cosine ordering, immutable retry, read-only search and unchanged source/knowledge');
  const previous=requests;await assert.rejects(reader.indexRevision(savedA.project_root,{provider:p}),/CM_WRITE_DENIED/);await assert.rejects(a.indexRevision(other.project_root,{provider:p}),/CM_REVISION_NOT_FOUND/);assert.equal(requests,previous);
  await b.indexRevision(other.project_root,{provider:p});assert.equal((await rawA.query("SELECT count(*)::int AS n FROM clickstack_memory.retrieval_embeddings WHERE project_id='other'")).rows[0].n,0);assert.equal((await rawB.query("SELECT count(*)::int AS n FROM clickstack_memory.retrieval_embeddings WHERE project_id='counter'")).rows[0].n,0);
  await assert.rejects(rawA.query("INSERT INTO clickstack_memory.retrieval_embeddings SELECT 'other',$1,kind,record_id,record_sha256,chunk_sha256,encoder_version,model_name,model_digest,dimensions,embedding FROM clickstack_memory.retrieval_embeddings WHERE project_id='counter' AND project_root=$2 LIMIT 1",[other.project_root,savedA.project_root]),e=>e.code==='42501');
  for(const sql of ['UPDATE clickstack_memory.retrieval_embeddings SET dimensions=dimensions','DELETE FROM clickstack_memory.retrieval_embeddings','TRUNCATE clickstack_memory.retrieval_embeddings'])await assert.rejects(rawA.query(sql),e=>e.code==='42501');check('retrieval SQL RLS/project/root separation and read-only/mutation denials before provider effects');
  mode='different-vector';await assert.rejects(a.indexRevision(savedA.project_root,{provider:p}),/CM_INDEX_CONFLICT/);mode='normal';assert.equal((await a.indexRevision(savedA.project_root,{provider:p})).result,'ALREADY_INDEXED');check('same profile with different float32 payload refuses overwrite and rolls back');
  digest='b'.repeat(64);const separate=provider();await assert.rejects(a.searchRevision(savedA.project_root,'reason',{provider:separate}),/CM_INDEX_INCOMPLETE/);await a.indexRevision(savedA.project_root,{provider:separate});assert.equal((await a.searchRevision(savedA.project_root,'reason',{provider:separate})).model_digest,digest);digest='a'.repeat(64);check('new model digest has a separate immutable namespace and cannot reuse stale vectors');
  digest='f'.repeat(64);const concurrentProvider=provider(),a2=await memory('counter',envA);const concurrent=await Promise.all([a.indexRevision(savedA.project_root,{provider:concurrentProvider}),a2.indexRevision(savedA.project_root,{provider:concurrentProvider})]);assert.deepEqual(concurrent.map(v=>v.result).sort(),['ALREADY_INDEXED','INDEXED']);digest='a'.repeat(64);check('two real connections converge on one complete immutable vector profile');
  for(const vector of [JSON.stringify(Array(1024).fill(0)),'[1]','[NaN,'+Array(1023).fill(0).join(',')+']'])await assert.rejects(rawA.query("INSERT INTO clickstack_memory.retrieval_embeddings SELECT project_id,project_root,kind,record_id,record_sha256,chunk_sha256,encoder_version,model_name,$1,dimensions,$2::public.vector FROM clickstack_memory.retrieval_embeddings WHERE project_id='counter' AND project_root=$3 LIMIT 1",['9'.repeat(64),vector,savedA.project_root]),e=>['23514','22000','22P02'].includes(e.code));check('actual SQL refuses zero-norm, wrong-dimension and nonfinite vectors');
  const source=inspectSource(bytesA,'counter'),decision=source.records.find(r=>r.kind==='decision');
  await admin.query('UPDATE clickstack_memory.retrieval_embeddings SET chunk_sha256=$1 WHERE project_id=$2 AND project_root=$3 AND model_digest=$4 AND record_id=$5',['f'.repeat(64),'counter',savedA.project_root,digest,decision.record_id]);await assert.rejects(a.searchRevision(savedA.project_root,'rule',{provider:p,limit:1}),/CM_INDEX_CONFLICT/);await assert.rejects(a.indexRevision(savedA.project_root,{provider:p}),/CM_INDEX_CONFLICT/);
  await admin.query('DELETE FROM clickstack_memory.retrieval_embeddings WHERE project_id=$1 AND project_root=$2 AND model_digest=$3',['counter',savedA.project_root,digest]);await a.indexRevision(savedA.project_root,{provider:p});check('poisoned metadata outside top-K still fails complete index validation before returning a result');
  digest='c'.repeat(64);const rollbackProvider=provider();await admin.query("CREATE FUNCTION clickstack_memory.test_fail_embedding() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.kind='rule' THEN RAISE EXCEPTION 'injected embedding failure'; END IF; RETURN NEW; END $$");await admin.query('CREATE TRIGGER test_fail_embedding BEFORE INSERT ON clickstack_memory.retrieval_embeddings FOR EACH ROW EXECUTE FUNCTION clickstack_memory.test_fail_embedding()');
  await assert.rejects(a.indexRevision(savedA.project_root,{provider:rollbackProvider}),/CM_DB_P0001/);assert.equal((await admin.query('SELECT count(*)::int AS n FROM clickstack_memory.retrieval_embeddings WHERE model_digest=$1',[digest])).rows[0].n,0);await admin.query('DROP TRIGGER test_fail_embedding ON clickstack_memory.retrieval_embeddings');await admin.query('DROP FUNCTION clickstack_memory.test_fail_embedding()');check('actual partial index transaction failure rolls back every inserted vector');
  digest='d'.repeat(64);const unknownProvider=provider(),unknown=await memory('counter',envA),originalQuery=pg.Client.prototype.query;let injected=false;
  pg.Client.prototype.query=async function(...args){const result=await originalQuery.apply(this,args);if(!injected&&args[0]==='COMMIT'){injected=true;throw Object.assign(new Error('lost synthetic index acknowledgement'),{code:'ECONNRESET'});}return result;};
  try{await assert.rejects(unknown.indexRevision(savedA.project_root,{provider:unknownProvider}),/CM_OUTCOME_UNKNOWN/);}finally{pg.Client.prototype.query=originalQuery;}
  await assert.rejects(unknown.status(),/CM_CONNECTION_CLOSED/);const retry=await memory('counter',envA);assert.equal((await retry.indexRevision(savedA.project_root,{provider:unknownProvider})).result,'ALREADY_INDEXED');assert.equal((await retry.searchRevision(savedA.project_root,'reason',{provider:unknownProvider})).records.length,2);check('lost acknowledgement after actual vector COMMIT stays UNKNOWN and reconciles on a fresh connection');
  digest='e'.repeat(64);for(const errorMode of ['redirect','http-error','malformed','big-length','big-stream']){mode=errorMode;await assert.rejects(a.indexRevision(savedA.project_root,{provider:provider()}),/CM_OLLAMA_/);}mode='normal';assert.equal((await admin.query('SELECT count(*)::int AS n FROM clickstack_memory.retrieval_embeddings WHERE model_digest=$1',[digest])).rows[0].n,0);check('real HTTP redirects/errors/malformed/oversized responses cause no index writes');
  mode='timeout';await assert.rejects(provider().status(),/CM_OLLAMA_TIMEOUT/);mode='normal';check('real HTTP operation is aborted by the unchanged 30-second timeout');
  const cliEnv={...envA,...ollamaEnv()};assert.equal((await runMemory(['model-status'],{env:ollamaEnv()})).authority,'ADVISORY_ONLY');assert.equal((await runMemory(['index-revision','counter',savedA.project_root],{env:cliEnv})).result,'INDEXED');assert.equal((await runMemory(['search','counter',savedA.project_root,'reason','1'],{env:cliEnv})).records.length,1);assert.equal((await runMemory(['search','counter',savedA.project_root,'reason','21'],{env:cliEnv})).error,'CM_SEARCH_LIMIT');check('explicit public CLI indexes/searches one pinned revision without changing source');
  const empty=JSON.parse(bytesA);empty.knowledge.rules=[];empty.knowledge.decisions=[];empty.manifest.knowledge.sha256=sha(canonical(empty.knowledge));const emptySaved=await a.putRevision(Buffer.from(canonical(empty))),beforeEmpty=requests;assert.equal((await a.indexRevision(emptySaved.project_root,{provider:provider()})).records,0);assert.deepEqual((await a.searchRevision(emptySaved.project_root,'reason',{provider:provider()})).records,[]);assert.equal(requests,beforeEmpty);check('explicit empty accepted knowledge returns empty result without a provider request');
  await admin.query('ALTER TABLE clickstack_memory.retrieval_embeddings DISABLE ROW LEVEL SECURITY');await assert.rejects(openMemory('counter',{env:envA}),/CM_SCHEMA_SECURITY/);await admin.query('ALTER TABLE clickstack_memory.retrieval_embeddings ENABLE ROW LEVEL SECURITY');
  await admin.query('GRANT UPDATE ON clickstack_memory.retrieval_embeddings TO cs_memory_reader');await assert.rejects(openMemory('counter',{env:envReader}),/CM_PRIVILEGED_CONNECTION/);await admin.query('REVOKE UPDATE ON clickstack_memory.retrieval_embeddings FROM cs_memory_reader');check('v2 table RLS and forbidden new-table privilege drift are refused');
  await admin.query('CREATE DATABASE clickstack_memory_fresh_v2_test');const freshURL=new URL(adminEnv.CLICKSTACK_MEMORY_ADMIN_URL);freshURL.pathname='/clickstack_memory_fresh_v2_test';const freshEnv={CLICKSTACK_MEMORY_ADMIN_URL:freshURL.href};const fresh=await migrateMemory({env:freshEnv,targetVersion:2});assert.equal(fresh.result,'MIGRATED');assert.equal(fresh.schema_version,2);assert.equal((await migrateMemory({env:freshEnv,targetVersion:2})).result,'ALREADY_MIGRATED');check('fresh dedicated database installs both exact migrations and retries at v2');
  await testOllamaTransport({origin:ollamaEnv().CLICKSTACK_OLLAMA_URL,model:'fixture:latest',digest,directory,check});
  fs.writeFileSync(path.join(directory,'RETRIEVAL.json'),JSON.stringify({status:'PASS_REAL_SQL_AND_HTTP_FIXTURE',real_model:false,requests,embed_calls:embedCalls,mandatory_context_modified:false,source_sha256:sha(bytesA)},null,2)+'\n',{mode:0o600});
 }finally{fixture.closeAllConnections();await new Promise(resolve=>fixture.close(resolve));}
}

// Explicit synthetic real-model profile. Requires preexisting configured Ollama.
// This shares no customer data and creates only its own disposable test database.
export async function runLiveOllamaProfile(c,{provider=createOllama(process.env)}={}){
 const upgraded=await migrateMemory({env:c.adminEnv,targetVersion:2});assert.equal(upgraded.schema_version,2);
 const a=await c.memory('counter',c.envA),reader=await c.memory('counter',c.envReader),original=sha((await a.getRevision(c.savedA.project_root)).bytes);
 const metadata=await provider.status(),indexed=await a.indexRevision(c.savedA.project_root,{provider});assert.equal(indexed.result,'INDEXED');assert.equal(indexed.records,2);
 const result=await reader.searchRevision(c.savedA.project_root,'Why does the project limit the counter value?',{provider,limit:2});assert.equal(result.records.length,2);assert.equal(result.authority,'ADVISORY_ONLY');assert.equal(result.mandatory_context_modified,false);assert.equal(result.release_authorized,false);
 for(const row of result.records){assert.equal(row.record.status,'accepted');assert.ok(Number.isFinite(row.score));}
 assert.equal(sha((await a.getRevision(c.savedA.project_root)).bytes),original);
 const stored=await c.admin.query('SELECT public.vector_dims(embedding) AS dimensions,public.vector_norm(embedding) AS norm FROM clickstack_memory.retrieval_embeddings WHERE project_id=$1 AND project_root=$2 AND model_digest=$3',['counter',c.savedA.project_root,provider.profile.model_digest]);assert.equal(stored.rows.length,2);for(const row of stored.rows){assert.equal(row.dimensions,1024);assert.ok(Number.isFinite(row.norm)&&row.norm>0);}
 const proof={status:'PASS_REAL_OLLAMA_TO_PGVECTOR_SEARCH',model:metadata.model,model_digest:metadata.model_digest,ollama_version:metadata.ollama_version,dimensions:1024,stored_records:2,returned_records:2,source_sha256:original,customer_data_or_chats:false,downloads:0,mandatory_context_modified:false,release_authorized:false};
 fs.writeFileSync(path.join(c.directory,'LIVE-OLLAMA.json'),JSON.stringify(proof,null,2)+'\n',{mode:0o600});console.log(JSON.stringify(proof));c.check('existing configured real Ollama -> dedicated PG19/pgvector -> scoped read-only search with unchanged canonical source');
}
