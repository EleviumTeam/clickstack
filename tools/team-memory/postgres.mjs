import path from 'node:path';
import {root,read,sha,canonical} from '../../scripts/common.mjs';
import {need,dbCode,clientConfig,projectId,rootId} from './config.mjs';
import {inspectSource} from './source.mjs';
import {createOllama} from './ollama.mjs';
import {indexChecked,searchChecked} from './retrieval.mjs';
import {verifyRecordingRun} from '../project-authoring/recording.mjs';
import {makeChange,parseChange,bindChange,insertChange,selectChange,equalChange} from './changes.mjs';
export const migrationBytes=(version=1)=>{need([1,2,3].includes(version),'CM_SCHEMA_VERSION');return read(path.join(root,['','tools/team-memory/migrations/001-revisions.sql','tools/team-memory/migrations/002-embeddings.sql','tools/team-memory/migrations/003-changes.sql'][version]),65536);};
export async function connectDatabase(env,admin=false){
 const {default:pg}=await import('pg');const client=new pg.Client(clientConfig(env,admin));
 client.on('error',()=>{});
 try{await client.connect();return client;}catch(error){await client.end().catch(()=>{});throw new Error('CM_DB_'+dbCode(error));}
}
export async function profile(client){
 const r=await client.query("SELECT current_setting('server_version_num') AS version,current_setting('fsync') AS fsync,current_setting('full_page_writes') AS full_page_writes,(SELECT extversion FROM pg_catalog.pg_extension WHERE extname='vector') AS vector_version,(SELECT n.nspname FROM pg_catalog.pg_extension e JOIN pg_catalog.pg_namespace n ON n.oid=e.extnamespace WHERE e.extname='vector') AS vector_schema");
 const p=r.rows[0];need(Number(p.version)>=190000&&Number(p.version)<200000&&p.vector_version==='1.0.0'&&p.vector_schema==='public'&&p.fsync==='on'&&p.full_page_writes==='on','CM_DB_PROFILE');return p;
}
async function unsafeMembership(client,principal){
 const r=await client.query(`SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_roles r WHERE pg_catalog.pg_has_role($1::name,r.oid,'MEMBER') AND
  (r.rolsuper OR r.rolbypassrls OR r.rolcreaterole OR r.rolcreatedb OR r.rolreplication OR left(r.rolname::text,3)='pg_' OR r.oid IN
   (SELECT nspowner FROM pg_catalog.pg_namespace WHERE nspname='clickstack_memory' UNION SELECT relowner FROM pg_catalog.pg_class WHERE relnamespace='clickstack_memory'::regnamespace UNION SELECT datdba FROM pg_catalog.pg_database WHERE datname=current_database()))) AS unsafe`,[principal]);
 return r.rows[0].unsafe;
}
export async function verifySchema(client){
 const v=await client.query('SELECT version,checksum FROM clickstack_memory.schema_versions ORDER BY version');need([1,2,3].includes(v.rows.length)&&v.rows.every((r,i)=>r.version===i+1&&r.checksum===sha(migrationBytes(i+1))),'CM_SCHEMA_VERSION');const version=v.rows.length;
 const role=await client.query("SELECT rolcanlogin,rolsuper,rolbypassrls,rolcreaterole,rolcreatedb,rolreplication FROM pg_catalog.pg_roles WHERE rolname='clickstack_memory_client'");need(role.rows.length===1&&Object.values(role.rows[0]).every(v=>v===false),'CM_SCHEMA_SECURITY');
 need(!await unsafeMembership(client,'clickstack_memory_client'),'CM_SCHEMA_SECURITY');
 const names=['revisions','knowledge_records',...(version>=2?['retrieval_embeddings']:[]),...(version===3?['verified_changes']:[])];
 const tables=await client.query("SELECT relname,relrowsecurity,relforcerowsecurity FROM pg_catalog.pg_class WHERE relnamespace='clickstack_memory'::regnamespace AND relname=ANY($1::text[])",[names]);need(tables.rows.length===names.length&&tables.rows.every(r=>r.relrowsecurity&&r.relforcerowsecurity),'CM_SCHEMA_SECURITY');
 const policies=await client.query("SELECT c.relname,p.polname,p.polcmd,p.polpermissive,p.polroles=ARRAY[0::oid] AS public_roles,pg_get_expr(p.polqual,p.polrelid) AS using_expr,pg_get_expr(p.polwithcheck,p.polrelid) AS check_expr FROM pg_catalog.pg_policy p JOIN pg_catalog.pg_class c ON c.oid=p.polrelid WHERE c.relnamespace='clickstack_memory'::regnamespace ORDER BY p.polname");
 need(policies.rows.length===names.length*2&&policies.rows.every(p=>{
  const read=p.polname==='revision_read'&&p.relname==='revisions'||p.polname==='knowledge_read'&&p.relname==='knowledge_records'||version>=2&&p.polname==='embedding_read'&&p.relname==='retrieval_embeddings'||version===3&&p.polname==='change_read'&&p.relname==='verified_changes';
  const write=p.polname==='revision_write'&&p.relname==='revisions'||p.polname==='knowledge_write'&&p.relname==='knowledge_records'||version>=2&&p.polname==='embedding_write'&&p.relname==='retrieval_embeddings'||version===3&&p.polname==='change_write'&&p.relname==='verified_changes';
  return p.polpermissive&&p.public_roles&&(read&&p.polcmd==='r'&&p.using_expr==='clickstack_memory.project_access(project_id, false)'&&p.check_expr===null||write&&p.polcmd==='a'&&p.check_expr==='clickstack_memory.project_access(project_id, true)'&&p.using_expr===null);
 }),'CM_SCHEMA_SECURITY');
 const fn=await client.query("SELECT prosecdef,proconfig,prosrc,provolatile,proretset,prorettype=(SELECT oid FROM pg_catalog.pg_type WHERE typname='bool' AND typnamespace='pg_catalog'::regnamespace) AS boolean_return,prolang=(SELECT oid FROM pg_catalog.pg_language WHERE lanname='sql') AS sql_language,NOT EXISTS(SELECT 1 FROM aclexplode(coalesce(proacl,acldefault('f',proowner))) a WHERE a.grantee=0 AND a.privilege_type='EXECUTE') AS private_execute,proowner=(SELECT nspowner FROM pg_catalog.pg_namespace WHERE nspname='clickstack_memory') AS owned FROM pg_catalog.pg_proc WHERE oid='clickstack_memory.project_access(text,boolean)'::regprocedure");const expected=migrationBytes().toString('utf8').match(/CREATE FUNCTION clickstack_memory\.project_access[\s\S]*?AS \$\$([\s\S]*?)\$\$;/)?.[1];
 const normalize=s=>s?.trim().replace(/\s+/g,' ');
 need(fn.rows.length===1&&fn.rows[0].prosecdef&&fn.rows[0].owned&&fn.rows[0].provolatile==='s'&&!fn.rows[0].proretset&&fn.rows[0].boolean_return&&fn.rows[0].sql_language&&fn.rows[0].private_execute&&canonical(fn.rows[0].proconfig)===canonical(['search_path=pg_catalog'])&&expected&&normalize(fn.rows[0].prosrc)===normalize(expected),'CM_SCHEMA_SECURITY');
 return version;
}
const namesForPrivileges=version=>[...(version>=2?['retrieval_embeddings']:[]),...(version===3?['verified_changes']:[])];
async function capabilities(client,pid){
 const p=await profile(client),version=await verifySchema(client);
 const identity=await client.query('SELECT SESSION_USER::text AS principal');
 need(!await unsafeMembership(client,identity.rows[0].principal),'CM_PRIVILEGED_CONNECTION');
 const privileges=await client.query("SELECT has_schema_privilege(SESSION_USER,'clickstack_memory','CREATE') OR has_table_privilege(SESSION_USER,'clickstack_memory.revisions','UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER') OR has_table_privilege(SESSION_USER,'clickstack_memory.knowledge_records','UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER') OR has_table_privilege(SESSION_USER,'clickstack_memory.project_memberships','SELECT,INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER') OR has_table_privilege(SESSION_USER,'clickstack_memory.schema_versions','INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER') AS unsafe");need(!privileges.rows[0].unsafe,'CM_PRIVILEGED_CONNECTION');
 for(const table of namesForPrivileges(version)){const extra=await client.query("SELECT has_table_privilege(SESSION_USER,$1,'UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER') AS unsafe",['clickstack_memory.'+table]);need(!extra.rows[0].unsafe,'CM_PRIVILEGED_CONNECTION');}
 const access=await client.query('SELECT clickstack_memory.project_access($1,false) AS read,clickstack_memory.project_access($1,true) AS write',[pid]);need(access.rows[0].read,'CM_PROJECT_DENIED');return{server_version_num:p.version,pgvector_version:p.vector_version,schema_version:version,can_read:true,can_write:access.rows[0].write};
}
const boundedRecords=`WITH bounds AS (SELECT count(*) AS n,coalesce(sum(octet_length(canonical_record)),0) AS bytes FROM clickstack_memory.knowledge_records WHERE project_id=$1 AND project_root=$2)
 SELECT bounds.n::text AS record_count,bounds.bytes::text AS record_bytes,k.kind,k.record_id,k.status,k.canonical_record,k.content_sha256 FROM bounds
 LEFT JOIN LATERAL (SELECT kind,record_id,status,canonical_record,content_sha256 FROM clickstack_memory.knowledge_records
 WHERE project_id=$1 AND project_root=$2 AND bounds.n<=512 AND bounds.bytes<=1048576 ORDER BY kind,record_id LIMIT 513) k ON true`;
async function records(client,pid,revision){
 const r=await client.query(boundedRecords,[pid,revision]);need(r.rows.length>0&&BigInt(r.rows[0].record_count)<=512n&&BigInt(r.rows[0].record_bytes)<=1048576n,'CM_RECORD_LIMIT');
 const result=r.rows.filter(r=>r.kind!==null);need(BigInt(result.length)===BigInt(r.rows[0].record_count),'CM_RECORD_LIMIT');return result;
}
function equalRecords(actual,expected){
 need(actual.length===expected.length,'CM_DERIVED_DATA_MISMATCH');
 for(let i=0;i<actual.length;i++){const a=actual[i],e=expected[i];need(a.kind===e.kind&&a.record_id===e.record_id&&a.status===e.status&&a.content_sha256===e.content_sha256&&Buffer.isBuffer(a.canonical_record)&&a.canonical_record.equals(e.canonical_record),'CM_DERIVED_DATA_MISMATCH');}
}
function equalRevision(row,checked){need(row&&Buffer.isBuffer(row.canonical_source)&&row.canonical_source.equals(checked.bytes)&&Buffer.isBuffer(row.canonical_knowledge)&&row.canonical_knowledge.equals(checked.knowledge)&&row.knowledge_revision===checked.summary.knowledge_revision&&canonical(row.native_summary)===canonical(checked.summary),'CM_REVISION_CONFLICT');}
async function revision(client,pid,hash){const r=await client.query('SELECT canonical_source,canonical_knowledge,knowledge_revision,native_summary FROM clickstack_memory.revisions WHERE project_id=$1 AND project_root=$2 AND octet_length(canonical_source)<=4194304 AND octet_length(canonical_knowledge)<=1048576 LIMIT 1',[pid,hash]);return r.rows[0];}
async function checkedRevision(client,pid,hash){
 const row=await revision(client,pid,hash);need(row,'CM_REVISION_NOT_FOUND');const checked=inspectSource(row.canonical_source,pid);need(checked.summary.project_root===hash,'CM_SOURCE_IDENTITY');equalRevision(row,checked);equalRecords(await records(client,pid,hash),checked.records);return checked;
}
async function persistRevision(client,pid,checked){
 const hash=checked.summary.project_root;
   let changed=(await client.query('INSERT INTO clickstack_memory.revisions(project_id,project_root,canonical_source,knowledge_revision,canonical_knowledge,native_summary) VALUES($1,$2,$3,$4,$5,$6::jsonb) ON CONFLICT DO NOTHING',[pid,hash,checked.bytes,checked.summary.knowledge_revision,checked.knowledge,canonical(checked.summary)])).rowCount>0;
   equalRevision(await revision(client,pid,hash),checked);
   if(checked.records.length){const batch=checked.records.map(r=>({kind:r.kind,record_id:r.record_id,status:r.status,canonical_b64:r.canonical_record.toString('base64'),content_sha256:r.content_sha256}));
    const inserted=await client.query(`INSERT INTO clickstack_memory.knowledge_records(project_id,project_root,kind,record_id,status,canonical_record,content_sha256)
     SELECT $1,$2,x.kind,x.record_id,x.status,decode(x.canonical_b64,'base64'),x.content_sha256 FROM jsonb_to_recordset($3::jsonb) AS x(kind text,record_id text,status text,canonical_b64 text,content_sha256 text) ON CONFLICT DO NOTHING`,[pid,hash,JSON.stringify(batch)]);changed ||= inserted.rowCount>0;
   }
   equalRecords(await records(client,pid,hash),checked.records);
 return changed;
}
class Memory {
 #client;#project;#busy=false;#closed=false;#access;#ollamaEnv;
 constructor(client,pid,access,env){this.#client=client;this.#project=pid;this.#access=access;this.#ollamaEnv=Object.fromEntries(['CLICKSTACK_OLLAMA_URL','CLICKSTACK_OLLAMA_MODEL','CLICKSTACK_OLLAMA_MODEL_DIGEST','CLICKSTACK_OLLAMA_ALLOW_PRIVATE_HTTP'].map(k=>[k,env[k]]));}
 async #operation(fn){need(!this.#closed,'CM_CONNECTION_CLOSED');need(!this.#busy,'CM_CLIENT_BUSY');this.#busy=true;try{return await fn();}finally{this.#busy=false;}}
 async status(){return this.#operation(async()=>({ok:true,project_id:this.#project,authority:'SOURCE_DATA_ONLY',...this.#access}));}
 async putRevision(input){return this.#operation(async()=>{
  need(this.#access.can_write,'CM_WRITE_DENIED');const checked=inspectSource(input,this.#project),hash=checked.summary.project_root;let committing=false;
  try{
   await this.#client.query('BEGIN');await this.#client.query('SET LOCAL synchronous_commit=on');
   const changed=await persistRevision(this.#client,this.#project,checked);
   committing=true;const committed=await this.#client.query('COMMIT');if(committed.command!=='COMMIT'){committing=false;throw new Error('CM_TRANSACTION_REJECTED');}
   return{ok:true,result:changed?'STORED':'ALREADY_STORED',project_id:this.#project,project_root:hash,knowledge_revision:checked.summary.knowledge_revision,records:checked.records.length,authority:'SOURCE_DATA_ONLY',release_authorized:false};
  }catch(error){if(!committing)await this.#client.query('ROLLBACK').catch(()=>{});
   if(committing){this.#closed=true;await this.#client.end().catch(()=>{});}
   const failure=new Error(committing?'CM_OUTCOME_UNKNOWN':error.message.startsWith('CM_')?error.message:'CM_DB_'+dbCode(error));failure.scope={project_id:this.#project,project_root:hash};throw failure;
  }
 });}
 async getRevision(hash){rootId(hash);return this.#operation(()=>checkedRevision(this.#client,this.#project,hash));}
 async indexRevision(hash,{provider}={}){rootId(hash);return this.#operation(async()=>{
  need(this.#access.schema_version>=2,'CM_RETRIEVAL_MIGRATION_REQUIRED');need(this.#access.can_write,'CM_WRITE_DENIED');
  const checked=await checkedRevision(this.#client,this.#project,hash);
  try{return await indexChecked(this.#client,checked,provider??createOllama(this.#ollamaEnv));}
  catch(error){if(error.message==='CM_OUTCOME_UNKNOWN'){this.#closed=true;await this.#client.end().catch(()=>{});}throw error;}
 });}
 async searchRevision(hash,query,{provider,limit=5}={}){rootId(hash);return this.#operation(async()=>{
  need(this.#access.schema_version>=2,'CM_RETRIEVAL_MIGRATION_REQUIRED');const checked=await checkedRevision(this.#client,this.#project,hash);
  return searchChecked(this.#client,checked,query,limit,provider??createOllama(this.#ollamaEnv));
 });}
 async ingestRun(runFile,pin,proposalFile){return this.#operation(async()=>{
  let local,checked,committing=false,begun=false;
  try{
   need(this.#access.schema_version===3,'CM_AUDIT_MIGRATION_REQUIRED');need(this.#access.can_write,'CM_WRITE_DENIED');
   local=verifyRecordingRun(runFile,pin,proposalFile,this.#project);checked=makeChange(local);
   await this.#client.query('BEGIN');begun=true;await this.#client.query('SET LOCAL synchronous_commit=on');
   let changed=await persistRevision(this.#client,this.#project,checked.base);changed=(await persistRevision(this.#client,this.#project,checked.candidate))||changed;changed=(await insertChange(this.#client,checked))||changed;
   committing=true;const result=await this.#client.query('COMMIT');if(result.command!=='COMMIT'){committing=false;throw new Error('CM_TRANSACTION_REJECTED');}begun=false;
   return{ok:true,result:changed?'RECORDED':'ALREADY_RECORDED',stage:'RECORDED',project_id:this.#project,mutation_id:checked.value.mutation_id,receipt_id:checked.value.receipt_id,base_project_root:checked.value.base_project_root,candidate_project_root:checked.value.candidate_project_root,payload_sha256:checked.sha256,authority:'RECORDED_VERIFICATION_AUDIT_ONLY',release_authorized:false,git_application:'UNASSERTED'};
  }catch(error){
   if(begun&&!committing)await this.#client.query('ROLLBACK').catch(()=>{});
   if(committing){this.#closed=true;await this.#client.end().catch(()=>{});}
   const failure=new Error(committing?'CM_OUTCOME_UNKNOWN':error.message.startsWith('CM_')?error.message:'CM_DB_'+dbCode(error));
   failure.localStage=committing?'LOCAL_VERIFIED_MEMORY_UNKNOWN':error.localStage??(local?'LOCAL_VERIFIED_MEMORY_PENDING':'NOT_COMMITTED');
   if(local){failure.scope={project_id:this.#project,mutation_id:local.receipt.mutation_id,base_project_root:sha(local.before),candidate_project_root:sha(local.candidate)};failure.localReceipt={mutation_id:local.receipt.mutation_id,receipt_id:local.receipt.receipt_id};}
   else{if(error.localReceipt)failure.localReceipt=error.localReceipt;if(error.scope)failure.scope=error.scope;}
   throw failure;
  }
 });}
 async getChange(mutation){rootId(mutation);return this.#operation(async()=>{
  need(this.#access.schema_version===3,'CM_AUDIT_MIGRATION_REQUIRED');const row=await selectChange(this.#client,this.#project,mutation);need(row,'CM_CHANGE_NOT_FOUND');
  const value=parseChange(row.canonical_payload,this.#project,mutation),checked={value,bytes:row.canonical_payload,sha256:sha(row.canonical_payload)};equalChange(row,checked);
  const base=await checkedRevision(this.#client,this.#project,value.base_project_root),candidate=await checkedRevision(this.#client,this.#project,value.candidate_project_root);bindChange(value,base,candidate);
  return{ok:true,authority:'RECORDED_VERIFICATION_AUDIT_ONLY',release_authorized:false,payload_sha256:checked.sha256,change:value};
 });}
 async close(){if(this.#closed)return;need(!this.#busy,'CM_CLIENT_BUSY');this.#closed=true;await this.#client.end().catch(()=>{});}
}
export async function openMemory(pid,{env=process.env}={}){
 projectId(pid);const client=await connectDatabase(env);
 try{return new Memory(client,pid,await capabilities(client,pid),env);}catch(error){await client.end().catch(()=>{});if(error.message.startsWith('CM_'))throw error;throw new Error('CM_DB_'+dbCode(error));}
}
