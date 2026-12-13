import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {root,canonical,sha,load} from '../scripts/common.mjs';
import {auditCLI,copyAuditToolkit} from '../scripts/tests/audit-fixture.mjs';
const fixture=()=>load(path.join(root,'docs/v2/state-evolution.fixture.json'),1000000);
function temporary(run){const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-evolution-test-')));try{return run(d);}finally{fs.rmSync(d,{recursive:true});}}
const write=(p,v,nl=true)=>{fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,canonical(v)+(nl?'\n':''));return sha(fs.readFileSync(p));};
function source(directory,v){write(path.join(directory,'modules.project.json'),v.manifest);write(path.join(directory,v.manifest.knowledge.path),v.knowledge,false);for(const pin of v.manifest.modules)write(path.join(directory,pin.path),v.modules[pin.name]);}
function setup(d){const f=fixture(),a=path.join(d,'base'),b=path.join(d,'candidate');source(a,f.base);source(b,f.add_field);const plan=path.join(d,'plan.json'),snapshot=path.join(d,'snapshot.json');write(plan,f.add_plan);write(snapshot,f.old_snapshot);return{f,a,b,plan,snapshot};}
const migrate=(p,opts)=>auditCLI(['state-migrate-v2',p.a,p.b,p.plan,sha(fs.readFileSync(p.plan)),p.snapshot,sha(fs.readFileSync(p.snapshot))],opts);
const good=r=>{assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.ok,true);assert.equal(r.source_snapshots_rechecked,true);assert.equal(r.input_bytes_rechecked,true);return r.result;};
function files(directory){const all=[];function visit(d){for(const e of fs.readdirSync(d,{withFileTypes:true})){const p=path.join(d,e.name);if(e.isDirectory())visit(p);else all.push([path.relative(directory,p),fs.readFileSync(p)]);}}visit(directory);return all;}
test('actual CLI analyzes, snapshots and converts private state without source/Git/store mutations',()=>temporary(d=>{
 const p=setup(d),before=files(d),analysis=good(auditCLI(['evolution-analyze-v2',p.a,p.b]));assert.deepEqual(analysis.interface_delta,p.f.add_interface_delta);assert.equal(analysis.behavioral_compatibility,'NOT_PROVEN');
 const state=path.join(d,'state.json'),digest=write(state,p.f.old_snapshot.state),snapshot=good(auditCLI(['state-snapshot-v2',p.a,state,digest]));assert.deepEqual(snapshot,p.f.old_snapshot);
 const migrated=good(migrate(p));assert.deepEqual(migrated.snapshot,p.f.add_snapshot);assert.equal(migrated.plan_id,sha(canonical(p.f.add_plan)));assert.equal(migrated.source_applied,false);assert.equal(migrated.runtime_checkpoint_restored,false);assert.deepEqual(migrated.rule_checks,[{rule_id:'rule.value-limit',before_holds:true,after_holds:true}]);assert.deepEqual(good(migrate(p)),migrated);
 fs.unlinkSync(state);assert.deepEqual(files(d),before);assert.equal(fs.existsSync(path.join(p.a,'.git')),false);assert.equal(fs.existsSync(path.join(p.a,'.clickstack')),false);
 source(p.b,p.f.same_interface);write(p.plan,p.f.same_plan);assert.deepEqual(good(migrate(p)).snapshot,p.f.same_snapshot);
}));
test('actual CLI rejects false rules, self-consistent tampered snapshots, partial files and unsupported patches',()=>temporary(d=>{
 const p=setup(d);for(const change of [s=>s.state.value=5,s=>delete s.state.epoch,s=>s.state.extra=0,s=>s.state.value=true,s=>s.project_root='0'.repeat(64),s=>s.project_id='other']){
  const s=structuredClone(p.f.old_snapshot);change(s);const {snapshot_id,...body}=s;s.snapshot_id=sha(canonical(body));write(p.snapshot,s);const before=files(d),r=migrate(p);assert.equal(r.exit,1);assert.equal(r.result,undefined);assert.deepEqual(files(d),before);
 }
 fs.writeFileSync(p.snapshot,canonical(p.f.old_snapshot).slice(0,-1));assert.equal(migrate(p).exit,1);write(p.snapshot,p.f.old_snapshot);
 const c=structuredClone(p.f.add_field);c.modules['operation.000'].body.transactions[0].steps[1].by.value=2;for(const pin of c.manifest.modules)pin.sha256=sha(canonical(c.modules[pin.name])+'\n');source(p.b,c);const a=good(auditCLI(['evolution-analyze-v2',p.a,p.b]));write(p.plan,{...p.f.add_plan,candidate_project_root:a.candidate_project_root,interface_delta_sha256:a.interface_delta_sha256});assert.match(migrate(p).error,/PE_INVALID/);
}));
test('owner raw pins, canonical files, symlinks and bounded inputs are checked before conversion',()=>temporary(d=>{
 const p=setup(d),before=files(d);const r=auditCLI(['state-migrate-v2',p.a,p.b,p.plan,'0'.repeat(64),p.snapshot,sha(fs.readFileSync(p.snapshot))]);assert.equal(r.error,'PE_CLI_INPUT_PIN');assert.deepEqual(files(d),before);
 const state=path.join(d,'state.json');fs.writeFileSync(state,' '.repeat(1048578));assert.equal(auditCLI(['state-snapshot-v2',p.a,state,sha(fs.readFileSync(state))]).exit,1);
 fs.renameSync(p.plan,p.plan+'.real');fs.symlinkSync('plan.json.real',p.plan);assert.equal(migrate(p).exit,1);assert.ok(fs.lstatSync(p.plan).isSymbolicLink());
}));
function controlled(d,change){
 const copy=copyAuditToolkit(d);fs.copyFileSync(path.join(root,'tools/project-authoring/evolution.mjs'),path.join(copy,'tools/project-authoring/evolution.mjs'));
 const p=setup(d),host=path.join(d,'controlled-host.py'),native=path.join(root,'target/release/clickstack-project-authoring');
 fs.writeFileSync(host,`#!/usr/bin/env python3\nimport subprocess,sys,json,hashlib\nr=subprocess.run([${JSON.stringify(native)}]+sys.argv[1:],input=sys.stdin.buffer.read(),capture_output=True)\nif sys.argv[1]=='state-migrate' and r.returncode==0:\n${change(p)}\nsys.stdout.buffer.write(r.stdout);sys.stderr.buffer.write(r.stderr);sys.exit(r.returncode)\n`,{mode:0o700});
 const cf=path.join(copy,'.clickstack/project-toolchain.json'),cfg=load(cf);cfg.host={path:host,sha256:sha(fs.readFileSync(host))};write(cf,cfg);return{p,copy};
}
test('actual post-host snapshot input drift is rejected with the external write preserved',()=>temporary(d=>{
 const {p,copy}=controlled(d,p=>` open(${JSON.stringify(p.snapshot)},'ab').write(b' ')`),r=migrate(p,{toolRoot:copy});assert.equal(r.exit,1);assert.equal(r.error,'PE_CLI_INPUT_CHANGED');assert.equal(r.result,undefined);assert.ok(fs.readFileSync(p.snapshot).toString().endsWith('\n '));
}));
test('actual post-host candidate source drift refuses a migration result without reversing the external change',()=>temporary(d=>{
 const {p,copy}=controlled(d,p=>` def enc(v):return json.dumps(v,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()\n f=${JSON.stringify(path.join(p.b,'knowledge/project.json'))}\n k=json.load(open(f));k['decisions'][0]['reason']='external evolution source drift';raw=enc(k);open(f,'wb').write(raw)\n f=${JSON.stringify(path.join(p.b,'modules.project.json'))}\n m=json.load(open(f));m['knowledge']['sha256']=hashlib.sha256(raw).hexdigest();open(f,'wb').write(enc(m)+b'\\n')`),r=migrate(p,{toolRoot:copy});assert.equal(r.exit,1);assert.equal(r.error,'PE_CLI_STALE_SOURCE');assert.equal(r.result,undefined);assert.equal(load(path.join(p.b,'knowledge/project.json')).decisions[0].reason,'external evolution source drift');
}));
