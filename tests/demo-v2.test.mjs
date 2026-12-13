import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {auditCLI,auditGit} from '../scripts/tests/audit-fixture.mjs';
test('fresh v2 demo enforces behavior and hidden rules with actual Native/Wasm, receipts and exact retries',()=>{
 const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-demo-v2-test-')));
 try{
  const destination=path.join(d,'example'),r=auditCLI(['demo-v2',destination]);assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.result,'DEMO_V2_PASS');assert.equal(r.proof_level,'PROJECT_VERIFIED_CANDIDATE_COMMIT');assert.equal(r.wrong_behavior_rejected,true);assert.equal(r.hidden_rule_violation_rejected,true);assert.equal(r.exact_retry,true);assert.equal(r.durable_receipt_readback,true);assert.equal(r.knowledge_preserved,true);assert.equal(r.model_called,false);assert.equal(r.private_rule_example.proof_level,'SCENARIO_TRANSITION_RULE_CHECKS');
  assert.equal(auditGit(r.project,['diff','--cached','--name-only']),'modules.project.json\nmodules/operation.000.json');assert.match(fs.readFileSync(path.join(r.project,'AGENTS.md'),'utf8'),/mandatory_rules/);
  const before=fs.readFileSync(path.join(r.project,'modules.project.json')),existing=auditCLI(['demo-v2',destination]);assert.equal(existing.exit,1);assert.deepEqual(fs.readFileSync(path.join(r.project,'modules.project.json')),before);
 }finally{fs.rmSync(d,{recursive:true});}
});
