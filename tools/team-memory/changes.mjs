import {canonical,sha} from '../../scripts/common.mjs';
import {parseCanonical,exact} from '../modules/source.mjs';
import {need,rootId,projectId} from './config.mjs';
import {inspectSource} from './source.mjs';
const fields=['domain','schema_version','project_id','mutation_id','receipt_id','base_project_root','candidate_project_root','knowledge_revision','preparation_id','proof_level','verification','authority','release_authorized','git_application'];
const verificationFields=['domain','schema_version','authority','release_authorized','status','preparation_id','base_project_root','candidate_project_root','knowledge_revision','module_verification','rule_check'];
// Data-only identity reconstruction mirrors mutation/project.rs::receipt.
// Matching hashes cannot reconstruct its opaque ProjectVerification token.
function nativeIdentities(value){
 const expected_root={kind:'HASH',value:value.base_project_root},candidate_root={kind:'HASH',value:value.candidate_project_root},verification=value.verification,encoded=canonical(verification);
 need(value.base_project_root!==value.candidate_project_root&&Buffer.byteLength(encoded)<=262144,'CM_CHANGE_VERIFICATION');
 const mutation_id=sha(canonical({domain:'clickstack.project-mutation.intent',schema_version:2,expected_root,candidate_root,verification_sha256:sha(encoded)}));
 const checks=['project.source','project.knowledge','project.evidence','project.scenarios','project.rules','object.persisted'].map(id=>({id,result:'PASS'}));
 const receipt={candidate_root,checker_version:'clickproject-authoring-v2',checks,domain:'clickstack.project-mutation.receipt',expected_root,mutation_id,proof_level:'PROJECT_VERIFIED_CANDIDATE_COMMIT',schema_version:2,verification};
 need(value.mutation_id===mutation_id&&value.receipt_id===sha(canonical(receipt)),'CM_CHANGE_OPERATION_IDENTITY');
}
export function parseChange(bytes,pid,mutation){
 try{
  need(Buffer.isBuffer(bytes)&&bytes.length>0&&bytes.length<=294912,'CM_CHANGE_LIMIT');
  const value=parseCanonical(Buffer.concat([bytes,Buffer.from('\n')]),{maxBytes:294913,maxDepth:128});exact(value,fields);projectId(pid);rootId(mutation);
  need(value.domain==='clickstack.verified-change'&&value.schema_version===1&&value.authority==='RECORDED_VERIFICATION_AUDIT_ONLY'&&value.release_authorized===false&&value.git_application==='UNASSERTED'&&value.proof_level==='PROJECT_VERIFIED_CANDIDATE_COMMIT','CM_CHANGE_INVALID');
  need(value.project_id===pid&&value.mutation_id===mutation,'CM_CHANGE_IDENTITY');
  for(const key of ['mutation_id','receipt_id','base_project_root','candidate_project_root','knowledge_revision','preparation_id'])rootId(value[key]);
  const v=value.verification;exact(v,verificationFields);
  need(v.domain==='clickstack.project-verification'&&v.schema_version===1&&v.authority==='TEST_ONLY_ADMITTED_ROOT'&&v.release_authorized===false&&v.status==='PASS'&&v.preparation_id===value.preparation_id&&v.base_project_root===value.base_project_root&&v.candidate_project_root===value.candidate_project_root&&v.knowledge_revision===value.knowledge_revision,'CM_CHANGE_VERIFICATION');
  need(v.module_verification?.status==='PASS'&&['SCENARIO_TRANSITION_RULE_CHECKS','NO_SELECTED_RULES'].includes(v.rule_check?.proof_level),'CM_CHANGE_VERIFICATION');nativeIdentities(value);return value;
 }catch(error){if(error.message.startsWith('CM_'))throw error;throw new Error('CM_CHANGE_INVALID');}
}
export function bindChange(value,base,candidate){
 need(value.project_id===base.summary.project_id&&value.project_id===candidate.summary.project_id&&value.base_project_root===base.summary.project_root&&value.candidate_project_root===candidate.summary.project_root&&value.knowledge_revision===base.summary.knowledge_revision&&value.knowledge_revision===candidate.summary.knowledge_revision&&base.knowledge.equals(candidate.knowledge),'CM_CHANGE_SOURCE_BINDING');
 const m=value.verification.module_verification;need(m.base_root===base.summary.module_root&&m.candidate_root===candidate.summary.module_root&&m.source_root===candidate.summary.module_source_root,'CM_CHANGE_SOURCE_BINDING');
}
export function makeChange(local){
 const base=inspectSource(local.before,local.projectId),candidate=inspectSource(local.candidate,local.projectId),r=local.receipt,v=local.verification;
 const bytes=Buffer.from(canonical({domain:'clickstack.verified-change',schema_version:1,project_id:local.projectId,mutation_id:r.mutation_id,receipt_id:r.receipt_id,base_project_root:base.summary.project_root,candidate_project_root:candidate.summary.project_root,knowledge_revision:base.summary.knowledge_revision,preparation_id:v.preparation_id,proof_level:r.proof_level,verification:v,authority:'RECORDED_VERIFICATION_AUDIT_ONLY',release_authorized:false,git_application:'UNASSERTED'}));
 const value=parseChange(bytes,local.projectId,r.mutation_id);bindChange(value,base,candidate);return{bytes,value,base,candidate,sha256:sha(bytes)};
}
export async function insertChange(client,checked){
 const v=checked.value,parameters=[v.project_id,v.mutation_id,v.receipt_id,v.base_project_root,v.candidate_project_root,v.knowledge_revision,checked.sha256,checked.bytes];
 const inserted=await client.query('INSERT INTO clickstack_memory.verified_changes(project_id,mutation_id,receipt_id,base_project_root,candidate_project_root,knowledge_revision,payload_sha256,canonical_payload) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING',parameters);
 const row=await selectChange(client,v.project_id,v.mutation_id);equalChange(row,checked);return inserted.rowCount>0;
}
export async function selectChange(client,pid,mutation){
 const result=await client.query('SELECT receipt_id,base_project_root,candidate_project_root,knowledge_revision,payload_sha256,canonical_payload FROM clickstack_memory.verified_changes WHERE project_id=$1 AND mutation_id=$2 AND octet_length(canonical_payload)<=294912 LIMIT 1',[pid,mutation]);return result.rows[0];
}
export function equalChange(row,checked){const v=checked.value;need(row&&Buffer.isBuffer(row.canonical_payload)&&row.canonical_payload.equals(checked.bytes)&&row.payload_sha256===checked.sha256&&row.receipt_id===v.receipt_id&&row.base_project_root===v.base_project_root&&row.candidate_project_root===v.candidate_project_root&&row.knowledge_revision===v.knowledge_revision,'CM_CHANGE_CONFLICT');}
