import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {spawnSync,execFileSync} from 'node:child_process';
import {root,canonical,sha,load} from '../scripts/common.mjs';
import {snapshotSource} from '../tools/modules/source.mjs';
import {assemble} from '../tools/modules/link.mjs';
const cli=path.join(root,'bin/clickstack.mjs');
const git=(cwd,...args)=>execFileSync('git',args,{cwd,encoding:'utf8'}).trim();
function call(args,env={}){
 const r=spawnSync(process.execPath,[cli,...args],{env:{...process.env,...env},encoding:'utf8',timeout:120000,maxBuffer:5*1024*1024});
 if(r.error)throw r.error;assert.equal(r.stderr,'');return{status:r.status,...JSON.parse(r.stdout)};
}
test('public demo uses source-built Native/Wasm, rejects wrong behavior and repeats safely',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack public demo ')));
 try{
  const result=call(['demo',path.join(dir,'counter')]);assert.equal(result.status,0,JSON.stringify(result));
  assert.equal(result.result,'DEMO_PASS');assert.equal(result.release_authorized,false);
  assert.equal(result.wrong_behavior_rejected,true);assert.equal(result.exact_retry,true);assert.equal(result.durable_receipt_readback,true);
  assert.equal(result.scenarios,6);assert.equal(result.prefixes,11);
  const run=load(result.run),admission=load(path.join(path.dirname(result.run),'admission.json'),2097152);
  const receiptPath=path.join(admission.repository,'receipts',result.mutation_id.slice(0,2),result.mutation_id.slice(2));
  const bytes=fs.readFileSync(receiptPath),receipt=JSON.parse(bytes);assert.equal(sha(bytes),result.receipt_id);
  assert.equal(receipt.verification.execution.native_trace_sha256,receipt.verification.execution.wasm_trace_sha256);
  const source=snapshotSource(path.join(result.project,'modules.project.json'));
  assert.equal(sha(assemble(source,source.sourceRoot).flat),result.flat_sha256);
  assert.deepEqual(git(result.project,'diff','--cached','--name-only').split('\n'),['modules.project.json','modules/operation.000.json']);
  assert.deepEqual(run.targets,[{id:'counter.advance',section:'transactions'}]);
  assert.equal(source.modules.get('operation.000').body.transactions[0].steps[1].by.value,2);
  assert.equal(call(['init',result.project]).ok,false,'Existing project must not be overwritten');
 }finally{fs.rmSync(dir,{recursive:true,force:true});}
});
test('trusted targets, pins, source/index and Git environment retain their boundaries',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack public guards '))),project=path.join(dir,'counter');
 try{
  assert.equal(call(['init',project]).ok,true);
  const outsideIndex=path.join(dir,'outside-index');fs.writeFileSync(outsideIndex,'DO NOT TOUCH');
  const env={GIT_INDEX_FILE:outsideIndex,GIT_DIR:path.join(dir,'missing'),GIT_WORK_TREE:dir};
  const p=call(['prepare',project,'tasks/increment-by-two.json'],env);assert.equal(p.status,0,JSON.stringify(p));
  const proposal=load(p.proposal_template);proposal.plan.operations[0].replacement.steps[1].by.value=2;
  const proposalFile=path.join(project,'proposal.json');fs.writeFileSync(proposalFile,canonical(proposal));
  const apply=(file=proposalFile,pin=p.run_sha256)=>call(['apply',p.run,pin,file],env);
  assert.match(apply(proposalFile,'f'.repeat(64)).error,/RUN_PIN/);
  const rawRoot=path.join(path.dirname(p.run),'repository/state/root'),beforeRoot=fs.readFileSync(rawRoot);
  const extra=structuredClone(proposal);extra.intent.targets.push({section:'commands',id:'counter.advance'});
  const extraFile=path.join(dir,'extra.json');fs.writeFileSync(extraFile,canonical(extra));
  assert.match(apply(extraFile).error,/TARGETS_MISMATCH/);assert.deepEqual(fs.readFileSync(rawRoot),beforeRoot);
  const fifo=path.join(dir,'fifo');execFileSync('mkfifo',[fifo]);
  assert.equal(call(['apply',fifo,p.run_sha256,proposalFile]).ok,false);
  assert.equal(call(['prepare',project,fifo]).ok,false);
  const file=path.join(project,'modules/operation.000.json'),original=fs.readFileSync(file);
  fs.renameSync(file,file+'.saved');fs.symlinkSync(file+'.saved',file);
  assert.equal(apply().ok,false);fs.unlinkSync(file);fs.renameSync(file+'.saved',file);
  fs.appendFileSync(file,' ');assert.equal(apply().ok,false);fs.writeFileSync(file,original);
  git(project,'update-index','--chmod=+x','--','modules/operation.000.json');assert.match(apply().error,/INDEX_MODE/);
  git(project,'update-index','--chmod=-x','--','modules/operation.000.json');
  const branch=git(project,'branch','--show-current');git(project,'checkout','--quiet','-b','other');
  assert.match(apply().error,/GIT_BASE_CHANGED/);git(project,'checkout','--quiet',branch);
  const readme=path.join(project,'README.md');fs.appendFileSync(readme,'\nUnrelated staged work.\n');git(project,'add','README.md');
  const stagedReadme=git(project,'rev-parse',':README.md');fs.appendFileSync(readme,'Unrelated unstaged work.\n');
  fs.writeFileSync(path.join(project,'untracked.txt'),'keep me');
  const result=apply();assert.equal(result.status,0,JSON.stringify(result));
  assert.equal(fs.readFileSync(outsideIndex,'utf8'),'DO NOT TOUCH');assert.equal(git(project,'rev-parse',':README.md'),stagedReadme);
  assert.match(fs.readFileSync(readme,'utf8'),/Unrelated unstaged/);assert.equal(fs.readFileSync(path.join(project,'untracked.txt'),'utf8'),'keep me');
  git(project,'reset','--quiet','HEAD','--','modules/operation.000.json');assert.match(apply().error,/INDEX_MISMATCH/);
 }finally{fs.rmSync(dir,{recursive:true,force:true});}
});
