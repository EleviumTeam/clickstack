import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {root,canonical,sha,load,gitEnv} from '../scripts/common.mjs';

const cli=path.join(root,'bin/clickstack.mjs');
function call(args){
 const r=spawnSync(process.execPath,[cli,...args],{env:gitEnv,encoding:'utf8',timeout:120000,maxBuffer:6291456});
 assert.ifError(r.error);assert.equal(r.stderr,'');return{exit:r.status,...JSON.parse(r.stdout)};
}
function git(project,args){const r=spawnSync('git',['-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',...args],{cwd:project,env:gitEnv,encoding:'utf8'});assert.equal(r.status,0,r.stderr);return r.stdout.trimEnd();}
function temporary(run){const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-operator-anchor-')));try{run(d);}finally{fs.rmSync(d,{recursive:true});}}

test('changed scenario expectations cannot be prepared with the operator anchor',()=>temporary(d=>{
 const project=path.join(d,'project'),init=call(['init-v2',project,'anchor-test']);assert.equal(init.exit,0);
 const anchor=init.starter_task_anchor_sha256,taskPath=path.join(project,'tasks/increment-by-two.json');
 const before=call(['prepare-v2',project,'tasks/increment-by-two.json',anchor]);assert.equal(before.exit,0,JSON.stringify(before));
 const task=load(taskPath);for(const scenario of task.profile.scenarios)if(['advance','duplicate-idempotent'].includes(scenario.id))scenario.expected.projection.value=1;
 fs.writeFileSync(taskPath,canonical(task)+'\n');git(project,['add','tasks/increment-by-two.json']);git(project,['-c','user.name=Test','-c','user.email=test@localhost.invalid','commit','-m','Change expected behavior']);
 const runs=fs.readdirSync(path.join(project,'.clickstack/runs')).length,index=fs.readFileSync(path.join(project,'.git/index'));
 const refused=call(['prepare-v2',project,'tasks/increment-by-two.json',anchor]);
 assert.equal(refused.exit,1);assert.equal(refused.error,'PA_ORACLE_DRIFT');
 assert.equal(fs.readdirSync(path.join(project,'.clickstack/runs')).length,runs);
 assert.deepEqual(fs.readFileSync(path.join(project,'.git/index')),index);assert.equal(git(project,['diff','--cached','--name-only']),'');
 const unapproved=call(['prepare-v2',project,'tasks/increment-by-two.json']);assert.equal(unapproved.error,'PA_OPERATOR_ANCHOR_REQUIRED');
}));

test('application requires the original anchor before commit and preserves exact retry',()=>temporary(d=>{
 const project=path.join(d,'project'),init=call(['init-v2',project,'anchor-test']);assert.equal(init.exit,0);
 const anchor=init.starter_task_anchor_sha256,prepared=call(['prepare-v2',project,'tasks/increment-by-two.json',anchor]);assert.equal(prepared.exit,0,JSON.stringify(prepared));
 const proposal=load(prepared.proposal_template);proposal.plan.operations[0].replacement.steps[1].by.value=2;
 const file=path.join(d,'proposal.json');fs.writeFileSync(file,canonical(proposal)+'\n');
 const storeRoot=path.join(path.dirname(prepared.run),'repository/state/root'),before=fs.readFileSync(storeRoot),index=fs.readFileSync(path.join(project,'.git/index'));
 for(const wrong of [undefined,'0'.repeat(64)]){
  const args=['apply-v2',prepared.run,prepared.run_sha256,file];if(wrong)args.push(wrong);
  const refused=call(args);assert.equal(refused.exit,1);assert.equal(refused.stage,'NO_LOCAL_COMMIT');
  assert.equal(refused.error,wrong?'PA_ORACLE_DRIFT':'PA_OPERATOR_ANCHOR_REQUIRED');
  assert.deepEqual(fs.readFileSync(storeRoot),before);assert.deepEqual(fs.readFileSync(path.join(project,'.git/index')),index);
 }
 const applied=call(['apply-v2',prepared.run,prepared.run_sha256,file,anchor]);assert.equal(applied.exit,0,JSON.stringify(applied));
 assert.equal(applied.result,'APPLIED');assert.equal(applied.operator_anchor_match,true);
 const replay=call(['apply-v2',prepared.run,prepared.run_sha256,file,anchor]);assert.equal(replay.result,'ALREADY_APPLIED');assert.equal(replay.receipt_id,applied.receipt_id);
}));

test('legacy runs can reconcile a committed result but cannot start a new commit',()=>temporary(d=>{
 const project=path.join(d,'project'),init=call(['init-v2',project,'anchor-test']);assert.equal(init.exit,0);
 const prepared=call(['prepare-v2',project,'tasks/increment-by-two.json',init.starter_task_anchor_sha256]);assert.equal(prepared.exit,0);
 const proposal=load(prepared.proposal_template);proposal.plan.operations[0].replacement.steps[1].by.value=2;
 const file=path.join(d,'proposal.json');fs.writeFileSync(file,canonical(proposal)+'\n');
 const legacy=load(prepared.run);legacy.schema_version=2;delete legacy.operator_task_anchor_sha256;
 const legacyRaw=canonical(legacy)+'\n';fs.writeFileSync(prepared.run,legacyRaw);const legacyPin=sha(legacyRaw);
 const before=call(['apply-v2',prepared.run,legacyPin,file]);assert.equal(before.error,'PA_CLI_LEGACY_NOT_COMMITTED');
 fs.writeFileSync(prepared.run,canonical({...legacy,schema_version:3,operator_task_anchor_sha256:init.starter_task_anchor_sha256})+'\n');
 const applied=call(['apply-v2',prepared.run,prepared.run_sha256,file,init.starter_task_anchor_sha256]);assert.equal(applied.result,'APPLIED');
 fs.writeFileSync(prepared.run,legacyRaw);
 const replay=call(['apply-v2',prepared.run,legacyPin,file]);assert.equal(replay.result,'ALREADY_APPLIED');
 assert.equal(replay.receipt_id,applied.receipt_id);assert.equal(replay.operator_anchor_status,'UNANCHORED_LEGACY_RECONCILIATION');
}));
