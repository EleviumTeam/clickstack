// Pure logical-state data conversion. Never edits source, Git or a live session.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {root,canonical,sha,read,load} from '../../scripts/common.mjs';
import {exact,parseCanonical} from '../modules/source.mjs';
import {snapshotProject} from './source.mjs';
import {callHost,need} from './common.mjs';
const snapshotFields=['domain','schema_version','project_id','project_root','state_schema_sha256','state','snapshot_id'];
const hex=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
function identity(value,key,max){const body={...value},id=body[key];delete body[key];need(id===sha(canonical(body))&&Buffer.byteLength(canonical(value))<=max,'PE_CLI_RESULT_ID');}
function checkedSnapshot(value,source){
 exact(value,snapshotFields);identity(value,'snapshot_id',2097152);
 need(value.domain==='clickstack.logical-state-snapshot'&&value.schema_version===1&&value.project_id===source.source.manifest.project_id&&value.project_root===source.projectRoot&&hex(value.state_schema_sha256),'PE_CLI_SNAPSHOT_BINDING');
 need(value.state&&typeof value.state==='object'&&!Array.isArray(value.state),'PE_CLI_STATE');
}
export function evolutionProject(action,args){
 let temporary,file;const files=[];
 try{
  need(['evolution-analyze','state-snapshot','state-migrate'].includes(action),'PE_CLI_ACTION');
  const project=directory=>{const p=fs.realpathSync(path.resolve(directory));return{path:p,before:snapshotProject(p)};};
  const projects=[project(args[0])];if(action!=='state-snapshot')projects.push(project(args[1]));
  const base=projects[0].before,candidate=projects[1]?.before;
  need(!candidate||candidate.source.manifest.project_id===base.source.manifest.project_id,'PE_CLI_PROJECT');
  function input(name,digest,max,depth){
   need(hex(digest),'PE_CLI_INPUT_PIN');const p=path.resolve(name),bytes=read(p,max);
   need(sha(bytes)===digest,'PE_CLI_INPUT_PIN');const value=parseCanonical(bytes,{maxBytes:max,maxDepth:depth});files.push({path:p,bytes,max});return value;
  }
  const request={domain:`clickstack.${action}-request`,schema_version:1,project_id:base.source.manifest.project_id,base_project_root:base.projectRoot,base_source:base.source};
  if(candidate)Object.assign(request,{candidate_project_root:candidate.projectRoot,candidate_source:candidate.source});
  if(action==='state-snapshot')request.state=input(args[1],args[2],1048577,64);
  if(action==='state-migrate'){request.plan=input(args[2],args[3],16385,16);request.snapshot=input(args[4],args[5],2097153,65);}
  const config=load(path.join(root,'.clickstack/project-toolchain.json'),16384);exact(config,['domain','schema_version','host','toolchain']);need(config.domain==='clickstack.project-tools'&&config.schema_version===2,'PE_CLI_TOOL_CONFIG');
  const raw=canonical(request);need(Buffer.byteLength(raw)<=11534336,'PE_CLI_REQUEST_LIMIT');
  temporary=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-evolution-')));file=path.join(temporary,'request.json');fs.writeFileSync(file,raw,{flag:'wx',mode:0o400});
  const result=callHost(config.host,file,sha(raw),action);
  if(action==='state-snapshot'){
   checkedSnapshot(result,base);need(canonical(result.state)===canonical(request.state),'PE_CLI_STATE_CHANGED');
  }else if(action==='evolution-analyze'){
   exact(result,['domain','schema_version','project_id','base_project_root','candidate_project_root','base_knowledge_revision','candidate_knowledge_revision','base_language_version','candidate_language_version','analyzer_version','evolution_version','base_state_schema_sha256','candidate_state_schema_sha256','interface_delta_sha256','interface_delta','comparison_scope','behavioral_compatibility','complete','truncated','authority','release_authorized','analysis_id']);
   identity(result,'analysis_id',262144);
   need(result.domain==='clickstack.project-evolution-analysis'&&result.schema_version===1&&result.analyzer_version==='clickstack.graph/1'&&result.evolution_version==='clickstack.evolution/1'&&result.complete===true&&result.truncated===false&&result.authority==='EVOLUTION_DATA_ONLY'&&result.release_authorized===false&&result.behavioral_compatibility==='NOT_PROVEN'&&result.comparison_scope==='DECLARED_INTERFACE_COMPARISON_ONLY','PE_CLI_ANALYSIS');
   need(result.interface_delta_sha256===sha(canonical(result.interface_delta))&&hex(result.base_state_schema_sha256)&&hex(result.candidate_state_schema_sha256),'PE_CLI_ANALYSIS_ID');
   need(result.base_knowledge_revision===base.source.manifest.knowledge.sha256&&result.candidate_knowledge_revision===candidate.source.manifest.knowledge.sha256,'PE_CLI_KNOWLEDGE');
  }else{
   exact(result,['domain','schema_version','project_id','base_project_root','candidate_project_root','plan_id','old_snapshot_id','snapshot','before_state_sha256','after_state_sha256','rule_checks','complete_rule_check','rule_check_scope','compatibility_scope','runtime_checkpoint_restored','source_applied','proof_level','authority','release_authorized','migration_id']);
   identity(result,'migration_id',3145728);checkedSnapshot(result.snapshot,candidate);checkedSnapshot(request.snapshot,base);
   need(result.domain==='clickstack.logical-state-migration-result'&&result.schema_version===1&&result.authority==='STATE_DATA_MIGRATION_ONLY'&&result.release_authorized===false&&result.source_applied===false&&result.runtime_checkpoint_restored===false&&result.proof_level==='TYPED_LOGICAL_STATE_CONVERSION_ONLY'&&result.compatibility_scope==='TYPED_LOGICAL_STATE_ONLY'&&result.complete_rule_check===true&&result.rule_check_scope==='ALL_ACCEPTED_PROJECT_RULES','PE_CLI_MIGRATION');
   need(result.plan_id===sha(canonical(request.plan))&&result.old_snapshot_id===request.snapshot.snapshot_id&&result.before_state_sha256===sha(canonical(request.snapshot.state))&&result.after_state_sha256===sha(canonical(result.snapshot.state))&&result.snapshot.state_schema_sha256===request.plan.candidate_state_schema_sha256,'PE_CLI_MIGRATION_BINDING');
   need(Array.isArray(result.rule_checks)&&result.rule_checks.every(c=>{exact(c,['rule_id','before_holds','after_holds']);return typeof c.rule_id==='string'&&c.before_holds===true&&c.after_holds===true;}),'PE_CLI_RULES');
   const state={...request.snapshot.state};if(request.plan.operation.kind==='add_private_scalar_field')Object.defineProperty(state,request.plan.operation.field,{value:request.plan.operation.default,enumerable:true});
   need(canonical(result.snapshot.state)===canonical(state),'PE_CLI_STATE_CHANGED');
  }
  if(candidate)need(result.project_id===base.source.manifest.project_id&&result.base_project_root===base.projectRoot&&result.candidate_project_root===candidate.projectRoot,'PE_CLI_RESULT_ROOT');
  for(const p of projects){const after=snapshotProject(p.path);need(after.projectRoot===p.before.projectRoot&&canonical(after.rootId)===canonical(p.before.rootId)&&canonical(after.sourceFiles)===canonical(p.before.sourceFiles),'PE_CLI_STALE_SOURCE');}
  for(const f of files)need(read(f.path,f.max).equals(f.bytes),'PE_CLI_INPUT_CHANGED');
  return{ok:true,result,host_sha256:config.host.sha256,source_snapshots_rechecked:true,input_bytes_rechecked:true};
 }catch(error){return{ok:false,error:/^(PE_|PA_CLI_|MOD_)/.test(error.message)?error.message:'PE_CLI_OPERATION_FAILED'};}
 finally{if(file&&fs.existsSync(file))fs.unlinkSync(file);if(temporary)fs.rmdirSync(temporary);}
}
