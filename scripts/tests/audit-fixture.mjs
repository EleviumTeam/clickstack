// Synthetic, test-owned repository with an actual linked private-state rule.
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import {spawnSync,execFileSync} from 'node:child_process';
import {root,canonical,sha,load,gitEnv} from '../common.mjs';
import {snapshotProject} from '../../tools/project-authoring/source.mjs';
import {taskAnchor} from '../../tools/project-authoring/task-anchor.mjs';
export const writeAuditFixture=(file,value,newline=true)=>fs.writeFileSync(file,canonical(value)+(newline?'\n':''));
export function auditGit(app,args){return execFileSync('git',['--literal-pathspecs','-c','core.hooksPath=/dev/null',...args],{cwd:app,env:{...gitEnv,GIT_OPTIONAL_LOCKS:'0'},encoding:'utf8'}).trimEnd();}
export function auditCommit(app,message){auditGit(app,['-c','user.name=Test','-c','user.email=test@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m',message]);}
export function auditCLI(args,{toolRoot=root,env={}}={}){
 if(args[0]==='prepare-v2'&&args.length===3)args=[...args,taskAnchor(snapshotProject(args[1]).source,load(path.join(args[1],args[2])))];
 if(args[0]==='apply-v2'&&args.length===4)args=[...args,load(args[1]).operator_task_anchor_sha256];
 const result=spawnSync(process.execPath,[path.join(toolRoot,'bin/clickstack.mjs'),...args],{env:{...gitEnv,...env},encoding:'utf8',timeout:300000,maxBuffer:6291456});assert.ifError(result.error);assert.equal(result.stderr,'');return{exit:result.status,...JSON.parse(result.stdout)};
}
function success(args,options){const r=auditCLI(args,options);assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.ok,true);return r;}
export function createAuditFixture(directory,{deep=false,nul=false,reason,toolRoot=root}={}){
 const app=path.join(directory,'app');success(['init-v2',app,'counter'],{toolRoot});const manifest=load(path.join(app,'modules.project.json'));
 const modules=Object.fromEntries(manifest.modules.map(p=>[p.name,load(path.join(app,p.path))]));
 modules.entry.body.privacy.fields['state.value']='PRIVATE';modules.view.body.projections[0].fields.value={kind:'const',type:'Count',value:0};
 const task={id:'record-rule',task:'Change the private increment and retain the accepted linked limit.',scope:['operation.000'],targets:[{section:'transactions',id:'counter.advance'}],profile:{id:'private-rule-recording',scenarios:[{id:'advance',operations:[{kind:'command',command_id:'counter.advance',event_id:'advance',expected_state_version:0,input:{}}],expected:{ok:true,projection:{value:0,finished:false,epoch:0,table_closed:false}}}]}};
 if(deep){let input=0;for(let i=0;i<57;i++)input={a:input};task.profile.scenarios.push({id:'bad-deep-input',operations:[{kind:'command',command_id:'counter.advance',event_id:'deep',expected_state_version:0,input:{unexpected:input}}],expected:{ok:false,error_code:'CL_TYPE_MISMATCH'}});}
 if(nul||reason!==undefined){const knowledge=load(path.join(app,manifest.knowledge.path));knowledge.decisions[0].reason=reason??'Preserve the accepted reason with embedded\0NUL and unicode 🧭.';writeAuditFixture(path.join(app,manifest.knowledge.path),knowledge,false);manifest.knowledge.sha256=sha(canonical(knowledge));}
 for(const pin of manifest.modules){const bytes=canonical(modules[pin.name])+'\n';fs.writeFileSync(path.join(app,pin.path),bytes);pin.sha256=sha(bytes);}
 writeAuditFixture(path.join(app,'modules.project.json'),manifest);writeAuditFixture(path.join(app,'tasks/record-rule.json'),task);
 auditGit(app,['add','modules','modules.project.json','knowledge/project.json','tasks/record-rule.json']);auditCommit(app,'Freeze private-state recording task');
 fs.writeFileSync(path.join(app,'notes.txt'),'user dirty work\n');fs.writeFileSync(path.join(app,'staged.txt'),'user staged work\n');auditGit(app,['add','staged.txt']);
 const prepared=success(['prepare-v2',app,'tasks/record-rule.json'],{toolRoot}),runDirectory=path.dirname(prepared.run),store=path.join(runDirectory,'repository'),proposal=load(prepared.proposal_template);proposal.plan.operations[0].replacement.steps.find(s=>s.kind==='increment_checked').by.value=2;
 const file=path.join(app,'proposal.json');writeAuditFixture(file,proposal);return{app,prepared,runDirectory,store,proposal,file,toolRoot};
}
export function auditSnapshot(fixture){const p=fixture,manifest=load(path.join(p.app,'modules.project.json'));return{head:auditGit(p.app,['rev-parse','HEAD']),index:fs.readFileSync(path.join(p.app,'.git/index')),source:new Map(['modules.project.json',manifest.knowledge.path,...manifest.modules.map(p=>p.path)].map(f=>[f,fs.readFileSync(path.join(p.app,f))])),notes:fs.readFileSync(path.join(p.app,'notes.txt'))};}
export const auditStoreRoot=p=>fs.readFileSync(path.join(p.store,'state/root'));
export const localReceiptPath=(p,id)=>path.join(p.store,'receipts',id.slice(0,2),id.slice(2));
export function copyAuditToolkit(directory){
 const copy=path.join(directory,'toolkit');
 for(const file of ['bin/clickstack.mjs','scripts/common.mjs','tools/modules/source.mjs','tools/modules/file_io.py','tools/project-authoring/source.mjs','tools/project-authoring/task-anchor.mjs','tools/project-authoring/workflow.mjs','tools/project-authoring/common.mjs','tools/project-authoring/application.mjs','docs/v2/project-source.fixture.json','examples/increment-by-two.json','templates/AGENTS-v2.md','.clickstack/project-toolchain.json']){const target=path.join(copy,file);fs.mkdirSync(path.dirname(target),{recursive:true});fs.copyFileSync(path.join(root,file),target);}
 fs.writeFileSync(path.join(copy,'package.json'),'{"type":"module"}');return copy;
}
