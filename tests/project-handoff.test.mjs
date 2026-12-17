import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {canonical,sha,root} from '../scripts/common.mjs';
import {initProject,prepareProject} from '../tools/project-authoring/workflow.mjs';
import {snapshotProject} from '../tools/project-authoring/source.mjs';
import {taskAnchor} from '../tools/project-authoring/task-anchor.mjs';
import {projectHandoff} from '../tools/project-authoring/handoff.mjs';

const target='decl/transactions/counter.advance';
const prepare=project=>prepareProject(project,'tasks/increment-by-two.json',taskAnchor(snapshotProject(project).source,JSON.parse(fs.readFileSync(path.join(project,'tasks/increment-by-two.json')))));
function temporary(run){const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-handoff-test-')));try{return run(d);}finally{fs.rmSync(d,{recursive:true});}}
function git(project,args){const r=spawnSync('git',['-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',...args],{cwd:project,encoding:'utf8'});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
function write(file,value){fs.writeFileSync(file,canonical(value)+'\n');}

test('generic handoff uses current Native knowledge and labels preparation without claiming verification',()=>temporary(d=>{
 const project=initProject(path.join(d,'project'),'handoff-test').project;
 const before=git(project,['status','--porcelain']);
 const empty=projectHandoff(project,target);
 assert.equal(empty.ok,true,JSON.stringify(empty));
 assert.deepEqual(empty.mandatory_rules.map(rule=>rule.id),['rule.value-limit']);
 assert.equal(empty.external_coverage,'UNKNOWN');
 assert.ok(empty.impact.includes('state/value'));
 assert.equal(empty.preparation.verification_status,'NOT_ESTABLISHED_BY_HANDOFF');
 const prepared=prepare(project);
 const current=projectHandoff(project,target,prepared.run,prepared.run_sha256);
 assert.equal(current.preparation.status,'SOURCE_AND_GIT_MATCH_ONLY');
 assert.equal(current.obligation_scope,'BASE_SOURCE_TARGET_ONLY');
 assert.equal(current.candidate_dependencies_status,'NOT_EVALUATED');
 assert.equal(current.release_authorized,false);
 assert.equal(git(project,['status','--porcelain']),before);
 const cli=spawnSync(process.execPath,[path.join(root,'bin/clickstack.mjs'),'handoff-v2',project,target,prepared.run,prepared.run_sha256],{encoding:'utf8'});
 assert.equal(cli.status,0,cli.stderr);assert.equal(JSON.parse(cli.stdout).project_root,current.project_root);
 assert.equal(projectHandoff(project,target,prepared.run,'0'.repeat(64)).error,'PH_RUN_SHA');
}));

test('tracked external links are selected by impact, rechecked and never called complete',()=>temporary(d=>{
 const project=initProject(path.join(d,'project'),'handoff-links').project;
 const prepared=prepare(project);
 fs.mkdirSync(path.join(project,'src'));
 const linked=path.join(project,'src/host.ts');fs.writeFileSync(linked,'export const limit = 4;\n');
 const links={domain:'clickstack.external-links',schema_version:1,project_id:'handoff-links',links:[
  {node_id:target,path:'src/host.ts',sha256:sha(fs.readFileSync(linked)),kind:'host'}]};
 write(path.join(project,'clickstack.links.json'),links);
 git(project,['add','--','src/host.ts','clickstack.links.json']);
 git(project,['-c','user.name=Test','-c','user.email=test@localhost.invalid','commit','-m','Link host source']);
 const result=projectHandoff(project,target,prepared.run,prepared.run_sha256);
 assert.equal(result.ok,true,JSON.stringify(result));
 assert.equal(result.external_coverage,'DECLARED_PARTIAL');
 assert.deepEqual(result.external_links,links.links);
 assert.equal(result.preparation.status,'SOURCE_OR_GIT_CHANGED');
 assert.deepEqual(result.preparation.stale_reasons,['GIT_REF']);
 fs.writeFileSync(linked,'export const limit = 5;\n');
 assert.equal(projectHandoff(project,target).error,'PH_STALE_LINK');
}));

test('external links reject missing nodes and untracked metadata',()=>temporary(d=>{
 const project=initProject(path.join(d,'project'),'handoff-negative').project;
 fs.writeFileSync(path.join(project,'host.ts'),'export {};\n');
 const manifest={domain:'clickstack.external-links',schema_version:1,project_id:'handoff-negative',links:[
  {node_id:'decl/transactions/missing',path:'host.ts',sha256:sha(fs.readFileSync(path.join(project,'host.ts'))),kind:'host'}]};
 write(path.join(project,'clickstack.links.json'),manifest);
 assert.equal(projectHandoff(project,target).error,'PH_UNTRACKED_LINKS');
 fs.unlinkSync(path.join(project,'clickstack.links.json'));
 fs.symlinkSync('missing.json',path.join(project,'clickstack.links.json'));
 assert.equal(projectHandoff(project,target).error,'PH_UNSAFE_LINKS');
 fs.unlinkSync(path.join(project,'clickstack.links.json'));
 write(path.join(project,'clickstack.links.json'),manifest);
 git(project,['add','--','host.ts','clickstack.links.json']);
 git(project,['-c','user.name=Test','-c','user.email=test@localhost.invalid','commit','-m','Add wrong node']);
 assert.equal(projectHandoff(project,target).error,'PH_LINK_NODE');
}));
