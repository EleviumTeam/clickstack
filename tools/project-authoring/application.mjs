// Each call reconstructs and actually qualifies. Saved audits never grant authority.
import fs from 'node:fs';
import path from 'node:path';
import {canonical,sha,read} from '../../scripts/common.mjs';
import {exact,parseCanonical} from '../modules/source.mjs';
import {snapshotProject,manifestPath} from './source.mjs';
import {taskAnchor} from './task-anchor.mjs';
import {need,git,identity,index,cleanBase,callHost} from './common.mjs';

const legacyRunFields=['domain','schema_version','git_root','head','branch','host','admission_sha256','project_id','project_root','knowledge_revision','preparation_id','source_files','root_id','status'];
const anchoredRunFields=[...legacyRunFields,'operator_task_anchor_sha256'];
function exactRun(run){need(run.schema_version===2||run.schema_version===3,'PA_CLI_RUN');exact(run,run.schema_version===3?anchoredRunFields:legacyRunFields);}
const same=(a,b)=>canonical(a)===canonical(b);
function auditFile(file,bytes){
 try{fs.writeFileSync(file,bytes,{flag:'wx',mode:0o600});}
 catch(error){if(error.code!=='EEXIST')throw error;need(read(file,6291456).equals(Buffer.from(bytes)),'PA_CLI_AUDIT_CONFLICT');}
}
function sourceFiles(source){
 const files=new Map([[manifestPath,canonical(source.manifest)+'\n']]);
 for(const pin of source.manifest.modules)files.set(pin.path,canonical(source.modules[pin.name])+'\n');
 files.set(source.manifest.knowledge.path,canonical(source.knowledge));return files;
}
function patchFor(before,after){
 const base=sourceFiles(before),candidate=sourceFiles(after);need(same([...base.keys()],[...candidate.keys()]),'PA_CLI_TOPOLOGY');
 need(base.get(before.manifest.knowledge.path)===candidate.get(after.manifest.knowledge.path),'PA_CLI_KNOWLEDGE_PIN');
 let patch='';for(const[file,bytes]of base){const next=candidate.get(file);if(bytes===next)continue;
  need(bytes.endsWith('\n')&&next.endsWith('\n')&&!bytes.slice(0,-1).includes('\n')&&!next.slice(0,-1).includes('\n'),'PA_CLI_PATCH_ENCODING');
  patch+=`diff --git a/${file} b/${file}\n--- a/${file}\n+++ b/${file}\n@@ -1 +1 @@\n-${bytes.slice(0,-1)}\n+${next.slice(0,-1)}\n`;
 }need(patch,'PA_CLI_NO_CHANGE');return patch;
}
function wrapper(admission,directory){return{domain:'clickstack.project-store-admission',schema_version:1,preparation:admission,repository:path.join(directory,'repository')};}
// Data-only historical run loading: never applies source or reconstructs tokens.
export function pinnedProjectRun(runFile,pin){
 runFile=path.resolve(runFile);need(fs.realpathSync(runFile)===runFile,'PA_CLI_RUN_PATH');
 const raw=read(runFile,524288);need(sha(raw)===pin,'PA_CLI_RUN_PIN');const run=parseCanonical(raw,{maxBytes:524288});exactRun(run);
 need(run.domain==='clickstack.project-run'&&run.status==='PREPARED_NOT_APPLIED','PA_CLI_RUN');
 const directory=path.dirname(runFile),admissionFile=path.join(directory,'admission.json'),admissionRaw=read(admissionFile,5242880);need(sha(admissionRaw)===run.admission_sha256,'PA_CLI_ADMISSION_PIN');
 const admission=parseCanonical(Buffer.concat([admissionRaw,Buffer.from("\n")]),{maxBytes:5242881}),before=admission.source;need(canonical(admission)===admissionRaw.toString()&&sha(canonical(before))===run.project_root&&admission.project_id===run.project_id&&before.manifest.knowledge.sha256===run.knowledge_revision,'PA_CLI_ADMISSION_PIN');
 if(run.schema_version===3)need(taskAnchor(before,admission)===run.operator_task_anchor_sha256,'PA_ORACLE_DRIFT');
 const storeFile=path.join(directory,'store-admission.json'),storeRaw=read(storeFile,5242880);need(storeRaw.toString()===canonical(wrapper(admission,directory)),'PA_CLI_STORE_PIN');
 return{runFile,run,before,storeFile,storePin:sha(storeRaw)};
}
export function initializeProjectStore(directory,admission,host){
 const wrapped=wrapper(admission,directory),repository=wrapped.repository;
 fs.mkdirSync(repository,{mode:0o700});
 for(const name of ['objects','receipts','state'])fs.mkdirSync(path.join(repository,name),{mode:0o700});
 fs.writeFileSync(path.join(repository,'state/lock'),'',{flag:'wx',mode:0o600});
 fs.writeFileSync(path.join(repository,'state/root'),canonical({domain:'clickstack.project-root-ref',schema_version:2,project_id:admission.project_id,root:{kind:'ABSENT'}})+'\n',{flag:'wx',mode:0o600});
 const raw=canonical(wrapped);need(Buffer.byteLength(raw)<=5242880,'PA_CLI_ADMISSION_LIMIT');
 const file=path.join(directory,'store-admission.json');fs.writeFileSync(file,raw,{flag:'wx',mode:0o400});
 const initial=callHost(host,file,sha(raw),'init');exact(initial,['receipt','project_root','knowledge_revision']);
 need(initial.receipt.proof_level==='INITIAL_PROJECT_ADMISSIBLE'&&initial.project_root===sha(canonical(admission.source))&&initial.knowledge_revision===admission.source.manifest.knowledge.sha256,'PA_CLI_INITIAL_ADMISSION');
 auditFile(path.join(directory,'init.json'),canonical(initial)+'\n');
}
export function committedCandidate(result,run,before){
 exact(result,['receipt','verification','candidate']);
 const {receipt,verification,candidate}=result;
 exact(receipt,['mutation_id','previous_root','resulting_root','receipt_id','replayed','proof_level']);
 exact(verification,['domain','schema_version','authority','release_authorized','status','preparation_id','base_project_root','candidate_project_root','knowledge_revision','module_verification','rule_check']);
 exact(candidate,['domain','schema_version','manifest','modules','knowledge']);
 const root=sha(canonical(candidate));
 need(candidate.domain==='clickstack.project-source'&&candidate.schema_version===2&&candidate.manifest.project_id===run.project_id,'PA_CLI_CANDIDATE');
 need(verification.domain==='clickstack.project-verification'&&verification.schema_version===1&&verification.authority==='TEST_ONLY_ADMITTED_ROOT'&&verification.release_authorized===false&&verification.status==='PASS','PA_CLI_UNVERIFIED');
 need(verification.preparation_id===run.preparation_id&&verification.base_project_root===run.project_root&&verification.candidate_project_root===root&&verification.knowledge_revision===run.knowledge_revision,'PA_CLI_VERIFICATION_PIN');
 need(receipt.proof_level==='PROJECT_VERIFIED_CANDIDATE_COMMIT'&&same(receipt.previous_root,{kind:'HASH',value:run.project_root})&&same(receipt.resulting_root,{kind:'HASH',value:root}),'PA_CLI_RECEIPT_PIN');
 need(/^[a-f0-9]{64}$/.test(receipt.receipt_id)&&/^[a-f0-9]{64}$/.test(receipt.mutation_id)&&typeof receipt.replayed==='boolean','PA_CLI_RECEIPT_PIN');
 need(same(candidate.knowledge,before.knowledge)&&sha(canonical(candidate.knowledge))===run.knowledge_revision,'PA_CLI_KNOWLEDGE_PIN');
 need(same(Object.keys(candidate.modules).sort(),Object.keys(before.modules).sort()),'PA_CLI_TOPOLOGY');
 const manifest=structuredClone(before.manifest);
 for(const pin of manifest.modules)pin.sha256=sha(canonical(candidate.modules[pin.name])+'\n');
 need(same(manifest,candidate.manifest),'PA_CLI_MANIFEST');return candidate;
}
export function knownNoLocalCommit(error){
 if(error.hostStarted===false)return true;
 const diagnostic=error.nativeDiagnostic;if(!diagnostic)return false;
 if(diagnostic.code==='PA_LOCAL_COMMIT_READBACK_UNKNOWN'||diagnostic.cause_code==='COMMIT_OUTCOME_UNKNOWN')return false;
 // All effects use PA_STORE_COMMIT or the post-commit readback code. An I/O
 // failure can be an ambiguous replay/durability result, so preserve UNKNOWN.
 if(diagnostic.code==='PA_STORE_COMMIT')return ['STALE_ROOT','ROOT_RECEIPT_MISMATCH','RECEIPT_CORRUPT','RECEIPT_CONFLICT'].includes(diagnostic.cause_code);
 return true;
}
export function applyProject(runFile,pin,proposalFile,approvedAnchor){
 let phase='NO_LOCAL_COMMIT',localReceipt=null;
 try{
  runFile=path.resolve(runFile);need(fs.realpathSync(runFile)===runFile,'PA_CLI_RUN_PATH');
  const raw=read(runFile,524288);need(sha(raw)===pin,'PA_CLI_RUN_PIN');
  const run=parseCanonical(raw,{maxBytes:524288});exactRun(run);
  need(run.domain==='clickstack.project-run'&&run.status==='PREPARED_NOT_APPLIED','PA_CLI_RUN');
  const legacy=run.schema_version===2;
  if(legacy)need(approvedAnchor===undefined,'PA_CLI_LEGACY_UNANCHORED');
  else{need(typeof approvedAnchor==='string'&&/^[a-f0-9]{64}$/.test(approvedAnchor),'PA_OPERATOR_ANCHOR_REQUIRED');need(run.operator_task_anchor_sha256===approvedAnchor,'PA_ORACLE_DRIFT');}
  need(fs.realpathSync(run.git_root)===run.git_root,'PA_CLI_GIT_ROOT');
  const id=identity(run.git_root);need(id.head===run.head&&id.branch===run.branch,'PA_CLI_GIT_BASE_CHANGED');
  const directory=path.dirname(runFile),admissionFile=path.join(directory,'admission.json');
  const admissionRaw=read(admissionFile,5242880);need(sha(admissionRaw)===run.admission_sha256,'PA_CLI_ADMISSION_PIN');
  const admission=JSON.parse(admissionRaw),before=admission.source;
  need(canonical(admission)===admissionRaw.toString()&&sha(canonical(before))===run.project_root&&admission.project_id===run.project_id&&before.manifest.knowledge.sha256===run.knowledge_revision,'PA_CLI_ADMISSION_PIN');
  if(!legacy)need(taskAnchor(before,admission)===approvedAnchor,'PA_ORACLE_DRIFT');
  const storeFile=path.join(directory,'store-admission.json'),storeRaw=read(storeFile,5242880);
  need(storeRaw.toString()===canonical(wrapper(admission,directory)),'PA_CLI_STORE_PIN');const storePin=sha(storeRaw);
  if(legacy){const committedBefore=callHost(run.host,storeFile,storePin,'read');need(!same(committedBefore,before),'PA_CLI_LEGACY_NOT_COMMITTED');}
  const current=snapshotProject(run.git_root),initial=same(current.source,before);
  need(same(current.rootId,run.root_id),'PA_CLI_STALE_ROOT');
  if(initial){need(same(current.sourceFiles,run.source_files),'PA_CLI_STALE_SOURCE');cleanBase(run.git_root,current);}
  else{const stored=callHost(run.host,storeFile,storePin,'read');need(same(current.source,stored),'PA_CLI_STALE_SOURCE');index(run.git_root,current);}
  const proposalRaw=read(path.resolve(proposalFile),294913);
  const proposal=parseCanonical(proposalRaw.at(-1)===10?proposalRaw:Buffer.concat([proposalRaw,Buffer.from('\n')]),{maxBytes:294913});
  phase='LOCAL_OUTCOME_UNKNOWN';
  const committed=callHost(run.host,storeFile,storePin,'commit',canonical(proposal));
  const candidate=committedCandidate(committed,run,before);localReceipt=committed.receipt;phase='LOCAL_COMMITTED_GIT_PENDING';
  const stored=callHost(run.host,storeFile,storePin,'read');need(same(candidate,stored),'PA_CLI_STORED_ROOT');
  const preflight=snapshotProject(run.git_root);index(run.git_root,preflight);
  need(same(preflight.source,current.source)&&same(preflight.sourceFiles,current.sourceFiles)&&same(preflight.rootId,current.rootId),'PA_CLI_STALE_SOURCE');
  need(same(identity(run.git_root),id),'PA_CLI_GIT_BASE_CHANGED');
  const patch=patchFor(before,candidate);
  if(initial){
   git(run.git_root,['apply','--index','--check','--whitespace=nowarn','-'],patch);
   phase='GIT_OUTCOME_UNKNOWN';
   try{git(run.git_root,['apply','--index','--whitespace=nowarn','-'],patch);}
   catch(error){
    // A real lock failure can leave the exact base intact; a lost successful
    // response leaves the candidate. Only complete bounded readback settles it.
    try{const observed=snapshotProject(run.git_root);index(run.git_root,observed);
     if(same(observed.source,current.source)&&same(observed.sourceFiles,current.sourceFiles)&&same(observed.rootId,current.rootId)&&same(identity(run.git_root),id))phase='LOCAL_COMMITTED_GIT_PENDING';
    }catch{}
    throw error;
   }
  }else need(same(current.source,candidate),'PA_CLI_STALE_SOURCE');
  phase='GIT_OUTCOME_UNKNOWN';const after=snapshotProject(run.git_root);index(run.git_root,after);
  need(same(after.source,candidate)&&same(after.rootId,current.rootId)&&same(identity(run.git_root),id),'PA_CLI_STAGING_OUTCOME_UNKNOWN');
  phase='STAGED_AUDIT_PENDING';
  const patchFile=path.join(directory,'candidate.patch');auditFile(patchFile,patch);
  const execution=committed.verification.module_verification.execution;
  const result={ok:true,result:initial?'APPLIED':'ALREADY_APPLIED',authority:'TEST_ONLY_ADMITTED_ROOT',release_authorized:false,
   proof_level:localReceipt.proof_level,...(legacy?{operator_anchor_status:'UNANCHORED_LEGACY_RECONCILIATION'}:{operator_task_anchor_sha256:approvedAnchor,operator_anchor_match:true}),
   project_root:sha(canonical(candidate)),knowledge_revision:run.knowledge_revision,receipt_id:localReceipt.receipt_id,mutation_id:localReceipt.mutation_id,
   rule_proof_level:committed.verification.rule_check.proof_level,staging_status:'STAGED',changed_modules:before.manifest.modules.filter(p=>!same(before.modules[p.name],candidate.modules[p.name])).map(p=>p.name),
   patch:patchFile,patch_sha256:sha(patch),scenarios:execution.scenarios.length,prefixes:execution.prefixes};
  auditFile(path.join(directory,initial?'applied.json':'replayed.json'),canonical(result)+'\n');return result;
 }catch(error){
  if(phase==='LOCAL_OUTCOME_UNKNOWN'&&knownNoLocalCommit(error))phase='NO_LOCAL_COMMIT';
  return{ok:false,error:/^PA_(CLI_|OPERATOR_|ORACLE_)/.test(error.message)?error.message:`PA_CLI_IO:${error.code??'FAILED'}`,stage:phase,...(localReceipt?{local_receipt:localReceipt}:{})};
 }
}
