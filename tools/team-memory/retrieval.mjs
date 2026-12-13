import {canonical,sha} from '../../scripts/common.mjs';
import {need,dbCode} from './config.mjs';
import {inputText,floatVector,ENCODER_VERSION,EMBEDDING_DIMENSIONS} from './ollama.mjs';
export function sourceChunks(checked){
 return checked.records.filter(r=>r.status==='accepted').map(r=>{
  const text=canonical({domain:'clickstack.retrieval-chunk',schema_version:1,project_id:checked.summary.project_id,project_root:checked.summary.project_root,kind:r.kind,record_id:r.record_id,record_sha256:r.content_sha256,record:JSON.parse(r.canonical_record.toString('utf8'))});
  inputText(text);return {...r,text,chunk_sha256:sha(text)};
 });
}
function modelProfile(provider){const p=provider?.profile;need(p&&typeof provider.embed==='function'&&typeof p.model==='string'&&/^[A-Za-z0-9._:/-]{1,192}$/.test(p.model)&&/^[a-f0-9]{64}$/.test(p.model_digest)&&p.dimensions===EMBEDDING_DIMENSIONS&&p.encoder_version===ENCODER_VERSION,'CM_OLLAMA_MODEL_PIN');return {...p};}
const scope=(checked,p)=>[checked.summary.project_id,checked.summary.project_root,p.model_digest,p.encoder_version];
const where='project_id=$1 AND project_root=$2 AND model_digest=$3 AND encoder_version=$4';
function validateRows(rows,chunks,p){
 need(rows.length===chunks.length&&rows.length<=512,'CM_INDEX_INCOMPLETE');const expected=new Map(chunks.map(r=>[r.kind+'\0'+r.record_id,r]));
 for(const row of rows){const key=row.kind+'\0'+row.record_id,r=expected.get(key);
  need(r&&row.record_sha256===r.content_sha256&&row.chunk_sha256===r.chunk_sha256&&row.model_name===p.model&&row.dimensions===p.dimensions,'CM_INDEX_CONFLICT');expected.delete(key);
 }
 need(expected.size===0,'CM_INDEX_INCOMPLETE');
}
async function indexRows(client,checked,chunks,p){const result=await client.query('SELECT kind,record_id,record_sha256,chunk_sha256,model_name,dimensions FROM clickstack_memory.retrieval_embeddings WHERE '+where+' ORDER BY kind,record_id LIMIT 513',scope(checked,p));validateRows(result.rows,chunks,p);return result.rows;}
function failure(error){return error.message?.startsWith('CM_')?error:new Error('CM_DB_'+dbCode(error));}
export async function indexChecked(client,checked,provider){
 const p=modelProfile(provider),chunks=sourceChunks(checked),raw=chunks.length?await provider.embed(chunks.map(r=>r.text)):[];
 need(Array.isArray(raw)&&raw.length===chunks.length,'CM_EMBED_RESPONSE');const vectors=raw.map(floatVector);
 need(vectors.length===chunks.length,'CM_EMBED_RESPONSE');let committing=false,changed=false;
 try{
  await client.query('BEGIN');await client.query('SET LOCAL synchronous_commit=on');
  for(let i=0;i<chunks.length;i++){const r=chunks[i],values=[checked.summary.project_id,checked.summary.project_root,r.kind,r.record_id,r.content_sha256,r.chunk_sha256,p.encoder_version,p.model,p.model_digest,p.dimensions,JSON.stringify(vectors[i])];
   const inserted=await client.query(`INSERT INTO clickstack_memory.retrieval_embeddings(project_id,project_root,kind,record_id,record_sha256,chunk_sha256,encoder_version,model_name,model_digest,dimensions,embedding)
    VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::public.vector) ON CONFLICT DO NOTHING`,values);changed ||= inserted.rowCount>0;
   const identical=await client.query(`SELECT 1 FROM clickstack_memory.retrieval_embeddings WHERE project_id=$1 AND project_root=$2 AND kind=$3 AND record_id=$4 AND record_sha256=$5 AND chunk_sha256=$6 AND encoder_version=$7 AND model_name=$8 AND model_digest=$9 AND dimensions=$10 AND embedding OPERATOR(public.=) $11::public.vector`,values);
   need(identical.rowCount===1,'CM_INDEX_CONFLICT');
  }
  await indexRows(client,checked,chunks,p);committing=true;const result=await client.query('COMMIT');if(result.command!=='COMMIT'){committing=false;throw new Error('CM_TRANSACTION_REJECTED');}
  return {ok:true,result:changed?'INDEXED':'ALREADY_INDEXED',project_id:checked.summary.project_id,project_root:checked.summary.project_root,model:p.model,model_digest:p.model_digest,encoder_version:p.encoder_version,dimensions:p.dimensions,records:chunks.length,authority:'ADVISORY_ONLY',release_authorized:false,mandatory_context_modified:false};
 }catch(error){if(!committing)await client.query('ROLLBACK').catch(()=>{});if(committing){const e=new Error('CM_OUTCOME_UNKNOWN');e.scope={project_id:checked.summary.project_id,project_root:checked.summary.project_root};throw e;}throw failure(error);}
}
export async function searchChecked(client,checked,query,limit,provider){
 inputText(query);need(Number.isInteger(limit)&&limit>=1&&limit<=20,'CM_SEARCH_LIMIT');const p=modelProfile(provider),chunks=sourceChunks(checked);
 // The complete source is checked even when it has no accepted records.
 let vector;if(chunks.length){const vectors=await provider.embed([query]);need(Array.isArray(vectors)&&vectors.length===1,'CM_EMBED_RESPONSE');vector=floatVector(vectors[0]);}
 let begun=false;
 try{
  await client.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY');begun=true;await indexRows(client,checked,chunks,p);
  const result=chunks.length?await client.query('SELECT kind,record_id,record_sha256,chunk_sha256,model_name,dimensions,1-(embedding OPERATOR(public.<=>) $5::public.vector) AS score FROM clickstack_memory.retrieval_embeddings WHERE '+where+' ORDER BY embedding OPERATOR(public.<=>) $5::public.vector,kind,record_id LIMIT $6',[...scope(checked,p),JSON.stringify(vector),limit]):{rows:[]};
  const byKey=new Map(chunks.map(r=>[r.kind+'\0'+r.record_id,r]));
  const records=result.rows.map(row=>{const r=byKey.get(row.kind+'\0'+row.record_id);need(r&&r.content_sha256===row.record_sha256&&r.chunk_sha256===row.chunk_sha256&&row.model_name===p.model&&row.dimensions===p.dimensions&&typeof row.score==='number'&&Number.isFinite(row.score),'CM_INDEX_CONFLICT');return {kind:r.kind,record_id:r.record_id,record_sha256:r.content_sha256,chunk_sha256:r.chunk_sha256,score:row.score,record:JSON.parse(r.canonical_record.toString('utf8'))};});
  const output={ok:true,domain:'clickstack.retrieval-result',schema_version:1,project_id:checked.summary.project_id,project_root:checked.summary.project_root,knowledge_revision:checked.summary.knowledge_revision,model:p.model,model_digest:p.model_digest,encoder_version:p.encoder_version,dimensions:p.dimensions,authority:'ADVISORY_ONLY',release_authorized:false,mandatory_context_modified:false,records};
  need(Buffer.byteLength(canonical(output))<=262144,'CM_SEARCH_OUTPUT_LIMIT');const committed=await client.query('COMMIT');begun=false;need(committed.command==='COMMIT','CM_TRANSACTION_REJECTED');return output;
 }catch(error){if(begun)await client.query('ROLLBACK').catch(()=>{});throw failure(error);}
}
