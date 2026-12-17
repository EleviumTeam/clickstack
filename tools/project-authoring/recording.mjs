// Historical data export always executes the real native verification/commit.
// This does not apply source, mutate Git, or import a serialized PASS/token.
import path from 'node:path';
import {canonical,sha,read} from '../../scripts/common.mjs';
import {parseCanonical} from '../modules/source.mjs';
import {need,callHost} from './common.mjs';
import {pinnedProjectRun,committedCandidate,knownNoLocalCommit} from './application.mjs';
export function verifyRecordingRun(runFile,pin,proposalFile,projectId){
 let phase='NOT_COMMITTED',receipt;
 try{
  const loaded=pinnedProjectRun(runFile,pin),{run,before,storeFile,storePin}=loaded;need(run.project_id===projectId,'PA_CLI_PROJECT_ID');
  if(run.schema_version===2){const committedBefore=callHost(run.host,storeFile,storePin,'read');need(canonical(committedBefore)!==canonical(before),'PA_CLI_LEGACY_NOT_COMMITTED');}
  const raw=read(path.resolve(proposalFile),294913),proposal=parseCanonical(raw.at(-1)===10?raw:Buffer.concat([raw,Buffer.from('\n')]),{maxBytes:294913});
  phase='LOCAL_OUTCOME_UNKNOWN';let committed;
  try{committed=callHost(run.host,storeFile,storePin,'commit',canonical(proposal));}
  catch(error){if(knownNoLocalCommit(error))phase='NOT_COMMITTED';throw error;}
  const candidate=committedCandidate(committed,run,before);receipt=committed.receipt;phase='LOCAL_VERIFIED_MEMORY_PENDING';
  const stored=callHost(run.host,storeFile,storePin,'read');need(canonical(stored)===canonical(candidate),'PA_CLI_STORED_ROOT');
  need(sha(read(loaded.runFile,524288))===pin,'PA_CLI_RUN_PIN');
  const again=pinnedProjectRun(runFile,pin);need(again.storePin===storePin,'PA_CLI_STORE_PIN');
  return{before:Buffer.from(canonical(before)),candidate:Buffer.from(canonical(candidate)),verification:committed.verification,receipt,projectId};
 }catch(error){const failure=new Error(error.message.startsWith('PA_CLI_')?'CM_LOCAL_'+error.message:'CM_LOCAL_OPERATION_FAILED');failure.localStage=phase;if(receipt){failure.localReceipt={mutation_id:receipt.mutation_id,receipt_id:receipt.receipt_id};failure.scope={project_id:projectId,mutation_id:receipt.mutation_id,base_project_root:receipt.previous_root.value,candidate_project_root:receipt.resulting_root.value};}throw failure;}
}
