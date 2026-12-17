// Read-only, revision-bound context for a ClickStack project task.
import fs from 'node:fs';
import path from 'node:path';
import {canonical,sha,read,load,root} from '../../scripts/common.mjs';
import {exact,io,parseCanonical} from '../modules/source.mjs';
import {snapshotProject} from './source.mjs';
import {git,identity,need} from './common.mjs';
import {viewProject} from './views.mjs';

const linksName='clickstack.links.json';
const hash=value=>typeof value==='string'&&/^[a-f0-9]{64}$/.test(value);
const safe=value=>typeof value==='string'&&value.length<=240&&value.split('/').every(part=>
 /^[A-Za-z0-9._-]+$/.test(part)&&!['.','..','.git','.clickstack'].includes(part.toLowerCase()));
const same=(a,b)=>canonical(a)===canonical(b);
const tracked=(project,file)=>{try{return git(project,['ls-files','--error-unmatch','--',file])===file;}catch{return false;}};

function linkedFiles(project,projectId,rootId,affected){
 const manifestPath=path.join(project,linksName);
 let metadata;try{metadata=fs.lstatSync(manifestPath);}catch(error){if(error.code!=='ENOENT')throw error;}
 if(!metadata)return{present:false,selected:[],nodes:[],unselected_nodes:[],snapshots:[]};
 need(metadata.isFile()&&!metadata.isSymbolicLink(),'PH_UNSAFE_LINKS');
 need(tracked(project,linksName),'PH_UNTRACKED_LINKS');
 const first=io({operation:'read',root:project,root_id:rootId,files:[{path:linksName,limit:262144}],total_limit:262144}).files[0];
 const bytes=Buffer.from(first.data,'base64');
 const manifest=parseCanonical(bytes,{maxBytes:262144,maxDepth:20});
 exact(manifest,['domain','schema_version','project_id','links']);
 need(manifest.domain==='clickstack.external-links'&&manifest.schema_version===1&&manifest.project_id===projectId,'PH_LINKS_SCHEMA');
 need(Array.isArray(manifest.links)&&manifest.links.length<=64,'PH_LINKS_LIMIT');
 const seen=new Set(),paths=new Set(),nodes=new Set();
 for(const link of manifest.links){
  exact(link,['node_id','path','sha256','kind']);
  need(typeof link.node_id==='string'&&link.node_id.length<=256&&safe(link.path)&&hash(link.sha256)&&
   ['host','interface','data','test','other'].includes(link.kind),'PH_LINKS_SCHEMA');
  const key=canonical([link.node_id,link.path,link.kind]);
  need(!seen.has(key),'PH_LINKS_DUPLICATE');seen.add(key);paths.add(link.path);nodes.add(link.node_id);
 }
 need(nodes.size<=16,'PH_LINKS_LIMIT');
 const files=[{path:linksName,limit:262144},...Array.from(paths).sort().map(p=>({path:p,limit:1048576}))];
 for(const p of paths)need(tracked(project,p),'PH_UNTRACKED_LINK');
 const snapshots=io({operation:'read',root:project,root_id:rootId,files,total_limit:16*1048576}).files.map(({path,sha256,file_id})=>({path,sha256,file_id}));
 need(snapshots[0].sha256===sha(bytes)&&same(snapshots[0].file_id,first.file_id),'PH_STALE_LINKS');
 const byPath=new Map(snapshots.map(row=>[row.path,row]));
 for(const link of manifest.links)need(byPath.get(link.path)?.sha256===link.sha256,'PH_STALE_LINK');
 return{present:true,selected:manifest.links.filter(link=>affected.has(link.node_id)),nodes:[...nodes].sort(),
  unselected_nodes:[...nodes].filter(node=>!affected.has(node)).sort(),snapshots};
}

function preparation(project,runFile,runSha,current,gitId){
 if(runFile===undefined)return{status:'NOT_SUPPLIED',task_oracle_status:'UNKNOWN',toolchain_status:'UNKNOWN',verification_status:'NOT_ESTABLISHED_BY_HANDOFF'};
 need(hash(runSha)&&typeof runFile==='string','PH_RUN_ARGUMENTS');
 const resolved=fs.realpathSync(path.resolve(runFile));
 const runs=fs.realpathSync(path.join(project,'.clickstack','runs'));
 need(resolved.startsWith(runs+path.sep)&&path.basename(resolved)==='run.json','PH_RUN_PATH');
 const raw=read(resolved,524288);need(sha(raw)===runSha,'PH_RUN_SHA');
 const run=JSON.parse(raw);need(run.schema_version===2||run.schema_version===3,'PH_RUN_SCHEMA');exact(run,['domain','schema_version','git_root','head','branch','root_id','source_files','host','admission_sha256','project_id','project_root','knowledge_revision','preparation_id','status',...(run.schema_version===3?['operator_task_anchor_sha256']:[])]);
 need(run.domain==='clickstack.project-run'&&run.git_root===project&&run.project_id===current.source.manifest.project_id&&run.status==='PREPARED_NOT_APPLIED','PH_RUN_SCHEMA');
 const stale=[];
 if(run.project_root!==current.projectRoot)stale.push('PROJECT_ROOT');
 if(run.knowledge_revision!==current.source.manifest.knowledge.sha256)stale.push('KNOWLEDGE');
 if(run.head!==gitId.head||run.branch!==gitId.branch)stale.push('GIT_REF');
 if(!same(run.root_id,current.rootId)||!same(run.source_files,current.sourceFiles))stale.push('SOURCE_SNAPSHOT');
 return{status:stale.length?'SOURCE_OR_GIT_CHANGED':'SOURCE_AND_GIT_MATCH_ONLY',stale_reasons:stale,
  preparation_id:run.preparation_id,run_sha256:runSha,task_oracle_status:run.schema_version===2?'UNANCHORED_LEGACY':'UNKNOWN',toolchain_status:'UNKNOWN',
  verification_status:'NOT_ESTABLISHED_BY_HANDOFF'};
}

export function projectHandoff(directory,node,runFile,runSha){
 try{
  need(typeof node==='string'&&node.length>0&&node.length<=256&&(runFile===undefined)===(runSha===undefined),'PH_ARGUMENTS');
  const project=fs.realpathSync(path.resolve(directory));
  const before=snapshotProject(project),gitBefore=identity(project);
  const views={},hostPins=[];for(const kind of ['knowledge','consumers','effects']){
   const result=viewProject(project,node,kind,before.projectRoot);
   need(result.ok===true,'PH_VIEW_'+(result.error??'FAILED'));
   views[kind]=result.view;hostPins.push(result.host_sha256);
  }
  need(hostPins.every(pin=>pin===hostPins[0]),'PH_HOST_DRIFT');
  need(views.knowledge.graph_id===views.consumers.graph_id&&views.knowledge.graph_id===views.effects.graph_id&&
   views.knowledge.knowledge_revision===before.source.manifest.knowledge.sha256,'PH_VIEW_DRIFT');
  const affected=new Set(views.consumers.data.impact.affected_nodes);
  const links=linkedFiles(project,before.source.manifest.project_id,before.rootId,affected);
  // Every declared node must resolve through the same native-backed view path.
  for(const externalNode of links.nodes){
   const result=viewProject(project,externalNode,'interface',before.projectRoot);
   need(result.ok===true&&result.view.graph_id===views.knowledge.graph_id&&result.host_sha256===hostPins[0],'PH_LINK_NODE');
  }
  const run=preparation(project,runFile,runSha,before,gitBefore);
  const after=snapshotProject(project),gitAfter=identity(project);
  need(after.projectRoot===before.projectRoot&&same(after.rootId,before.rootId)&&same(after.sourceFiles,before.sourceFiles)&&same(gitAfter,gitBefore),'PH_SOURCE_DRIFT');
  const config=load(path.join(root,'.clickstack/project-toolchain.json'),16384);
  need(config.host?.sha256===hostPins[0],'PH_HOST_DRIFT');
  if(links.present){
   const files=links.snapshots.map(row=>({path:row.path,limit:row.path===linksName?262144:1048576}));
   const now=io({operation:'read',root:project,root_id:before.rootId,files,total_limit:16*1048576}).files;
   need(now.every((row,i)=>row.sha256===links.snapshots[i].sha256&&same(row.file_id,links.snapshots[i].file_id)),'PH_LINK_DRIFT');
  }
  return{ok:true,domain:'clickstack.project-handoff',schema_version:1,authority:'DATA_VIEW_ONLY',release_authorized:false,
   project_id:before.source.manifest.project_id,project_root:before.projectRoot,knowledge_revision:views.knowledge.knowledge_revision,
   git_head:gitBefore.head,target:views.knowledge.node,graph_id:views.knowledge.graph_id,
   host_sha256:hostPins[0],view_ids:Object.fromEntries(Object.entries(views).map(([kind,view])=>[kind,view.view_id])),
   mandatory_rules:views.knowledge.data.mandatory_rules,decisions:views.knowledge.data.decisions,
   obligation_scope:views.knowledge.obligation_scope,knowledge_proof_level:views.knowledge.data.proof_level,
   candidate_dependencies_status:'NOT_EVALUATED',
   impact:views.consumers.data.impact.affected_nodes,direct_consumers:views.consumers.data.direct_consumers,
   direct_edges:views.effects.data.direct_edges,external_links:links.selected,
   external_coverage:links.present?'DECLARED_PARTIAL':'UNKNOWN',external_links_sha256:links.snapshots[0]?.sha256??null,
   unselected_link_nodes:links.unselected_nodes,
   preparation:run,source_snapshot_rechecked:true,
   limitations:['External links are declarations, not a complete or verified call graph.',
    'This handoff does not run tests, validate external behavior, or authorize an edit or release.']};
 }catch(error){return{ok:false,error:error.message.startsWith('PH_')?error.message:'PH_OPERATION_FAILED'};}
}
