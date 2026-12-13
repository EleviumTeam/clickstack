import fs from 'node:fs';
import path from 'node:path';
import {sha} from '../../scripts/common.mjs';
import {need} from './config.mjs';
import {inspectProject} from './source.mjs';
import {openMemory} from './postgres.mjs';
import {migrateMemory} from './migrate.mjs';
import {createOllama} from './ollama.mjs';
import {pinnedProjectRun} from '../project-authoring/application.mjs';
export async function runMemory(args,{env=process.env}={}){
 let memory;
 try{
  const[action,...rest]=args;
  if(action==='migrate'&&rest.length===0)return await migrateMemory({env});
  if(action==='ingest-run'&&rest.length===3){let loaded;try{loaded=pinnedProjectRun(rest[0],rest[1]);}catch{throw new Error('CM_RUN_INVALID');}memory=await openMemory(loaded.run.project_id,{env});return await memory.ingestRun(...rest);}
  if(action==='get-change'&&rest.length===2){memory=await openMemory(rest[0],{env});return await memory.getChange(rest[1]);}
  if(action==='model-status'&&rest.length===0)return await createOllama(env).status();
  if(action==='index-revision'&&rest.length===2){memory=await openMemory(rest[0],{env});return await memory.indexRevision(rest[1]);}
  if(action==='search'&&(rest.length===3||rest.length===4)){
   const limit=rest[3]===undefined?5:/^(?:[1-9]|1\d|20)$/.test(rest[3])?Number(rest[3]):NaN;need(Number.isInteger(limit),'CM_SEARCH_LIMIT');
   memory=await openMemory(rest[0],{env});return await memory.searchRevision(rest[1],rest[2],{limit});
  }
  if(action==='status'&&rest.length===1){memory=await openMemory(rest[0],{env});return await memory.status();}
  if(action==='put-revision'&&rest.length===1){const data=inspectProject(rest[0]);memory=await openMemory(data.summary.project_id,{env});return await memory.putRevision(data.bytes);}
  if(action==='get-revision'&&rest.length===3){
   const[pid,hash,destination]=rest,target=path.resolve(destination);need(!fs.existsSync(target),'CM_OUTPUT_EXISTS');
   memory=await openMemory(pid,{env});const checked=await memory.getRevision(hash);
   let fd;try{fd=fs.openSync(target,fs.constants.O_RDWR|fs.constants.O_CREAT|fs.constants.O_EXCL|fs.constants.O_NOFOLLOW,0o600);fs.writeFileSync(fd,checked.bytes);fs.fsyncSync(fd);
    need(fs.fstatSync(fd).size===checked.bytes.length,'CM_EXPORT_OUTCOME_UNKNOWN');
    const observed=Buffer.alloc(checked.bytes.length);let offset=0;while(offset<observed.length){const n=fs.readSync(fd,observed,offset,observed.length-offset,offset);need(n>0,'CM_EXPORT_OUTCOME_UNKNOWN');offset+=n;}
    need(sha(observed)===hash,'CM_EXPORT_OUTCOME_UNKNOWN');
   }catch(error){if(error.code==='EEXIST')throw new Error('CM_OUTPUT_EXISTS');if(error.message.startsWith('CM_'))throw error;throw new Error('CM_EXPORT_OUTCOME_UNKNOWN');}
   finally{if(fd!==undefined)fs.closeSync(fd);}
   return{ok:true,result:'EXPORTED',project_id:pid,project_root:hash,knowledge_revision:checked.summary.knowledge_revision,output:target,authority:'SOURCE_DATA_ONLY',release_authorized:false};
  }
  throw new Error('CM_ARGUMENTS');
 }catch(error){return{ok:false,error:error.message.startsWith('CM_')?error.message:'CM_OPERATION_FAILED',...(error.scope?{scope:error.scope}:{}),...(args[0]==='ingest-run'?{stage:error.localStage??'NOT_COMMITTED',...(error.localReceipt?{local_receipt:error.localReceipt}:{})}:{})};}
 finally{if(memory)await memory.close();}
}
