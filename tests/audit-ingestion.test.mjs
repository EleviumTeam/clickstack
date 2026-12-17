import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {canonical,sha,load} from '../scripts/common.mjs';
import {verifyRecordingRun} from '../tools/project-authoring/recording.mjs';
import {parseCanonical} from '../tools/modules/source.mjs';
import {makeChange,parseChange,bindChange} from '../tools/team-memory/changes.mjs';
import {createAuditFixture,auditCLI,auditSnapshot,auditStoreRoot,auditGit,auditCommit,writeAuditFixture,localReceiptPath} from '../scripts/tests/audit-fixture.mjs';
function temporary(run){const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-record-test-')));try{return run(d);}finally{fs.rmSync(d,{recursive:true});}}
const record=p=>verifyRecordingRun(p.prepared.run,p.prepared.run_sha256,p.file,'counter');
test('actual historical recording requalifies and commits without source/Git mutation; payload is exact across replay and later Git commit',()=>temporary(d=>{
 const p=createAuditFixture(d),before=auditSnapshot(p),first=record(p),body=makeChange(first);assert.deepEqual(auditSnapshot(p),before);assert.equal(first.receipt.proof_level,'PROJECT_VERIFIED_CANDIDATE_COMMIT');assert.equal(body.value.git_application,'UNASSERTED');assert.equal(body.value.authority,'RECORDED_VERIFICATION_AUDIT_ONLY');
 const applied=auditCLI(['apply-v2',p.prepared.run,p.prepared.run_sha256,p.file]);assert.equal(applied.exit,0,JSON.stringify(applied));auditGit(p.app,['add','notes.txt']);auditCommit(p.app,'Save checked candidate and unrelated user work');const after=auditSnapshot(p);
 const replay=record(p),replayed=makeChange(replay);assert.equal(replay.receipt.replayed,true);assert.equal(replayed.sha256,body.sha256);assert.deepEqual(replayed.bytes,body.bytes);assert.deepEqual(auditSnapshot(p),after);bindChange(replayed.value,replayed.base,replayed.candidate);
}));
test('historical schema-2 ingestion only replays an already committed candidate',()=>temporary(d=>{
 const p=createAuditFixture(d),original=fs.readFileSync(p.prepared.run),legacy=load(p.prepared.run);
 legacy.schema_version=2;delete legacy.operator_task_anchor_sha256;
 const raw=Buffer.from(canonical(legacy)+'\n');fs.writeFileSync(p.prepared.run,raw);
 assert.throws(()=>verifyRecordingRun(p.prepared.run,sha(raw),p.file,'counter'),/CM_LOCAL_PA_CLI_LEGACY_NOT_COMMITTED/);
 fs.writeFileSync(p.prepared.run,original);const committed=record(p);
 fs.writeFileSync(p.prepared.run,raw);const replay=verifyRecordingRun(p.prepared.run,sha(raw),p.file,'counter');
 assert.equal(replay.receipt.receipt_id,committed.receipt.receipt_id);
}));
test('saved PASS and hidden linked-rule violation cannot authorize a recording commit',()=>temporary(d=>{
 const p=createAuditFixture(d);p.proposal.plan.operations[0].replacement.steps.find(s=>s.kind==='increment_checked').by.value=5;writeAuditFixture(p.file,p.proposal);writeAuditFixture(path.join(p.runDirectory,'applied.json'),{ok:true,result:'APPLIED'});
 const before=auditSnapshot(p),local=auditStoreRoot(p);assert.throws(()=>record(p),e=>e.localStage==='NOT_COMMITTED'&&/PA_RULE_VIOLATION/.test(e.message));assert.deepEqual(auditSnapshot(p),before);assert.deepEqual(auditStoreRoot(p),local);
}));
test('actual depth64 run and NUL/unicode knowledge survive the new depth128 audit wire and exact retry',()=>temporary(d=>{
 const p=createAuditFixture(d,{deep:true,nul:true}),before=auditSnapshot(p),body=makeChange(record(p));assert.ok(body.base.knowledge.includes(Buffer.from('\\u0000')));assert.ok(body.bytes.length<294912);assert.throws(()=>parseCanonical(Buffer.concat([body.bytes,Buffer.from('\n')]),{maxBytes:294913,maxDepth:64}),/MOD_PARSE_RESOURCE/);assert.deepEqual(auditSnapshot(p),before);assert.deepEqual(parseChange(body.bytes,'counter',body.value.mutation_id),body.value);assert.deepEqual(makeChange(record(p)).bytes,body.bytes);
 const bad=Buffer.from(canonical({...body.value,release_authorized:true}));assert.throws(()=>parseChange(bad,'counter',body.value.mutation_id),/CM_CHANGE_INVALID/);
 assert.throws(()=>parseChange(body.bytes,'other',body.value.mutation_id),/CM_CHANGE_IDENTITY/);
 for(const field of ['mutation_id','receipt_id']){const spoof={...body.value,[field]:sha('spoof-'+field+body.value[field])};assert.throws(()=>parseChange(Buffer.from(canonical(spoof)),'counter',spoof.mutation_id),/CM_CHANGE_OPERATION_IDENTITY/);}
 assert.throws(()=>parseChange(Buffer.concat([body.bytes,Buffer.from(' ')]),'counter',body.value.mutation_id),/CM_CHANGE_INVALID/);
 const oversized=structuredClone(body.value);let extra=0;for(let i=0;i<129;i++)extra={nested:extra};oversized.verification.module_verification.extra=extra;assert.throws(()=>parseChange(Buffer.from(canonical(oversized)),'counter',body.value.mutation_id),/CM_CHANGE_INVALID/);
}));
test('recording rejects owner/run/store/proposal/knowledge/PID pins and missing/corrupt durable receipts',()=>temporary(d=>{
 const p=createAuditFixture(d),before=auditStoreRoot(p);assert.throws(()=>verifyRecordingRun(p.prepared.run,'0'.repeat(64),p.file,'counter'),e=>e.localStage==='NOT_COMMITTED');assert.throws(()=>verifyRecordingRun(p.prepared.run,p.prepared.run_sha256,p.file,'other'),e=>e.localStage==='NOT_COMMITTED');
 const proposal=structuredClone(p.proposal);proposal.knowledge_revision='0'.repeat(64);writeAuditFixture(p.file,proposal);assert.throws(()=>record(p),e=>e.localStage==='NOT_COMMITTED');writeAuditFixture(p.file,p.proposal);assert.deepEqual(auditStoreRoot(p),before);
 const first=record(p),receipt=localReceiptPath(p,first.receipt.mutation_id),raw=fs.readFileSync(receipt);fs.unlinkSync(receipt);assert.throws(()=>record(p),e=>e.localStage==='NOT_COMMITTED'&&/ROOT_RECEIPT_MISMATCH/.test(e.message));fs.writeFileSync(receipt,'corrupt test data');assert.throws(()=>record(p),e=>e.localStage==='NOT_COMMITTED'&&/RECEIPT_CORRUPT/.test(e.message));fs.writeFileSync(receipt,raw);assert.equal(record(p).receipt.receipt_id,first.receipt.receipt_id);
 const wrapper=path.join(p.runDirectory,'store-admission.json'),wrapped=load(wrapper,5242880);wrapped.repository=path.join(d,'foreign');fs.chmodSync(wrapper,0o600);writeAuditFixture(wrapper,wrapped,false);assert.throws(()=>record(p),e=>e.localStage==='NOT_COMMITTED');
}));
