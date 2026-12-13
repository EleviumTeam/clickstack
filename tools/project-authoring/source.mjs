// Read-only, descriptor-pinned v2 source snapshot. Native construction owns meaning.
import fs from 'node:fs';
import path from 'node:path';
import {canonical,sha,exact,io,parseCanonical} from '../modules/source.mjs';

const need=(ok,code)=>{if(!ok)throw new Error(code);};
export const manifestPath='modules.project.json';
function safePath(value){
 need(typeof value==='string'&&value.length>0&&value.split('/').every(c=>/^[A-Za-z0-9._-]+$/.test(c)&&!['.','..','.git','.clickstack'].includes(c.toLowerCase())),'PA_CLI_PATH');
 return value;
}
function paths(manifest){
 const names=[manifestPath,safePath(manifest.knowledge.path),...manifest.modules.map(p=>safePath(p.path))];
 const folded=names.map(p=>p.toLowerCase()),seen=new Set(folded);
 need(seen.size===names.length,'PA_CLI_PATH_COLLISION');
 for(const p of folded){const pieces=p.split('/');for(let i=1;i<pieces.length;i++)need(!seen.has(pieces.slice(0,i).join('/')),'PA_CLI_PATH_COLLISION');}
}
function snapshot(project){
 need(path.isAbsolute(project)&&fs.realpathSync(project)===project,'PA_CLI_PROJECT_ROOT');
 const inodeByPath=new Map(),pathByInode=new Map();let rootId=null,manifestBytes;
 function batch(files,total_limit){
  const result=io({operation:'read',root:project,root_id:rootId,files,total_limit});
  if(rootId===null)rootId=result.root_id;
  need(canonical(result.root_id)===canonical(rootId),'PA_CLI_STALE_ROOT');
  for(const entry of result.files){
   const inode=canonical(entry.file_id);
   need(!inodeByPath.has(entry.path)||inodeByPath.get(entry.path)===inode,'PA_CLI_STALE_INODE');
   need(!pathByInode.has(inode)||pathByInode.get(inode)===entry.path,'PA_CLI_PATH_ALIAS');
   inodeByPath.set(entry.path,inode);pathByInode.set(inode,entry.path);
   if(entry.path===manifestPath&&manifestBytes)need(entry.sha256===sha(manifestBytes),'PA_CLI_STALE_MANIFEST');
  }
  return result.files;
 }
 const first=batch([{path:manifestPath,limit:262144}],262144);
 manifestBytes=Buffer.from(first[0].data,'base64');
 const manifest=parseCanonical(manifestBytes,{maxBytes:262144,maxDepth:32});
 exact(manifest,['domain','schema_version','language_version','entry','modules','link_order','project_id','knowledge']);
 need(manifest.domain==='clickstack.module-project'&&manifest.schema_version===2&&[1,2].includes(manifest.language_version),'PA_CLI_VERSION');
 need(typeof manifest.project_id==='string'&&/^[A-Za-z0-9._-]{1,96}$/.test(manifest.project_id),'PA_CLI_PROJECT_ID');
 exact(manifest.knowledge,['path','sha256']);need(/^[a-f0-9]{64}$/.test(manifest.knowledge.sha256),'PA_CLI_KNOWLEDGE_PIN');
 need(Array.isArray(manifest.modules)&&manifest.modules.length>=1&&manifest.modules.length<=64,'PA_CLI_MODULE_LIMIT');
 let previous='';for(const pin of manifest.modules){
  exact(pin,['name','path','sha256']);
  need(typeof pin.name==='string'&&/^[a-z][a-z0-9._-]{0,95}$/.test(pin.name)&&pin.name>previous&&/^[a-f0-9]{64}$/.test(pin.sha256),'PA_CLI_MODULE_PIN');previous=pin.name;
 }
 paths(manifest);
 const knowledgeRead=batch([{path:manifestPath,limit:262144},{path:manifest.knowledge.path,limit:1048576}],1310720);
 const knowledgeBytes=Buffer.from(knowledgeRead[1].data,'base64');
 need(sha(knowledgeBytes)===manifest.knowledge.sha256,'PA_CLI_KNOWLEDGE_PIN');
 // Reuse the strict encoder/parser without changing the existing newline format.
 const knowledge=parseCanonical(Buffer.concat([knowledgeBytes,Buffer.from('\n')]),{maxBytes:1048577});
 const moduleRead=batch([{path:manifestPath,limit:262144},...manifest.modules.map(pin=>({path:pin.path,limit:524288}))],2359296);
 const modules={};let total=0;
 manifest.modules.forEach((pin,index)=>{
  const entry=moduleRead[index+1],bytes=Buffer.from(entry.data,'base64');total+=bytes.length;
  need(total<=2097152&&entry.sha256===pin.sha256,'PA_CLI_MODULE_PIN');
  const module=parseCanonical(bytes,{maxBytes:524288});exact(module,['domain','schema_version','name','imports','body']);
  need(module.domain==='clickstack.source-module'&&module.schema_version===1&&module.name===pin.name,'PA_CLI_MODULE_ID');modules[pin.name]=module;
 });
 const source={domain:'clickstack.project-source',schema_version:2,manifest,modules,knowledge};
 const metadata=[moduleRead[0],...moduleRead.slice(1),knowledgeRead[1]];
 const sourceFiles=metadata.map(({path,sha256,file_id})=>({path,sha256,file_id}));
 const fileBytes=new Map([[manifestPath,manifestBytes],[manifest.knowledge.path,knowledgeBytes]]);
 manifest.modules.forEach((pin,index)=>fileBytes.set(pin.path,Buffer.from(moduleRead[index+1].data,'base64')));
 return{source,projectRoot:sha(canonical(source)),rootId,sourceFiles,fileBytes};
}
export function snapshotProject(project){
 try{return snapshot(project);}catch(error){
  if(error.message.startsWith('PA_CLI_'))throw error;
  throw new Error(`PA_CLI_SOURCE:${error.code??'IO'}`);
 }
}
