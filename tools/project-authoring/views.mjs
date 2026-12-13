// Read-only freshly derived display data. Cached JSON never skips qualification.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {root,canonical,sha,load} from '../../scripts/common.mjs';
import {exact} from '../modules/source.mjs';
import {snapshotProject} from './source.mjs';
import {callHost} from './common.mjs';
const need=(ok,code)=>{if(!ok)throw new Error(code);};
const kinds=['interface','body','consumers','effects','knowledge'];
const fields=['domain','schema_version','project_id','project_root','knowledge_revision','graph_id','analyzer_version','viewer_version','view_kind','node','view_id','data','omitted_fields','complete_for_view','truncated','cache_policy','edit_preparation_required','mandatory_obligations_included','obligation_scope','impact_semantics','authority','release_authorized'];
function validate(view,before,node,kind){
 exact(view,fields);const {view_id,...body}=view;
 need(view.domain==='clickstack.project-view'&&view.schema_version===1&&view.viewer_version==='clickstack.views/1'&&view.analyzer_version==='clickstack.graph/1','PV_CLI_VIEW_VERSION');
 need(view.project_id===before.source.manifest.project_id&&view.project_root===before.projectRoot&&view.knowledge_revision===before.source.manifest.knowledge.sha256,'PV_CLI_VIEW_ROOT');
 need(view.view_kind===kind&&view.node?.id===node&&view.node&&['declaration','state','policy'].includes(view.node.kind),'PV_CLI_VIEW_TARGET');exact(view.node,['id','kind','owner','name']);
 need(typeof view.graph_id==='string'&&/^[a-f0-9]{64}$/.test(view.graph_id)&&view_id===sha(canonical(body))&&Buffer.byteLength(canonical(view))<=262144,'PV_CLI_VIEW_IDENTITY');
 need(view.authority==='DATA_VIEW_ONLY'&&view.release_authorized===false&&view.complete_for_view===true&&view.truncated===false&&view.cache_policy==='RECOMPUTE'&&view.edit_preparation_required===true&&view.mandatory_obligations_included===(kind==='knowledge')&&view.obligation_scope==='BASE_SOURCE_TARGET_ONLY'&&view.impact_semantics==='CONSERVATIVE_STATIC_NOT_BEHAVIORAL_PROOF','PV_CLI_VIEW_AUTHORITY');
 need(view.data&&typeof view.data==='object'&&!Array.isArray(view.data),'PV_CLI_VIEW_DATA');
 const omitted=kind==='interface'&&node.startsWith('decl/transactions/')?['steps']:[];need(canonical(view.omitted_fields)===canonical(omitted),'PV_CLI_VIEW_OMISSIONS');
 if(kind==='knowledge')need(view.data.complete===true&&view.data.project_id===view.project_id&&view.data.knowledge_revision===view.knowledge_revision&&Array.isArray(view.data.mandatory_rules)&&Array.isArray(view.data.decisions),'PV_CLI_KNOWLEDGE');
}
export function viewProject(directory,node,kind,expectedRoot){
 let temporary,file;
 try{
  need(typeof node==='string'&&[...node].length>0&&[...node].length<=256&&kinds.includes(kind),'PV_CLI_ARGUMENTS');
  if(expectedRoot!==undefined)need(typeof expectedRoot==='string'&&/^[a-f0-9]{64}$/.test(expectedRoot),'PV_CLI_EXPECTED_ROOT');
  const project=fs.realpathSync(path.resolve(directory)),before=snapshotProject(project);if(expectedRoot!==undefined)need(before.projectRoot===expectedRoot,'PV_CLI_STALE_SOURCE');
  const config=load(path.join(root,'.clickstack/project-toolchain.json'),16384);exact(config,['domain','schema_version','host','toolchain']);need(config.domain==='clickstack.project-tools'&&config.schema_version===2,'PV_CLI_TOOL_CONFIG');
  const request={domain:'clickstack.project-view-request',schema_version:1,project_id:before.source.manifest.project_id,project_root:before.projectRoot,source:before.source,node_id:node,view_kind:kind},raw=canonical(request);need(Buffer.byteLength(raw)<=5242880,'PV_CLI_REQUEST_LIMIT');
  temporary=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-view-')));file=path.join(temporary,'request.json');fs.writeFileSync(file,raw,{flag:'wx',mode:0o400});
  const view=callHost(config.host,file,sha(raw),'view-source');validate(view,before,node,kind);
  const after=snapshotProject(project);need(after.projectRoot===before.projectRoot&&canonical(after.rootId)===canonical(before.rootId)&&canonical(after.sourceFiles)===canonical(before.sourceFiles),'PV_CLI_STALE_SOURCE');
  return{ok:true,view,host_sha256:config.host.sha256,source_snapshot_rechecked:true};
 }catch(error){return{ok:false,error:error.message.startsWith('PV_')||error.message.startsWith('PA_CLI_')?error.message:'PV_CLI_OPERATION_FAILED'};}
 finally{if(file&&fs.existsSync(file))fs.unlinkSync(file);if(temporary)fs.rmdirSync(temporary);}
}
