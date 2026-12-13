import {sha} from '../../scripts/common.mjs';
import {need,dbCode} from './config.mjs';
import {connectDatabase,profile,migrationBytes,verifySchema} from './postgres.mjs';
export async function migrateMemory({env=process.env,targetVersion=2}={}){
 need(targetVersion===1||targetVersion===2,'CM_SCHEMA_VERSION');
 const client=await connectDatabase(env,true);let committing=false;
 try{
  const server=await client.query("SELECT current_setting('server_version_num') AS version");need(Number(server.rows[0].version)>=190000&&Number(server.rows[0].version)<200000,'CM_DB_PROFILE');
  await client.query('BEGIN');await client.query('SET LOCAL synchronous_commit=on');await client.query('SELECT pg_advisory_xact_lock(1870147894,1)');
  const exists=await client.query("SELECT to_regnamespace('clickstack_memory') IS NOT NULL AS present");
  let version=exists.rows[0].present?await verifySchema(client):0;need(version<=targetVersion,'CM_SCHEMA_VERSION');const before=version;
  while(version<targetVersion){version++;const bytes=migrationBytes(version);await client.query(bytes.toString('utf8'));await client.query('INSERT INTO clickstack_memory.schema_versions(version,checksum) VALUES($1,$2)',[version,sha(bytes)]);}
  const p=await profile(client);need(await verifySchema(client)===targetVersion,'CM_SCHEMA_VERSION');committing=true;const result=await client.query('COMMIT');if(result.command!=='COMMIT'){committing=false;throw new Error('CM_TRANSACTION_REJECTED');}
  return{ok:true,result:before===version?'ALREADY_MIGRATED':before===0?'MIGRATED':'UPGRADED',schema_version:version,checksum:sha(migrationBytes(version)),server_version_num:p.version,pgvector_version:p.vector_version};
 }catch(error){if(!committing)await client.query('ROLLBACK').catch(()=>{});throw new Error(committing?'CM_MIGRATION_OUTCOME_UNKNOWN':error.message.startsWith('CM_')?error.message:'CM_DB_'+dbCode(error));}
 finally{await client.end().catch(()=>{});}
}
