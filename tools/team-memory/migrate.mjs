import {sha} from '../../scripts/common.mjs';
import {need,dbCode} from './config.mjs';
import {connectDatabase,profile,migrationBytes,verifySchema} from './postgres.mjs';
export async function migrateMemory({env=process.env}={}){
 const client=await connectDatabase(env,true),bytes=migrationBytes(),checksum=sha(bytes);let committing=false;
 try{
  const server=await client.query("SELECT current_setting('server_version_num') AS version");need(Number(server.rows[0].version)>=190000&&Number(server.rows[0].version)<200000,'CM_DB_PROFILE');
  await client.query('BEGIN');await client.query('SET LOCAL synchronous_commit=on');await client.query('SELECT pg_advisory_xact_lock(1870147894,1)');
  const exists=await client.query("SELECT to_regnamespace('clickstack_memory') IS NOT NULL AS present");
  if(exists.rows[0].present){const rows=await client.query('SELECT version,checksum FROM clickstack_memory.schema_versions ORDER BY version');need(rows.rows.length===1&&rows.rows[0].version===1&&rows.rows[0].checksum===checksum,'CM_SCHEMA_VERSION');}
  else{await client.query(bytes.toString('utf8'));await client.query('INSERT INTO clickstack_memory.schema_versions(version,checksum) VALUES(1,$1)',[checksum]);}
  const p=await profile(client);await verifySchema(client);committing=true;const result=await client.query('COMMIT');if(result.command!=='COMMIT'){committing=false;throw new Error('CM_TRANSACTION_REJECTED');}
  return{ok:true,result:exists.rows[0].present?'ALREADY_MIGRATED':'MIGRATED',schema_version:1,checksum,server_version_num:p.version,pgvector_version:p.vector_version};
 }catch(error){if(!committing)await client.query('ROLLBACK').catch(()=>{});throw new Error(committing?'CM_MIGRATION_OUTCOME_UNKNOWN':error.message.startsWith('CM_')?error.message:'CM_DB_'+dbCode(error));}
 finally{await client.end().catch(()=>{});}
}
