import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {root,canonical,sha,load} from '../../scripts/common.mjs';
import {exact} from '../modules/source.mjs';
import {callHost} from '../project-authoring/common.mjs';
import {snapshotProject} from '../project-authoring/source.mjs';
import {need,projectId,rootId} from './config.mjs';
const fields=['domain','schema_version','project_id','project_root','module_root','module_source_root','knowledge_revision','authority','release_authorized'];
export function inspectSource(input,expectedProject){
 projectId(expectedProject);need(Buffer.isBuffer(input)&&input.length>0&&input.length<=4194304,'CM_SOURCE_LIMIT');
 const bytes=Buffer.from(input),config=load(path.join(root,'.clickstack/project-toolchain.json'),16384);exact(config,['domain','schema_version','host','toolchain']);
 need(config.domain==='clickstack.project-tools'&&config.schema_version===2,'CM_TOOL_CONFIG');
 // Preserve the original wire; JS reencoding must never replace native
 // canonical/source-profile validation with a numerically changed document.
 const request=Buffer.concat([Buffer.from('{"domain":"clickstack.project-source-inspection","project_id":'+canonical(expectedProject)+',"schema_version":1,"source":'),bytes,Buffer.from('}')]);
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-source-inspection-'))),file=path.join(dir,'source.json');let summary;
 try{fs.writeFileSync(file,request,{flag:'wx',mode:0o400});summary=callHost(config.host,file,sha(request),'inspect-source');}
 catch{throw new Error('CM_SOURCE_INVALID');}
 finally{if(fs.existsSync(file))fs.unlinkSync(file);fs.rmdirSync(dir);}
 exact(summary,fields);
 need(summary.domain==='clickstack.project-source-summary'&&summary.schema_version===1&&summary.authority==='DATA_SNAPSHOT_ONLY'&&summary.release_authorized===false,'CM_SOURCE_SUMMARY');
 need(summary.project_id===expectedProject&&summary.project_root===sha(bytes),'CM_SOURCE_IDENTITY');
 for(const field of ['project_root','module_root','module_source_root','knowledge_revision'])rootId(summary[field]);
 const source=JSON.parse(bytes.toString('utf8')),knowledge=Buffer.from(canonical(source.knowledge));
 need(knowledge.length<=1048576&&sha(knowledge)===summary.knowledge_revision,'CM_KNOWLEDGE_IDENTITY');
 const records=[];for(const[family,kind]of [['rules','rule'],['decisions','decision']])for(const record of source.knowledge[family]){
  const body=Buffer.from(canonical(record));records.push({kind,record_id:record.id,status:record.status,canonical_record:body,content_sha256:sha(body)});
 }
 records.sort((a,b)=>Buffer.compare(Buffer.from(a.kind+'\0'+a.record_id),Buffer.from(b.kind+'\0'+b.record_id)));
 need(records.length<=512&&records.reduce((n,r)=>n+r.canonical_record.length,0)<=1048576,'CM_RECORD_LIMIT');
 return{bytes,knowledge,summary,records};
}
export function inspectProject(directory){
 const project=fs.realpathSync(path.resolve(directory)),before=snapshotProject(project),checked=inspectSource(Buffer.from(canonical(before.source)),before.source.manifest.project_id),after=snapshotProject(project);
 need(before.projectRoot===after.projectRoot&&canonical(before.sourceFiles)===canonical(after.sourceFiles)&&canonical(before.rootId)===canonical(after.rootId),'CM_SOURCE_CHANGED');return checked;
}
