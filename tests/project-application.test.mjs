import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
import {root,canonical,sha,load,gitEnv} from '../scripts/common.mjs';
import {snapshotProject} from '../tools/project-authoring/source.mjs';
import {taskAnchor} from '../tools/project-authoring/task-anchor.mjs';
const native=path.join(root,'target/release/clickstack-project-authoring');
const write=(file,value,newline=true)=>fs.writeFileSync(file,canonical(value)+(newline?'\n':''));
function cli(args,{toolRoot=root,env={}}={}){
 if(args[0]==='prepare-v2'&&args.length===3)args=[...args,taskAnchor(snapshotProject(args[1]).source,load(path.join(args[1],args[2])))];
 if(args[0]==='apply-v2'&&args.length===4)args=[...args,load(args[1]).operator_task_anchor_sha256];
 const r=spawnSync(process.execPath,[path.join(toolRoot,'bin/clickstack.mjs'),...args],{env:{...gitEnv,...env},encoding:'utf8',timeout:300000,maxBuffer:6291456});
 assert.ifError(r.error);assert.equal(r.stderr,'');return{exit:r.status,...JSON.parse(r.stdout)};
}
function success(args,options){const r=cli(args,options);assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.ok,true);return r;}
function git(app,args){return execFileSync('git',['--literal-pathspecs','-c','core.hooksPath=/dev/null',...args],{cwd:app,env:{...gitEnv,GIT_OPTIONAL_LOCKS:'0'},encoding:'utf8'}).trimEnd();}
function commit(app,message){git(app,['-c','user.name=Test','-c','user.email=test@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m',message]);}
function temporary(prefix,run){const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),prefix)));try{return run(dir);}finally{fs.rmSync(dir,{recursive:true});}}
function project(dir,{toolRoot=root,configure=()=>{}}={}){
 const app=path.join(dir,'app');success(['init-v2',app,'counter'],{toolRoot});
 const manifest=load(path.join(app,'modules.project.json'));
 const modules=Object.fromEntries(manifest.modules.map(p=>[p.name,load(path.join(app,p.path))]));
 modules.entry.body.privacy.fields['state.value']='PRIVATE';modules.view.body.projections[0].fields.value={kind:'const',type:'Count',value:0};
 const task={id:'apply-rule',task:'Change the private increment and retain the accepted linked limit.',scope:['operation.000'],targets:[{section:'transactions',id:'counter.advance'}],
  profile:{id:'private-rule-application',scenarios:[{id:'advance',operations:[{kind:'command',command_id:'counter.advance',event_id:'advance',expected_state_version:0,input:{}}],expected:{ok:true,projection:{value:0,finished:false,epoch:0,table_closed:false}}}]}};
 configure({app,manifest,modules,task});
 for(const pin of manifest.modules){const bytes=canonical(modules[pin.name])+'\n';fs.writeFileSync(path.join(app,pin.path),bytes);pin.sha256=sha(bytes);}
 write(path.join(app,'modules.project.json'),manifest);write(path.join(app,'tasks/private-rule.json'),task);
 fs.writeFileSync(path.join(app,'notes.txt'),'original\n');git(app,['add','modules','modules.project.json','tasks/private-rule.json','notes.txt']);commit(app,'Freeze private-state application task');
 fs.writeFileSync(path.join(app,'notes.txt'),'user dirty work\n');fs.writeFileSync(path.join(app,'staged.txt'),'user staged work\n');git(app,['add','staged.txt']);
 const prepared=success(['prepare-v2',app,'tasks/private-rule.json'],{toolRoot}),directory=path.dirname(prepared.run),store=path.join(directory,'repository');
 const proposal=load(prepared.proposal_template);proposal.plan.operations[0].replacement.steps.find(s=>s.kind==='increment_checked').by.value=2;
 const file=path.join(app,'proposal.json');write(file,proposal);
 return{app,prepared,directory,store,file,proposal,toolRoot};
}
const apply=(p,env={})=>cli(['apply-v2',p.prepared.run,p.prepared.run_sha256,p.file],{toolRoot:p.toolRoot,env});
const storeRoot=p=>fs.readFileSync(path.join(p.store,'state/root'));
const receiptFile=(p,id)=>path.join(p.store,'receipts',id.slice(0,2),id.slice(2));
function sourceBytes(p){const m=load(path.join(p.app,'modules.project.json'));return new Map(['modules.project.json',m.knowledge.path,...m.modules.map(x=>x.path)].map(f=>[f,fs.readFileSync(path.join(p.app,f))]));}
function copyToolkit(dir){
 const copy=path.join(dir,'toolkit');
 for(const f of ['bin/clickstack.mjs','scripts/common.mjs','tools/modules/source.mjs','tools/modules/file_io.py','tools/project-authoring/source.mjs','tools/project-authoring/task-anchor.mjs','tools/project-authoring/workflow.mjs','tools/project-authoring/common.mjs','tools/project-authoring/application.mjs','docs/v2/project-source.fixture.json','examples/increment-by-two.json','templates/AGENTS-v2.md','.clickstack/project-toolchain.json']){
  const target=path.join(copy,f);fs.mkdirSync(path.dirname(target),{recursive:true});fs.copyFileSync(path.join(root,f),target);
 }fs.writeFileSync(path.join(copy,'package.json'),'{"type":"module"}');return copy;
}
test('actual v2 application stages checked private-state source and preserves unrelated work and exact receipt retry',()=>temporary('clickstack-apply-v2-',dir=>{
 const p=project(dir),before=sourceBytes(p),head=git(p.app,['rev-parse','HEAD']);
 const result=apply(p,{GIT_DIR:path.join(dir,'wrong.git'),GIT_INDEX_FILE:path.join(dir,'wrong-index'),GIT_WORK_TREE:dir});assert.equal(result.exit,0,JSON.stringify(result));
 assert.equal(result.result,'APPLIED');assert.equal(result.staging_status,'STAGED');assert.equal(result.proof_level,'PROJECT_VERIFIED_CANDIDATE_COMMIT');assert.equal(result.rule_proof_level,'SCENARIO_TRANSITION_RULE_CHECKS');assert.deepEqual(result.changed_modules,['operation.000']);
 assert.equal(git(p.app,['rev-parse','HEAD']),head);assert.equal(fs.readFileSync(path.join(p.app,'notes.txt'),'utf8'),'user dirty work\n');assert.equal(git(p.app,['show',':staged.txt']),'user staged work');
 assert.equal(git(p.app,['diff','--cached','--name-only']),'modules.project.json\nmodules/operation.000.json\nstaged.txt');
 assert.deepEqual(fs.readFileSync(path.join(p.app,'knowledge/project.json')),before.get('knowledge/project.json'));
 assert.equal(sha(fs.readFileSync(receiptFile(p,result.mutation_id))),result.receipt_id);
 const receipt=load(receiptFile(p,result.mutation_id),294912);assert.deepEqual(receipt.verification.rule_check.rule_ids,['rule.value-limit']);assert.equal(receipt.verification.rule_check.execution.semantic_trace_sha256,receipt.verification.rule_check.execution.original_semantic_trace_sha256);
 assert.equal(load(path.join(p.store,'state/root')).root.value,result.project_root);
 const index=fs.readFileSync(path.join(p.app,'.git/index')),after=sourceBytes(p),repeated=apply(p);assert.equal(repeated.exit,0,JSON.stringify(repeated));assert.equal(repeated.result,'ALREADY_APPLIED');assert.equal(repeated.receipt_id,result.receipt_id);assert.equal(repeated.mutation_id,result.mutation_id);
 assert.deepEqual(fs.readFileSync(path.join(p.app,'.git/index')),index);assert.deepEqual(sourceBytes(p),after);assert.equal(sha(fs.readFileSync(result.patch)),result.patch_sha256);
}));
test('hidden rule violation cannot advance a store or source/index even with an exported PASS file',()=>temporary('clickstack-apply-rule-',dir=>{
 const p=project(dir);p.proposal.plan.operations[0].replacement.steps.find(s=>s.kind==='increment_checked').by.value=5;write(p.file,p.proposal);
 write(path.join(p.directory,'applied.json'),{ok:true,result:'APPLIED'});
 const before=sourceBytes(p),index=fs.readFileSync(path.join(p.app,'.git/index')),rootBefore=storeRoot(p),r=apply(p);
 assert.equal(r.exit,1);assert.equal(r.stage,'NO_LOCAL_COMMIT');assert.match(r.error,/PA_RULE_VIOLATION/);
 assert.deepEqual(sourceBytes(p),before);assert.deepEqual(storeRoot(p),rootBefore);assert.deepEqual(fs.readFileSync(path.join(p.app,'.git/index')),index);
}));
test('application refuses changed run, store, source, index, Git identity and frozen proposal bindings before persistence',()=>temporary('clickstack-apply-pins-',dir=>{
 const cases=[
  ['run-hash',p=>{p.prepared.run_sha256='0'.repeat(64);}],
  ['store-path',p=>{const f=path.join(p.directory,'store-admission.json'),v=load(f,5242880);v.repository=path.join(dir,'foreign');fs.chmodSync(f,0o600);write(f,v,false);}],
  ['source',p=>{fs.appendFileSync(path.join(p.app,'modules/operation.000.json'),' ');}],
  ['inode',p=>{const f=path.join(p.app,'modules.project.json');fs.copyFileSync(f,f+'.temporary');fs.renameSync(f+'.temporary',f);}],
  ['knowledge-symlink',p=>{const f=path.join(p.app,'knowledge/project.json');fs.renameSync(f,f+'.original');fs.symlinkSync('project.json.original',f);}],
  ['store-symlink',p=>{const f=path.join(p.directory,'store-admission.json');fs.renameSync(f,f+'.original');fs.symlinkSync('store-admission.json.original',f);}],
  ['proposal-symlink',p=>{fs.renameSync(p.file,p.file+'.original');fs.symlinkSync(p.file+'.original',p.file);}],
  ['index',p=>git(p.app,['update-index','--chmod=+x','--','knowledge/project.json'])],
  ['branch',p=>git(p.app,['switch','--quiet','-c','changed'])],
  ['head',p=>{fs.writeFileSync(path.join(p.app,'new-note'),'new');git(p.app,['add','new-note']);commit(p.app,'Change HEAD');}],
  ['proposal-preparation',p=>{p.proposal.preparation_id='0'.repeat(64);write(p.file,p.proposal);}],
  ['proposal-knowledge',p=>{p.proposal.knowledge_revision='0'.repeat(64);write(p.file,p.proposal);}],
  ['host-pin',p=>{const v=load(p.prepared.run);v.host.sha256='0'.repeat(64);write(p.prepared.run,v);p.prepared.run_sha256=sha(fs.readFileSync(p.prepared.run));}],
 ];
 for(const[name,change]of cases){const local=path.join(dir,name);fs.mkdirSync(local);const p=project(local);change(p);const before=storeRoot(p),r=apply(p);assert.equal(r.exit,1,name+':'+JSON.stringify(r));assert.equal(r.stage,'NO_LOCAL_COMMIT',name);assert.deepEqual(storeRoot(p),before,name);}
}));
function controlledToolkit(dir){
 const copy=copyToolkit(dir),file=path.join(dir,'controlled-host.py');
 fs.writeFileSync(file,`#!/usr/bin/env python3\nimport json,os,subprocess,sys\nr=subprocess.run([${JSON.stringify(native)}]+sys.argv[1:],input=sys.stdin.buffer.read(),capture_output=True)\nif sys.argv[1]=='commit' and r.returncode==0:\n app=os.environ.get('CLICKSTACK_TEST_PROJECT')\n fault=os.environ.get('CLICKSTACK_TEST_FAULT')\n if fault=='index-lock':\n  with open(app+'/.git/index.lock','xb') as f:f.write(b'test-owned lock')\n if fault=='local-io-response':\n  print(json.dumps(dict(ok=False,diagnostic=dict(code='PA_STORE_COMMIT',detail='injected ambiguous I/O response after actual commit',cause_code='IO_ERROR'))))\n  sys.exit(1)\n if fault=='knowledge':\n  with open(app+'/knowledge/project.json','ab') as f:f.write(b' ')\nsys.stdout.buffer.write(r.stdout)\nsys.stderr.buffer.write(r.stderr)\nsys.exit(r.returncode)\n`,{mode:0o700});
 const configFile=path.join(copy,'.clickstack/project-toolchain.json'),config=load(configFile);config.host={path:file,sha256:sha(fs.readFileSync(file))};write(configFile,config);return copy;
}
test('durable local commit followed by a real Git lock failure resumes from the intact base on exact retry',()=>temporary('clickstack-apply-retry-',dir=>{
 const copy=controlledToolkit(dir),p=project(dir,{toolRoot:copy}),before=sourceBytes(p);
 const r=apply(p,{CLICKSTACK_TEST_PROJECT:p.app,CLICKSTACK_TEST_FAULT:'index-lock'});assert.equal(r.exit,1);assert.equal(r.stage,'LOCAL_COMMITTED_GIT_PENDING',JSON.stringify(r));assert.ok(r.local_receipt);assert.deepEqual(sourceBytes(p),before);
 assert.equal(load(path.join(p.store,'state/root')).root.value,r.local_receipt.resulting_root.value);fs.unlinkSync(path.join(p.app,'.git/index.lock'));
 const finished=apply(p);assert.equal(finished.exit,0,JSON.stringify(finished));assert.equal(finished.result,'APPLIED');assert.equal(finished.receipt_id,r.local_receipt.receipt_id);
}));
test('post-qualification source drift preserves the external change and reports the already committed local receipt',()=>temporary('clickstack-apply-drift-',dir=>{
 const copy=controlledToolkit(dir),p=project(dir,{toolRoot:copy}),before=fs.readFileSync(path.join(p.app,'modules/operation.000.json'));
 const r=apply(p,{CLICKSTACK_TEST_PROJECT:p.app,CLICKSTACK_TEST_FAULT:'knowledge'});assert.equal(r.exit,1);assert.equal(r.stage,'LOCAL_COMMITTED_GIT_PENDING');assert.ok(r.local_receipt);assert.deepEqual(fs.readFileSync(path.join(p.app,'modules/operation.000.json')),before);assert.equal(fs.readFileSync(path.join(p.app,'knowledge/project.json')).at(-1),32);
}));
test('an uncertain Git response reconciles by actual staged candidate on an exact retry',()=>temporary('clickstack-apply-git-unknown-',dir=>{
 const p=project(dir),bin=path.join(dir,'bin');fs.mkdirSync(bin);const realGit=execFileSync('which',['git'],{encoding:'utf8'}).trim();
 fs.writeFileSync(path.join(bin,'git'),`#!/usr/bin/env python3\nimport subprocess,sys\na=sys.argv[1:]\nr=subprocess.run([${JSON.stringify(realGit)}]+a,input=sys.stdin.buffer.read(),capture_output=True)\nsys.stdout.buffer.write(r.stdout)\nsys.stderr.buffer.write(r.stderr)\nsys.exit(1 if r.returncode==0 and 'apply' in a and '--check' not in a else r.returncode)\n`,{mode:0o700});
 const r=apply(p,{PATH:bin+path.delimiter+process.env.PATH});assert.equal(r.exit,1);assert.equal(r.stage,'GIT_OUTCOME_UNKNOWN');assert.ok(r.local_receipt);
 const replay=apply(p);assert.equal(replay.exit,0,JSON.stringify(replay));assert.equal(replay.result,'ALREADY_APPLIED');assert.equal(replay.receipt_id,r.local_receipt.receipt_id);
}));
test('staged audit export failure never pretends staging was rolled back and exact retry writes real audit data',()=>temporary('clickstack-apply-export-',dir=>{
 const p=project(dir);fs.writeFileSync(path.join(p.directory,'candidate.patch'),'conflicting test audit');
 const r=apply(p);assert.equal(r.exit,1);assert.equal(r.stage,'STAGED_AUDIT_PENDING');assert.ok(r.local_receipt);assert.match(git(p.app,['diff','--cached','--name-only']),/modules\/operation.000.json/);
 fs.unlinkSync(path.join(p.directory,'candidate.patch'));const replay=apply(p);assert.equal(replay.exit,0,JSON.stringify(replay));assert.equal(replay.result,'ALREADY_APPLIED');assert.equal(replay.receipt_id,r.local_receipt.receipt_id);
}));
test('a depth64 preparation survives the depth65 wrapper, real qualification and recorded receipt application',()=>temporary('clickstack-apply-depth-',dir=>{
 const p=project(dir,{configure:({task})=>{let input=0;for(let i=0;i<57;i++)input={a:input};task.profile.scenarios.push({id:'bad-deep-input',operations:[{kind:'command',command_id:'counter.advance',event_id:'deep',expected_state_version:0,input:{unexpected:input}}],expected:{ok:false,error_code:'CL_TYPE_MISMATCH'}});}});
 const r=apply(p);assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.scenarios,2);const replay=apply(p);assert.equal(replay.exit,0,JSON.stringify(replay));assert.equal(replay.receipt_id,r.receipt_id);
}));

test('current candidate with a missing or corrupt durable receipt cannot replay or rewrite source',()=>temporary('clickstack-apply-receipt-',dir=>{
 const p=project(dir),first=apply(p);assert.equal(first.exit,0,JSON.stringify(first));const file=receiptFile(p,first.mutation_id),raw=fs.readFileSync(file),before=sourceBytes(p),index=fs.readFileSync(path.join(p.app,'.git/index'));
 fs.unlinkSync(file);let r=apply(p);assert.equal(r.exit,1);assert.equal(r.stage,'NO_LOCAL_COMMIT');assert.match(r.error,/ROOT_RECEIPT_MISMATCH/);
 fs.writeFileSync(file,'corrupt test audit');r=apply(p);assert.equal(r.exit,1);assert.equal(r.stage,'NO_LOCAL_COMMIT');assert.match(r.error,/RECEIPT_CORRUPT/);
 assert.deepEqual(sourceBytes(p),before);assert.deepEqual(fs.readFileSync(path.join(p.app,'.git/index')),index);
 fs.writeFileSync(file,raw);r=apply(p);assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.receipt_id,first.receipt_id);
}));
test('native store actions enforce the separate pinned canonical wrapper and original project membership',()=>temporary('clickstack-store-wire-',dir=>{
 const p=project(dir),original=load(path.join(p.directory,'store-admission.json'),5242880),before=storeRoot(p);
 function host(action,value,pin){const file=path.join(dir,'wrapper.json');write(file,value,false);const raw=fs.readFileSync(file);const r=spawnSync(native,[action,file,pin??sha(raw),'--test-only'],{env:gitEnv,input:canonical(p.proposal),encoding:'utf8',timeout:30000,maxBuffer:6291456});assert.ifError(r.error);assert.equal(r.stderr,'');return{exit:r.status,...JSON.parse(r.stdout)};}
 const read=host('read',original);assert.equal(read.exit,0,JSON.stringify(read));assert.equal(read.payload.domain,'clickstack.project-source');
 const init=host('init',original);assert.equal(init.exit,0,JSON.stringify(init));assert.equal(init.payload.receipt.proof_level,'INITIAL_PROJECT_ADMISSIBLE');assert.equal(init.payload.receipt.replayed,true);
 assert.equal(host('init',original,'0'.repeat(64)).diagnostic.code,'PA_ADMISSION_PIN');
 for(const mutate of [v=>{v.domain='clickstack.project-admission';},v=>{v.schema_version=2;},v=>{v.extra=true;},v=>{v.preparation.project_id='other';},v=>{v.preparation.source.knowledge.decisions[0].reason='tampered';},v=>{v.preparation.toolchain.native.sha256='0'.repeat(64);}]){
  const value=structuredClone(original);mutate(value);const r=host('init',value);assert.equal(r.exit,1,JSON.stringify(r));assert.deepEqual(storeRoot(p),before);
 }
}));

test('ambiguous local I/O acknowledgement after an actual commit remains UNKNOWN until an exact verified retry',()=>temporary('clickstack-apply-local-unknown-',dir=>{
 const copy=controlledToolkit(dir),p=project(dir,{toolRoot:copy}),before=sourceBytes(p),rootBefore=storeRoot(p);
 const r=apply(p,{CLICKSTACK_TEST_PROJECT:p.app,CLICKSTACK_TEST_FAULT:'local-io-response'});assert.equal(r.exit,1);assert.equal(r.stage,'LOCAL_OUTCOME_UNKNOWN',JSON.stringify(r));assert.equal(Object.hasOwn(r,'local_receipt'),false);
 assert.deepEqual(sourceBytes(p),before);assert.notDeepEqual(storeRoot(p),rootBefore);
 const finished=apply(p);assert.equal(finished.exit,0,JSON.stringify(finished));assert.equal(finished.result,'APPLIED');assert.equal(load(path.join(p.store,'state/root')).root.value,finished.project_root);
}));
