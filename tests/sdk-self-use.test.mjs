import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
import {root,canonical,sha,load,gitEnv} from '../scripts/common.mjs';
const write=(file,value,lf=true)=>fs.writeFileSync(file,canonical(value)+(lf?'\n':''));
function git(dir,args){return execFileSync('git',['--literal-pathspecs','-c','core.hooksPath=/dev/null',...args],{cwd:dir,env:gitEnv,encoding:'utf8'}).trimEnd();}
function cli(dir,args=[],env={},entry='context.mjs'){const r=spawnSync(process.execPath,[path.join(dir,'tools/self',entry),...args],{encoding:'utf8',env:{...gitEnv,...env},timeout:30000,maxBuffer:2097152});assert.ifError(r.error);assert.equal(r.stderr,'');return{exit:r.status,...JSON.parse(r.stdout)};}
function temporary(run){const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-sdk-self-test-')));try{return run(d);}finally{fs.rmSync(d,{recursive:true});}}
function fixture(dir){
 const bindings=load(path.join(root,'self/bindings.json'));
 const files=new Set(['scripts/common.mjs','tools/modules/source.mjs','tools/modules/file_io.py','tools/project-authoring/source.mjs','tools/project-authoring/common.mjs','tools/project-authoring/views.mjs','tools/self/source.mjs','tools/self/context.mjs','tools/self/handoff.mjs','self/bindings.json','self/current-task.json']);
 const manifest=load(path.join(root,'self/project/modules.project.json'));
 for(const f of ['modules.project.json',manifest.knowledge.path,...manifest.modules.map(p=>p.path)])files.add('self/project/'+f);
 for(const c of bindings.components)for(const e of c.evidence)files.add(e.path);
 for(const f of files){const target=path.join(dir,f);fs.mkdirSync(path.dirname(target),{recursive:true});fs.copyFileSync(path.join(root,f),target);}
 fs.writeFileSync(path.join(dir,'package.json'),'{"type":"module"}');git(dir,['init','--quiet']);git(dir,['add','.']);
 git(dir,['-c','user.name=Test','-c','user.email=test@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m','Freeze own SDK knowledge fixture']);
 fs.mkdirSync(path.join(dir,'.clickstack'));fs.copyFileSync(path.join(root,'.clickstack/project-toolchain.json'),path.join(dir,'.clickstack/project-toolchain.json'));
 return bindings;
}
function snapshot(dir){return{head:git(dir,['rev-parse','HEAD']),index:fs.readFileSync(path.join(dir,'.git/index')),files:new Map(git(dir,['ls-files']).split('\n').map(f=>[f,fs.readFileSync(path.join(dir,f))]))};}
function repinModule(dir,name){const mf=path.join(dir,'self/project/modules.project.json'),m=load(mf),p=m.modules.find(p=>p.name===name);p.sha256=sha(fs.readFileSync(path.join(dir,'self/project',p.path)));write(mf,m);}
function repinBinding(dir,bindings){write(path.join(dir,'self/bindings.json'),bindings);const f=path.join(dir,'self/project/modules/view.json'),v=load(f);for(const c of bindings.components)v.body.projections.find(p=>p.id==='sdk.'+c.id).fields.binding_sha256.value=sha(canonical(c));write(f,v);repinModule(dir,'view');}
function repinKnowledge(dir,k){const f=path.join(dir,'self/project/knowledge/project.json');write(f,k,false);const mf=path.join(dir,'self/project/modules.project.json'),m=load(mf);m.knowledge.sha256=sha(fs.readFileSync(f));write(mf,m);}

test('actual native-backed self context recovers existing features in a new process and preserves unrelated native work',()=>temporary(d=>{
 const b=fixture(d);fs.writeFileSync(path.join(d,'unrelated.txt'),'native work\n');git(d,['add','unrelated.txt']);fs.writeFileSync(path.join(d,'unrelated.txt'),'dirty native work\n');
 const before=snapshot(d),all=cli(d,[],{GIT_DIR:path.join(d,'wrong'),GIT_INDEX_FILE:path.join(d,'wrong-index')});assert.equal(all.exit,0,JSON.stringify(all));
 assert.equal(all.authority,'SDK_KNOWLEDGE_DATA_ONLY');assert.equal(all.native_code_verified,false);assert.equal(all.release_authorized,false);assert.equal(all.source_bindings_rechecked,true);assert.equal(all.components.length,6);assert.equal(all.task_sha256,sha(fs.readFileSync(path.join(d,'self/current-task.json'))));
 assert.deepEqual(all.components.map(c=>c.id),b.components.map(c=>c.id));assert.match(all.components[0].decisions[0].reason,/already binds/);assert.match(all.components.find(c=>c.id==='knowledge').decisions.map(x=>x.reason).join(' '),/not an implemented general architecture-policy engine/);
 const focused=cli(d,['preparation']);assert.equal(focused.exit,0,JSON.stringify(focused));assert.equal(focused.components.length,1);assert.deepEqual(focused.components[0],all.components[0]);assert.equal(focused.knowledge_project_root,all.knowledge_project_root);assert.deepEqual(snapshot(d),before);assert.equal(fs.readFileSync(path.join(d,'unrelated.txt'),'utf8'),'dirty native work\n');
}));
test('stale source is rejected even outside the requested component; no successful partial context',()=>temporary(d=>{
 fixture(d);fs.appendFileSync(path.join(d,'docs/TEAM-MEMORY.md'),'\nChanged evidence\n');const before=snapshot(d),r=cli(d,['preparation']);assert.equal(r.exit,1);assert.equal(r.error,'SS_STALE_EVIDENCE');assert.equal(r.components,undefined);assert.deepEqual(snapshot(d),before);
}));
test('binding rows cannot be changed independently of the native-checked catalogue digest',()=>temporary(d=>{
 const b=fixture(d);b.components[0].evidence[0].sha256='0'.repeat(64);write(path.join(d,'self/bindings.json'),b);assert.equal(cli(d).error,'SS_STALE_EVIDENCE');
 b.components[0].evidence[0].sha256=sha(fs.readFileSync(path.join(d,b.components[0].evidence[0].path)));b.components[0].decision_ids.reverse();write(path.join(d,'self/bindings.json'),b);assert.equal(cli(d).error,'SS_BINDING_DIGEST');
}));
test('untracked, symbolic-link, unsafe path, missing file and unknown component inputs fail closed',()=>temporary(d=>{
 const b=fixture(d),file=b.components[0].evidence[0].path,full=path.join(d,file),raw=fs.readFileSync(full);
 git(d,['rm','--cached','--quiet',file]);assert.equal(cli(d).exit,1);git(d,['add',file]);
 fs.renameSync(full,full+'.original');fs.symlinkSync(full+'.original',full);assert.equal(cli(d).error,'SS_SYMLINK');fs.unlinkSync(full);fs.renameSync(full+'.original',full);
 fs.unlinkSync(full);assert.equal(cli(d).exit,1);fs.writeFileSync(full,raw);
 assert.equal(cli(d,['unknown']).error,'SS_UNKNOWN_COMPONENT');assert.equal(cli(d,['preparation','extra']).error,'SS_USAGE');
 b.components[0].evidence[0].path='../outside';write(path.join(d,'self/bindings.json'),b);assert.equal(cli(d).error,'SS_EVIDENCE');
}));
test('canonical schema, count and evidence budgets reject malformed metadata',()=>temporary(d=>{
 const original=fixture(d),file=path.join(d,'self/bindings.json');
 for(const value of [{...original,extra:1},{...original,components:Array(17).fill(original.components[0])},{...original,components:[{...original.components[0],status:'VERIFIED_RUST'}]}]){write(file,value);assert.equal(cli(d).exit,1);}
 write(file,original);fs.appendFileSync(file,' ');assert.equal(cli(d).error,'SS_CANONICAL');
 fs.writeFileSync(file,Buffer.alloc(262145));assert.equal(cli(d).error,'SS_RESOURCE');
}));
test('accepted decision coverage and node scope remain bound after syntactically valid metadata repinning',()=>temporary(d=>{
 const b=fixture(d),kf=path.join(d,'self/project/knowledge/project.json'),original=load(kf),k=structuredClone(original);
 k.decisions[0].scope={kind:'project'};repinKnowledge(d,k);assert.equal(cli(d).error,'SS_DECISION_SCOPE');repinKnowledge(d,original);
 b.components[0].decision_ids.pop();repinBinding(d,b);assert.equal(cli(d).error,'SS_DECISION_COVERAGE');
}));
test('current-task schema and captured task identity are explicit handoff data',()=>temporary(d=>{
 fixture(d);const f=path.join(d,'self/current-task.json'),t=load(f);t.status='COMPLETE_AND_DEPLOYED';write(f,t);assert.equal(cli(d).error,'SS_TASK');
 t.status='IN_PROGRESS';t.next_step='A newer explicit task handoff.';write(f,t);const r=cli(d,['preparation']);assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.task.next_step,t.next_step);assert.equal(r.task_sha256,sha(fs.readFileSync(f)));assert.equal(r.native_code_verified,false);
}));
test('actual post-native source or task drift is rejected rather than returning a stale complete response',()=>temporary(d=>{
 fixture(d);const configFile=path.join(d,'.clickstack/project-toolchain.json'),original=load(configFile),wrapper=path.join(d,'controlled-host.py');
 for(const relative of ['docs/TEAM-MEMORY.md','self/current-task.json']){
  const target=path.join(d,relative),before=fs.readFileSync(target);
  fs.writeFileSync(wrapper,`#!/usr/bin/env python3\nimport subprocess,sys\nr=subprocess.run([${JSON.stringify(original.host.path)}]+sys.argv[1:],capture_output=True,input=sys.stdin.buffer.read())\nif r.returncode==0 and sys.argv[1]=='view-source':\n with open(${JSON.stringify(target)},'ab') as f:f.write(b' ')\nsys.stdout.buffer.write(r.stdout)\nsys.stderr.buffer.write(r.stderr)\nsys.exit(r.returncode)\n`,{mode:0o700});
  const config=structuredClone(original);config.host={path:wrapper,sha256:sha(fs.readFileSync(wrapper))};write(configFile,config);
  const r=cli(d,['preparation']);assert.equal(r.exit,1);assert.equal(r.error,'SS_DRIFT');assert.equal(r.components,undefined);assert.equal(fs.readFileSync(target).at(-1),32);fs.writeFileSync(target,before);
 }
}));

test('agent handoff loads the current task and source-linked decisions at assignment time',()=>temporary(d=>{
 fixture(d);const before=snapshot(d),result=cli(d,['knowledge'],{},'handoff.mjs');
 assert.equal(result.exit,0,JSON.stringify(result));assert.equal(result.domain,'clickstack.sdk-agent-handoff');
 assert.equal(result.components.length,1);assert.equal(result.components[0].id,'knowledge');
 assert.equal(result.task_sha256,sha(fs.readFileSync(path.join(d,'self/current-task.json'))));
 assert.equal(result.authority,'SDK_KNOWLEDGE_DATA_ONLY');assert.equal(result.native_code_verified,false);
 assert.equal(result.release_authorized,false);assert.deepEqual(snapshot(d),before);
}));

test('agent handoff refuses stale source and unknown components without partial task data',()=>temporary(d=>{
 fixture(d);fs.appendFileSync(path.join(d,'docs/TEAM-MEMORY.md'),'\nstale\n');
 const stale=cli(d,['knowledge'],{},'handoff.mjs');assert.equal(stale.exit,1);
 assert.equal(stale.error,'SS_STALE_EVIDENCE');assert.equal(stale.task,undefined);
 assert.equal(cli(d,['unknown'],{},'handoff.mjs').exit,1);
}));
