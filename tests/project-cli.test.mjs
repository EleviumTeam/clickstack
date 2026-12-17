import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
import {root,canonical,sha,load,gitEnv} from '../scripts/common.mjs';
import {snapshotProject} from '../tools/project-authoring/source.mjs';
import {taskAnchor} from '../tools/project-authoring/task-anchor.mjs';
import {writeProjectTools} from '../tools/project-authoring/workflow.mjs';

const binary=path.join(root,'target/release/clickstack-project-authoring');
function cli(args,{toolRoot=root,env={}}={}){
 if(args[0]==='prepare-v2'&&args.length===3){let anchor='0'.repeat(64);try{anchor=taskAnchor(snapshotProject(args[1]).source,load(path.join(args[1],args[2])));}catch{}args=[...args,anchor];}
 if(args[0]==='apply-v2'&&args.length===4)args=[...args,load(args[1]).operator_task_anchor_sha256];
 const r=spawnSync(process.execPath,[path.join(toolRoot,'bin/clickstack.mjs'),...args],{env:{...gitEnv,...env},encoding:'utf8',timeout:30000,maxBuffer:2097152});
 assert.ifError(r.error);assert.equal(r.stderr,'');return{status:r.status,...JSON.parse(r.stdout)};
}
function success(args,options){const r=cli(args,options);assert.equal(r.status,0,JSON.stringify(r));assert.equal(r.ok,true);return r;}
function git(app,args){return execFileSync('git',['--literal-pathspecs','-c','core.hooksPath=/dev/null',...args],{cwd:app,env:{...gitEnv,GIT_OPTIONAL_LOCKS:'0'},encoding:'utf8'});}
function host(file,pin=sha(fs.readFileSync(file)),args=['prepare',file,pin,'--test-only']){
 const r=spawnSync(binary,args,{encoding:'utf8',timeout:30000,maxBuffer:2097152});
 assert.ifError(r.error);assert.equal(r.stderr,'');return{status:r.status,...JSON.parse(r.stdout)};
}
const write=(file,value,newline=true)=>fs.writeFileSync(file,canonical(value)+(newline?'\n':''));
test('new project tool config replaces link entries without overwriting their sentinel targets',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-config-links-')));
 try{
  const local=path.join(dir,'private');fs.mkdirSync(local,{mode:0o700});
  const sentinel=path.join(dir,'sentinel'),output=path.join(local,'project-toolchain.json');
  const before=Buffer.from('unrelated preserved data\n');fs.writeFileSync(sentinel,before);
  for(const kind of ['symlink','hardlink']){
   if(kind==='symlink')fs.symlinkSync(sentinel,output);else fs.linkSync(sentinel,output);
   const config={domain:'clickstack.project-tools',schema_version:2,example:kind};writeProjectTools(local,config);
   assert.deepEqual(fs.readFileSync(sentinel),before,kind);
   assert.equal(fs.lstatSync(output).isSymbolicLink(),false);assert.equal(fs.statSync(output).nlink,1);
   assert.equal(fs.statSync(output).mode&0o777,0o600);assert.deepEqual(load(output),config);
   fs.unlinkSync(output);
  }
  assert.deepEqual(fs.readdirSync(local),[]);
 }finally{fs.rmSync(dir,{recursive:true});}
});
function changeKnowledge(app,mutate,{newline=false}={}){
 const file=path.join(app,'knowledge/project.json'),knowledge=load(file);mutate(knowledge);write(file,knowledge,newline);
 const manifest=load(path.join(app,'modules.project.json'));manifest.knowledge.sha256=sha(fs.readFileSync(file));write(path.join(app,'modules.project.json'),manifest);
}

test('actual v2 preparation freezes source and complete knowledge while preserving Git and unrelated work',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-cli-v2-')));
 try{
  const app=path.join(dir,'app');success(['init-v2',app,'example-project']);
  fs.writeFileSync(path.join(app,'notes.txt'),'original\n');git(app,['add','notes.txt']);
  git(app,['-c','user.name=Test','-c','user.email=test@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m','Add unrelated notes']);
  fs.writeFileSync(path.join(app,'notes.txt'),'user dirty work\n');fs.writeFileSync(path.join(app,'staged.txt'),'user staged work\n');git(app,['add','staged.txt']);
  fs.writeFileSync(path.join(app,'untracked.txt'),'user untracked work\n');
  const snapshot=snapshotProject(app),indexFile=path.join(app,'.git/index'),before=fs.readFileSync(indexFile);
  const prepared=success(['prepare-v2',app,'tasks/increment-by-two.json'],{env:{GIT_DIR:path.join(dir,'wrong.git'),GIT_INDEX_FILE:path.join(dir,'wrong-index'),GIT_WORK_TREE:dir,GIT_OPTIONAL_LOCKS:'1'}});
  assert.equal(prepared.result,'PREPARED_NOT_APPLIED');assert.equal(prepared.apply_supported,true);assert.equal(prepared.apply_argv[2],'apply-v2');
  const run=load(prepared.run),context=load(prepared.context),template=load(prepared.proposal_template);
  assert.equal(sha(fs.readFileSync(prepared.run)),prepared.run_sha256);
  assert.equal(run.status,'PREPARED_NOT_APPLIED');assert.equal(run.project_id,'example-project');
  assert.equal(run.project_root,snapshot.projectRoot);assert.equal(run.preparation_id,sha(canonical(context)));
  assert.equal(context.knowledge_context.complete,true);assert.equal(context.knowledge_context.mandatory_rules[0].id,'rule.value-limit');
  assert.match(context.knowledge_context.decisions[0].reason,/limits value to four/);
  assert.equal(template.project_root,run.project_root);assert.equal(template.preparation_id,run.preparation_id);
  assert.equal(template.knowledge_revision,run.knowledge_revision);
  const admission=path.join(path.dirname(prepared.run),'admission.json');
  assert.equal(fs.statSync(admission).mode&0o777,0o400);
  const native=host(admission);assert.equal(native.status,0,JSON.stringify(native));assert.deepEqual(native.payload.context,context);assert.deepEqual(native.payload.proposal_template,template);
  assert.deepEqual(fs.readFileSync(indexFile),before);
  for(const[file,bytes]of snapshot.fileBytes)assert.deepEqual(fs.readFileSync(path.join(app,file)),bytes);
  assert.equal(fs.readFileSync(path.join(app,'notes.txt'),'utf8'),'user dirty work\n');
  assert.equal(git(app,['show',':staged.txt']),'user staged work\n');
  assert.equal(fs.readFileSync(path.join(app,'untracked.txt'),'utf8'),'user untracked work\n');
  assert.equal(fs.existsSync(path.join(path.dirname(prepared.run),'repository')),true);assert.equal(load(path.join(path.dirname(prepared.run),'init.json')).receipt.proof_level,'INITIAL_PROJECT_ADMISSIBLE');
  const again=success(['prepare-v2',app,'tasks/increment-by-two.json']);assert.equal(again.preparation_id,prepared.preparation_id);assert.notEqual(again.run,prepared.run);
  assert.notEqual(cli(['init-v2',app,'example-project']).status,0);assert.deepEqual(fs.readFileSync(path.join(app,'modules.project.json')),snapshot.fileBytes.get('modules.project.json'));
  assert.notEqual(cli(['init-v2',path.join(dir,'invalid'),'../invalid']).status,0);assert.equal(fs.existsSync(path.join(dir,'invalid')),false);
  assert.ok(fs.readFileSync(path.join(app,'AGENTS.md'),'utf8').includes(path.join(root,'bin/clickstack.mjs')));
 }finally{fs.rmSync(dir,{recursive:true});}
});

test('v2 preparation refuses tampered, noncanonical, unsafe and untracked source inputs',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-cli-negative-')));
 try{
  const base=path.join(dir,'baseline');success(['init-v2',base,'counter']);
  const cases=[
   ['tampered-knowledge',app=>{const f=path.join(app,'knowledge/project.json'),v=load(f);v.decisions[0].reason='Tampered';write(f,v,false);},'PA_CLI_KNOWLEDGE_PIN'],
   ['knowledge-newline',app=>changeKnowledge(app,k=>k,{newline:true}),'MOD_CANONICAL'],
   ['untracked-knowledge',app=>git(app,['rm','--cached','--quiet','knowledge/project.json']),'PA_CLI_INDEX_MODE'],
   ['dirty-knowledge',app=>changeKnowledge(app,k=>{k.decisions[0].reason='Changed';}),'PA_CLI_INDEX_CONTENT'],
   ['staged-knowledge',app=>{changeKnowledge(app,k=>{k.decisions[0].reason='Changed';});git(app,['add','modules.project.json','knowledge/project.json']);},'PA_CLI_DIRTY_SOURCE'],
   ['executable-index',app=>git(app,['update-index','--chmod=+x','--','knowledge/project.json']),'PA_CLI_INDEX_MODE'],
   ['symlink',app=>{const f=path.join(app,'knowledge/project.json');fs.renameSync(f,f+'.original');fs.symlinkSync('project.json.original',f);},'MOD_PATH'],
   ['fifo',app=>{const f=path.join(app,'knowledge/project.json');fs.unlinkSync(f);execFileSync('mkfifo',[f]);},'MOD_PATH'],
   ['directory',app=>{const f=path.join(app,'knowledge/project.json');fs.unlinkSync(f);fs.mkdirSync(f);},'MOD_PATH'],
   ['oversized-knowledge',app=>fs.writeFileSync(path.join(app,'knowledge/project.json'),'x'.repeat(1048577)),'MOD_RESOURCE'],
   ['path-collision',app=>{const f=path.join(app,'modules.project.json'),v=load(f);v.knowledge.path='modules';write(f,v);},'PA_CLI_PATH_COLLISION'],
   ['reserved-path',app=>{const f=path.join(app,'modules.project.json'),v=load(f);v.knowledge.path='.GIT/config';write(f,v);},'PA_CLI_PATH'],
   ['hardlink',app=>{const a=path.join(app,'modules/operation.000.json'),b=path.join(app,'modules/operation.001.json');fs.unlinkSync(b);fs.linkSync(a,b);},'MOD_PATH'],
  ];
  for(const[name,mutate,code]of cases){
   const app=path.join(dir,name);fs.cpSync(base,app,{recursive:true});mutate(app);
   const before=fs.readFileSync(path.join(app,'.git/index'));const result=cli(['prepare-v2',app,'tasks/increment-by-two.json']);
   assert.equal(result.status,1,name);assert.ok(result.error.includes(code),`${name}: ${JSON.stringify(result)}`);
   assert.deepEqual(fs.readFileSync(path.join(app,'.git/index')),before,name);
   assert.equal(fs.existsSync(path.join(app,'.clickstack')),false,name);
  }
 }finally{fs.rmSync(dir,{recursive:true});}
});

test('v2 snapshot supports 64 modules plus knowledge without expanding the legacy 65-file I/O contract',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-module-limit-')));
 try{
  const app=path.join(dir,'app');success(['init-v2',app,'counter']);
  const manifest=load(path.join(app,'modules.project.json'));
  const entryFile=path.join(app,'modules/entry.json'),entry=load(entryFile);
  const extra=64-manifest.modules.length;
  for(let i=0;i<extra;i++){
   const name=`padding.${String(i).padStart(2,'0')}`,file=`modules/${name}.json`;
   const module={domain:'clickstack.source-module',schema_version:1,name,imports:[],body:{}};
   write(path.join(app,file),module);manifest.modules.push({name,path:file,sha256:sha(canonical(module)+'\n')});entry.imports.push(name);
  }
  entry.imports.sort();write(entryFile,entry);
  manifest.modules.find(p=>p.name==='entry').sha256=sha(fs.readFileSync(entryFile));manifest.modules.sort((a,b)=>a.name<b.name?-1:a.name>b.name?1:0);write(path.join(app,'modules.project.json'),manifest);
  git(app,['add','modules','modules.project.json']);git(app,['-c','user.name=Test','-c','user.email=test@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m','Prepare the supported module-count boundary']);
  const prepared=success(['prepare-v2',app,'tasks/increment-by-two.json']);
  const run=load(prepared.run);assert.equal(run.source_files.length,66);
  assert.ok(run.source_files.some(p=>p.path==='knowledge/project.json'));
  assert.equal(load(prepared.context).knowledge_context.mandatory_rules.length,1);
 }finally{fs.rmSync(dir,{recursive:true});}
});

test('native v2 admission refuses changed pins, schema, project, tools and nonregular inputs',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-admission-negative-')));
 try{
  const app=path.join(dir,'app');success(['init-v2',app,'counter']);const prepared=success(['prepare-v2',app,'tasks/increment-by-two.json']);
  const file=path.join(path.dirname(prepared.run),'admission.json'),admission=load(file,5242880);
  assert.equal(host(file,'0'.repeat(64)).diagnostic.code,'PA_ADMISSION_PIN');
  for(const[name,mutate,code,cause]of [
   ['version',v=>{v.schema_version=3;},'PA_ADMISSION_INVALID'],
   ['extra',v=>{v.repository='/example/unopened';},'PA_WIRE_INVALID'],
   ['project',v=>{v.project_id='other';},'PA_PROJECT_MISMATCH'],
   ['tool',v=>{v.toolchain.native.sha256='0'.repeat(64);},'PA_MODULE_PREPARATION','MA_TOOLCHAIN_INVALID'],
   ['source',v=>{v.source.knowledge.decisions[0].reason='Tampered';},'PA_KNOWLEDGE_PIN'],
  ]){
   const value=structuredClone(admission);mutate(value);const target=path.join(dir,name+'.json');write(target,value,false);
   const response=host(target);assert.equal(response.status,1,name);assert.equal(response.diagnostic.code,code,name);if(cause)assert.equal(response.diagnostic.cause_code,cause,name);
  }
  const noncanonical=path.join(dir,'newline.json');fs.writeFileSync(noncanonical,canonical(admission)+'\n');assert.equal(host(noncanonical).diagnostic.code,'PA_WIRE_INVALID');
  const duplicate=path.join(dir,'duplicate.json');fs.writeFileSync(duplicate,'{"domain":1,"domain":2}');assert.equal(host(duplicate).diagnostic.code,'PA_WIRE_INVALID');
  const link=path.join(dir,'link.json');fs.symlinkSync(file,link);assert.equal(host(link).diagnostic.code,'PA_CLI_IO');
  const fifo=path.join(dir,'fifo.json');execFileSync('mkfifo',[fifo]);assert.equal(host(fifo,'0'.repeat(64)).status,1);
  const oversized=path.join(dir,'oversized.json');fs.writeFileSync(oversized,'');fs.truncateSync(oversized,5242881);assert.equal(host(oversized,'0'.repeat(64)).diagnostic.code,'PA_RESOURCE_LIMIT');
  assert.equal(host(file,sha(fs.readFileSync(file)),['apply',file,sha(fs.readFileSync(file)),'--test-only']).diagnostic.code,'PA_CLI_ARGUMENTS');
  assert.equal(host(file,sha(fs.readFileSync(file)),['prepare',file,sha(fs.readFileSync(file)),'--production']).diagnostic.code,'PA_CLI_ARGUMENTS');
 }finally{fs.rmSync(dir,{recursive:true});}
});

function toolkit(directory){
 const copy=path.join(directory,'toolkit');
 for(const relative of ['bin/clickstack.mjs','scripts/common.mjs','tools/modules/source.mjs','tools/modules/file_io.py','tools/project-authoring/source.mjs','tools/project-authoring/task-anchor.mjs','tools/project-authoring/workflow.mjs','tools/project-authoring/common.mjs','tools/project-authoring/application.mjs','docs/v2/project-source.fixture.json','examples/increment-by-two.json','templates/AGENTS-v2.md','.clickstack/project-toolchain.json']){
  const destination=path.join(copy,relative);fs.mkdirSync(path.dirname(destination),{recursive:true});fs.copyFileSync(path.join(root,relative),destination);
 }
 // Node treats this isolated source copy as the same public ES-module package.
 fs.writeFileSync(path.join(copy,'package.json'),'{"type":"module"}');return copy;
}
test('preparation checks actual post-host source, inode, index and branch; bad host pin fails closed',()=>{
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-postconditions-')));
 try{
  const copy=toolkit(dir),base=path.join(dir,'baseline');success(['init-v2',base,'counter'],{toolRoot:copy});
  const configFile=path.join(copy,'.clickstack/project-toolchain.json'),original=load(configFile);
  const wrapper=path.join(dir,'controlled-test-host.py');
  fs.writeFileSync(wrapper,`#!/usr/bin/env python3\nimport json,os,subprocess,sys\nr=subprocess.run([${JSON.stringify(binary)}]+sys.argv[1:],capture_output=True)\napp=os.environ['CLICKSTACK_TEST_PROJECT']\nmode=os.environ['CLICKSTACK_TEST_CHANGE']\nif mode=='inode':\n p=app+'/modules.project.json'\n data=open(p,'rb').read()\n with open(p+'.temporary','wb') as f:f.write(data)\n os.replace(p+'.temporary',p)\nif mode=='branch':subprocess.run(['git','-C',app,'switch','--quiet','-c','changed'],check=True,capture_output=True)\nif mode=='index':subprocess.run(['git','-C',app,'update-index','--chmod=+x','--','knowledge/project.json'],check=True,capture_output=True)\nif mode=='knowledge':\n p=app+'/knowledge/project.json'\n with open(p,'ab') as f:f.write(b' ')\nsys.stdout.buffer.write(r.stdout)\nsys.stderr.buffer.write(r.stderr)\nsys.exit(r.returncode)\n`,{mode:0o700});
  const config=structuredClone(original);config.host={path:wrapper,sha256:sha(fs.readFileSync(wrapper))};write(configFile,config);
  for(const[mode,code]of [['inode','PA_CLI_STALE_SOURCE'],['branch','PA_CLI_GIT_BASE_CHANGED'],['index','PA_CLI_INDEX_MODE'],['knowledge','PA_CLI_KNOWLEDGE_PIN']]){
   const app=path.join(dir,mode);fs.cpSync(base,app,{recursive:true});
   const result=cli(['prepare-v2',app,'tasks/increment-by-two.json'],{toolRoot:copy,env:{CLICKSTACK_TEST_PROJECT:app,CLICKSTACK_TEST_CHANGE:mode}});
   assert.equal(result.status,1,mode);assert.ok(result.error.includes(code),JSON.stringify(result));
   const runs=path.join(app,'.clickstack/runs');for(const entry of fs.readdirSync(runs))assert.equal(fs.existsSync(path.join(runs,entry,'run.json')),false);
  }
  config.host.sha256='0'.repeat(64);write(configFile,config);
  const result=cli(['prepare-v2',base,'tasks/increment-by-two.json'],{toolRoot:copy});assert.equal(result.status,1);assert.ok(result.error.includes('PA_CLI_HOST_PIN'));
 }finally{fs.rmSync(dir,{recursive:true});}
});
