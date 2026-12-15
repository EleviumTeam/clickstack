// Native SDK evidence is source-linked knowledge, never Rust verification.
import fs from 'node:fs';
import path from 'node:path';
import {canonical,sha} from '../../scripts/common.mjs';
import {parseCanonical,exact} from '../modules/source.mjs';
import {git} from '../project-authoring/common.mjs';
import {snapshotProject} from '../project-authoring/source.mjs';
import {viewProject} from '../project-authoring/views.mjs';
const requireValue=(ok,code)=>{if(!ok)throw new Error('SS_'+code);};
const hash=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
const id=v=>typeof v==='string'&&/^[a-z][a-z0-9_-]{0,47}$/.test(v);
const shape=(v,keys)=>{try{exact(v,keys);}catch{throw new Error('SS_SCHEMA');}};
const same=(a,b)=>canonical(a)===canonical(b);
const safe=p=>typeof p==='string'&&p.length<=256&&!p.includes('\\')&&!path.isAbsolute(p)&&p.split('/').every(s=>/^[A-Za-z0-9._-]+$/.test(s)&&s!=='.'&&s!=='..');
function boundedFile(root,relative,max){
 requireValue(safe(relative),'PATH');let file=root;
 for(const part of relative.split('/')){file=path.join(file,part);requireValue(!fs.lstatSync(file).isSymbolicLink(),'SYMLINK');}
 const fd=fs.openSync(file,fs.constants.O_RDONLY|fs.constants.O_NOFOLLOW|fs.constants.O_NONBLOCK);
 try{
  const stat=fs.fstatSync(fd,{bigint:true});requireValue(stat.isFile()&&stat.size<=BigInt(max),'RESOURCE');
  const buffer=Buffer.alloc(max+1);let size=0;
  while(size<buffer.length){const n=fs.readSync(fd,buffer,size,buffer.length-size,null);if(!n)break;size+=n;}
  requireValue(size<=max,'RESOURCE');const raw=buffer.subarray(0,size);
  return{raw,identity:[stat.dev.toString(),stat.ino.toString()],sha256:sha(raw)};
 }finally{fs.closeSync(fd);}
}
function parsed(raw){try{return parseCanonical(raw,{maxBytes:262144,maxDepth:32});}catch{throw new Error('SS_CANONICAL');}}
export function selfContext(root,selected){
 requireValue(fs.realpathSync(root)===root&&git(root,['rev-parse','--show-toplevel'])===root,'GIT_ROOT');
 const head=git(root,['rev-parse','HEAD']),seen=new Map();let total=0;
 function capture(relative,max=1048576,tracked=true){
  if(tracked)requireValue(git(root,['ls-files','--error-unmatch','--',relative])===relative,'UNTRACKED');
  const value=boundedFile(root,relative,max),previous=seen.get(relative);
  if(previous)requireValue(previous.sha256===value.sha256&&same(previous.identity,value.identity),'DRIFT');
  else{total+=value.raw.length;requireValue(total<=12*1048576,'RESOURCE');seen.set(relative,{...value,max,tracked});}
  return value.raw;
 }
 const bindings=parsed(capture('self/bindings.json',262144));shape(bindings,['domain','schema_version','components']);
 requireValue(bindings.domain==='clickstack.sdk-source-bindings'&&bindings.schema_version===1,'VERSION');
 const taskRaw=capture('self/current-task.json',262144),task=parsed(taskRaw);
 shape(task,['domain','schema_version','id','goal','status','scope','next_step']);
 requireValue(task.domain==='clickstack.sdk-self-task'&&task.schema_version===1&&id(task.id),'TASK');
 requireValue(['IN_PROGRESS','READY_FOR_INTEGRATION'].includes(task.status),'TASK');
 for(const key of ['goal','next_step'])requireValue(typeof task[key]==='string'&&task[key].length>=1&&task[key].length<=4096,'TASK');
 requireValue(Array.isArray(task.scope)&&task.scope.length>=1&&task.scope.length<=16&&task.scope.every(safe)&&new Set(task.scope).size===task.scope.length,'TASK');
 requireValue(Array.isArray(bindings.components)&&bindings.components.length>=1&&bindings.components.length<=16,'COMPONENTS');
 const ids=new Set(),decisionIds=new Set(),evidenceFiles=new Map();
 for(const c of bindings.components){
  shape(c,['id','node','status','decision_ids','evidence']);
  requireValue(id(c.id)&&!ids.has(c.id)&&c.node==='decl/projections/sdk.'+c.id&&c.status==='IMPLEMENTED','COMPONENT');ids.add(c.id);
  requireValue(Array.isArray(c.decision_ids)&&c.decision_ids.length>=1&&c.decision_ids.length<=16,'DECISIONS');
  for(const d of c.decision_ids){requireValue(typeof d==='string'&&/^decision\.sdk\.[a-z0-9._-]{1,80}$/.test(d)&&!decisionIds.has(d),'DECISIONS');decisionIds.add(d);}
  requireValue(Array.isArray(c.evidence)&&c.evidence.length>=1&&c.evidence.length<=16,'EVIDENCE');const paths=new Set();
  for(const e of c.evidence){
   shape(e,['path','sha256']);requireValue(safe(e.path)&&hash(e.sha256)&&!paths.has(e.path),'EVIDENCE');paths.add(e.path);
   requireValue(/^(crates\/|tools\/|docs\/|AGENTS\.md$|CONTRIBUTING\.md$|SECURITY\.md$)/.test(e.path),'EVIDENCE_PATH');
   const raw=capture(e.path);requireValue(sha(raw)===e.sha256,'STALE_EVIDENCE');
   evidenceFiles.set(e.path,raw.length);requireValue([...evidenceFiles.values()].reduce((a,b)=>a+b,0)<=8*1048576,'RESOURCE');
  }
 }
 requireValue(selected===undefined||ids.has(selected),'UNKNOWN_COMPONENT');
 const configRaw=capture('.clickstack/project-toolchain.json',16384,false),config=JSON.parse(configRaw);
 const project=path.join(root,'self/project'),before=snapshotProject(project);
 for(const [file]of before.fileBytes)capture('self/project/'+file,1048576);
 const accepted=before.source.knowledge.decisions.filter(d=>d.status==='accepted');
 requireValue(accepted.length===decisionIds.size&&accepted.every(d=>decisionIds.has(d.id)),'DECISION_COVERAGE');
 requireValue(before.source.knowledge.rules.length===0,'CATALOGUE_RULES');
 const entry=before.source.modules[before.source.manifest.entry].body;
 requireValue(before.source.manifest.language_version===2&&entry.roles.terminal_path==='state.catalog_closed','CATALOGUE');
 const state=Object.values(before.source.modules).find(m=>m.body.state)?.body.state;
 requireValue(same(state?.initial,{catalog_closed:false}),'CATALOGUE');
 const projections=Object.values(before.source.modules).flatMap(m=>m.body.projections??[]);
 requireValue(projections.length===bindings.components.length,'CATALOGUE');
 for(const m of Object.values(before.source.modules))for(const family of ['commands','transactions','events','deadlines','diagnostics'])requireValue((m.body[family]??[]).length===0,'CATALOGUE_MUTATION');
 for(const c of bindings.components){
  const p=projections.find(p=>p.id==='sdk.'+c.id);
  requireValue(p&&p.visibility==='PUBLIC'&&same(p.fields,{binding_sha256:{kind:'const',type:'Text',value:sha(canonical(c))}}),'BINDING_DIGEST');
  for(const d of accepted.filter(d=>c.decision_ids.includes(d.id)))requireValue(same(d.scope,{kind:'nodes',nodes:[c.node]}),'DECISION_SCOPE');
 }
 const components=[];
 for(const c of bindings.components.filter(c=>selected===undefined||c.id===selected)){
  const result=viewProject(project,c.node,'knowledge',before.projectRoot);
  requireValue(result.ok===true&&result.source_snapshot_rechecked===true&&result.host_sha256===config.host?.sha256,'NATIVE_VIEW');
  const decisions=result.view.data.decisions;
  requireValue(same(decisions.map(d=>d.id).sort(),c.decision_ids.slice().sort())&&result.view.data.mandatory_rules.length===0,'NATIVE_DECISIONS');
  components.push({id:c.id,status:c.status,evidence:c.evidence,view_id:result.view.view_id,decisions});
 }
 const after=snapshotProject(project);requireValue(after.projectRoot===before.projectRoot&&same(after.sourceFiles,before.sourceFiles)&&same(after.rootId,before.rootId),'DRIFT');
 for(const [relative,old]of seen){
  if(old.tracked)requireValue(git(root,['ls-files','--error-unmatch','--',relative])===relative,'DRIFT');
  const value=boundedFile(root,relative,old.max);requireValue(value.sha256===old.sha256&&same(value.identity,old.identity),'DRIFT');
 }
 requireValue(git(root,['rev-parse','HEAD'])===head,'DRIFT');
 return{ok:true,domain:'clickstack.sdk-self-context',schema_version:1,authority:'SDK_KNOWLEDGE_DATA_ONLY',native_code_verified:false,release_authorized:false,
  sdk_head:head,knowledge_project_root:before.projectRoot,knowledge_revision:before.source.manifest.knowledge.sha256,host_sha256:config.host.sha256,
  task,task_sha256:sha(taskRaw),bindings_sha256:sha(canonical(bindings)+'\n'),source_bindings_rechecked:true,components};
}
