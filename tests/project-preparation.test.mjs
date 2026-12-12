import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {root,canonical,load,gitEnv} from '../scripts/common.mjs';

test('source-built v1 host rejects the v2 proposal outer wire without advancing its store',()=>{
 const temporary=fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-preparation-v2-'));
 function cli(args){
  const result=spawnSync(process.execPath,[path.join(root,'bin/clickstack.mjs'),...args],{env:gitEnv,encoding:'utf8',timeout:30000,maxBuffer:4*1024*1024});
  assert.equal(result.status,0,result.stdout+result.stderr);return JSON.parse(result.stdout);
 }
 try{
  const project=path.join(temporary,'app');cli(['init',project]);
  const prepared=cli(['prepare',project,'tasks/increment-by-two.json']);
  const run=load(prepared.run),directory=path.dirname(prepared.run);
  const rootFile=path.join(directory,'repository/state/root'),before=fs.readFileSync(rootFile);
  const template=load(path.join(root,'docs/v2/project-preparation.fixture.json')).proposal_template;
  const result=spawnSync(run.host.path,['context',path.join(directory,'admission.json'),run.admission_sha256,'--test-only'],{input:canonical(template),encoding:'utf8',timeout:30000,maxBuffer:4*1024*1024});
  assert.equal(result.status,1,result.stdout+result.stderr);
  assert.equal(JSON.parse(result.stdout).diagnostic.code,'MA_WIRE_INVALID');
  assert.deepEqual(fs.readFileSync(rootFile),before);
 }finally{fs.rmSync(temporary,{recursive:true});}
});
