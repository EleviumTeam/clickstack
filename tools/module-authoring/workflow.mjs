#!/usr/bin/env node
// Development adapter. The Rust host owns verification; Git owns source staging.
import fs from 'node:fs';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {canonical,sha,snapshotSource,relativePath,exact} from '../modules/source.mjs';

const projectPath='modules.project.json';
const prefix='';
const gitEnv=Object.fromEntries(Object.entries(process.env).filter(([key])=>!key.startsWith('GIT_')));
const need=(value,code)=>{if(!value)throw new Error(code);};
function read(file,max){
 need(path.isAbsolute(file),'CLICKSTACK_EDIT_ABSOLUTE_PATH');
 const fd=fs.openSync(file,fs.constants.O_RDONLY|fs.constants.O_NOFOLLOW|fs.constants.O_NONBLOCK);
 try{const s=fs.fstatSync(fd);need(s.isFile()&&s.size<=max,'CLICKSTACK_EDIT_FILE_BOUND');return fs.readFileSync(fd);}finally{fs.closeSync(fd);}
}
const json=(file,max)=>JSON.parse(read(file,max));
const save=(dir,name,value)=>fs.writeFileSync(path.join(dir,name),canonical(value)+'\n',{flag:'wx',mode:0o600});
function auditFile(file,bytes){
 try{fs.writeFileSync(file,bytes,{flag:'wx',mode:0o600});}
 catch(error){if(error.code!=='EEXIST')throw error;need(read(file,5*1024*1024).equals(Buffer.from(bytes)),'CLICKSTACK_EDIT_AUDIT_CONFLICT');}
}
function git(root,args,input){
 const r=spawnSync('git',['-c','core.hooksPath=/dev/null',...args],{cwd:root,input,env:gitEnv,encoding:'utf8',timeout:30000,maxBuffer:5*1024*1024});
 need(!r.error&&r.status===0,'CLICKSTACK_EDIT_GIT_FAILED');return r.stdout.trimEnd();
}
function identity(root){
 need(path.isAbsolute(root)&&fs.realpathSync(root)===root,'CLICKSTACK_EDIT_GIT_ROOT');
 need(git(root,['rev-parse','--show-toplevel'])===root,'CLICKSTACK_EDIT_GIT_ROOT');
 return{head:git(root,['rev-parse','HEAD']),branch:git(root,['symbolic-ref','--quiet','HEAD'])};
}
function paths(source){
 const files=[projectPath,...source.manifest.modules.map(row=>prefix+relativePath(row.path))];
 for(const f of files)relativePath(f);
 need(new Set(files).size===files.length,'CLICKSTACK_EDIT_DUPLICATE_PATH');return files;
}
function sourceView(source){return{manifest:source.manifest,modules:Object.fromEntries(source.modules)};}
function sourceFiles(source){
 const files=new Map([[projectPath,canonical(source.manifest)+'\n']]);
 for(const row of source.manifest.modules)files.set(prefix+relativePath(row.path),canonical(source.modules[row.name])+'\n');
 return files;
}
function checkIndex(root,source){
 for(const [file,bytes] of sourceFiles(source)){
  const entries=git(root,['ls-files','--stage','-z','--',file]).split('\0').filter(Boolean);
  const mode=entries[0]?.match(/^100644 ([0-9a-f]{40,64}) 0\t/);
  need(entries.length===1&&mode,'CLICKSTACK_EDIT_INDEX_MODE');
  need(git(root,['hash-object','--stdin'],bytes)===mode[1],'CLICKSTACK_EDIT_INDEX_MISMATCH');
 }
}
function hostCall(run,admissionFile,action,input={}){
 need(sha(read(run.host.path,64*1024*1024))===run.host.sha256,'CLICKSTACK_EDIT_HOST_PIN');
 need(sha(read(admissionFile,2097152))===run.admission_sha256,'CLICKSTACK_EDIT_ADMISSION_PIN');
 const r=spawnSync(run.host.path,[action,admissionFile,run.admission_sha256,'--test-only'],{input:canonical(input),encoding:'utf8',timeout:300000,maxBuffer:4*1024*1024});
 need(!r.error&&!r.stderr,'CLICKSTACK_EDIT_HOST_IO');const response=JSON.parse(r.stdout);
 need(r.status===0&&response.ok===true,response.diagnostic?.code??'CLICKSTACK_EDIT_HOST_FAILED');return response.payload;
}
function prepare(game,configFile,pin,out){
 const configRaw=read(configFile,262144);need(sha(configRaw)===pin,'CLICKSTACK_EDIT_CONFIG_PIN');
 const c=JSON.parse(configRaw);exact(c,['domain','schema_version','task','scope','targets','profile','toolchain','host']);
 need(c.domain==='clickstack.edit-task'&&c.schema_version===1,'CLICKSTACK_EDIT_CONFIG');exact(c.host,['path','sha256']);
 const id=identity(game),snapshot=snapshotSource(path.join(game,projectPath)),source=sourceView(snapshot),files=paths(snapshot);
 checkIndex(game,source);
 need(git(game,['diff','--no-ext-diff','--no-textconv','HEAD','--',...files])==='','CLICKSTACK_EDIT_DIRTY_SOURCE');
 need(path.isAbsolute(out),'CLICKSTACK_EDIT_ABSOLUTE_PATH');fs.mkdirSync(out,{mode:0o700});out=fs.realpathSync(out);
 const repository=path.join(out,'repository');fs.mkdirSync(repository,{mode:0o700});
 for(const name of['objects','receipts','state'])fs.mkdirSync(path.join(repository,name),{mode:0o700});
 fs.writeFileSync(path.join(repository,'state/lock'),'');
 fs.writeFileSync(path.join(repository,'state/root'),canonical({domain:'clickstack.root-ref',schema_version:1,root:{kind:'ABSENT'}})+'\n');
 const admission={domain:'clickstack.module-authoring-admission',schema_version:1,authority:'TEST_ONLY_ADMITTED_ROOT',release_authorized:false,
  source,task:c.task,scope:c.scope,profile:c.profile,toolchain:c.toolchain,repository};
 const admissionRaw=canonical(admission),admissionFile=path.join(out,'admission.json');fs.writeFileSync(admissionFile,admissionRaw,{flag:'wx',mode:0o400});
 const run={domain:'clickstack.edit-run',schema_version:1,git_root:game,...id,host:c.host,admission_sha256:sha(admissionRaw),config_sha256:pin,targets:c.targets};
 const initialized=hostCall(run,admissionFile,'init');
 const context=hostCall(run,admissionFile,'context',{intent:{targets:c.targets}});
 run.targets=context.proposal_template.intent.targets;
 save(out,'init.json',initialized);save(out,'context.json',context);save(out,'proposal-template.json',context.proposal_template);save(out,'run.json',run);
 return{ok:true,result:'PREPARED',run:path.join(out,'run.json'),run_sha256:sha(read(path.join(out,'run.json'),16384)),source_root:snapshot.sourceRoot,
  modules:snapshot.modules.size,context_modules:Object.keys(context.context.modules).length};
}
function patchFor(before,after){
 const base=sourceFiles(before),candidate=sourceFiles(after);need(canonical([...base.keys()])===canonical([...candidate.keys()]),'CLICKSTACK_EDIT_TOPOLOGY');
 let patch='';for(const [file,bytes] of base){const next=candidate.get(file);if(bytes===next)continue;
  need(!bytes.slice(0,-1).includes('\n')&&!next.slice(0,-1).includes('\n'),'CLICKSTACK_EDIT_CANONICAL');
  patch+=`diff --git a/${file} b/${file}\n--- a/${file}\n+++ b/${file}\n@@ -1 +1 @@\n-${bytes.slice(0,-1)}\n+${next.slice(0,-1)}\n`;
 }need(patch,'CLICKSTACK_EDIT_NO_CHANGE');return patch;
}
function apply(runFile,pin,proposalFile){
 const raw=read(runFile,16384);need(sha(raw)===pin,'CLICKSTACK_EDIT_RUN_PIN');const run=JSON.parse(raw);
 exact(run,['domain','schema_version','git_root','head','branch','host','admission_sha256','config_sha256','targets']);
 need(run.domain==='clickstack.edit-run'&&run.schema_version===1,'CLICKSTACK_EDIT_RUN');
 const id=identity(run.git_root);need(id.head===run.head&&id.branch===run.branch,'CLICKSTACK_EDIT_GIT_BASE_CHANGED');
 const out=path.dirname(runFile),admissionFile=path.join(out,'admission.json');
 need(sha(read(admissionFile,2097152))===run.admission_sha256,'CLICKSTACK_EDIT_ADMISSION_PIN');
 const admission=json(admissionFile,2097152),before=admission.source;
 const current=sourceView(snapshotSource(path.join(run.git_root,projectPath)));
 // Preflight rejects dirty/mixed source before advancing the private store.
 const initial=canonical(current)===canonical(before);
 if(initial){checkIndex(run.git_root,before);need(git(run.git_root,['diff','--no-ext-diff','--no-textconv','HEAD','--',...paths({manifest:before.manifest})])==='','CLICKSTACK_EDIT_DIRTY_SOURCE');}
 else{const stored=hostCall(run,admissionFile,'read');need(canonical(current)===canonical({manifest:stored.manifest,modules:stored.modules}),'CLICKSTACK_EDIT_STALE_SOURCE');checkIndex(run.git_root,current);}
 const proposal=json(proposalFile,294912);
 need(canonical(proposal.intent)===canonical({targets:run.targets}),'CLICKSTACK_EDIT_TARGETS_MISMATCH');
 const committed=hostCall(run,admissionFile,'commit',proposal),stored=hostCall(run,admissionFile,'read');
 need(committed.receipt.proof_level==='MODULE_VERIFIED_CANDIDATE_COMMIT'&&committed.verification.status==='PASS','CLICKSTACK_EDIT_UNVERIFIED');
 need(sha(canonical(stored))===committed.stored_root,'CLICKSTACK_EDIT_ROOT_MISMATCH');
 const candidate={manifest:stored.manifest,modules:stored.modules};
 // No topology changes or unpinned exports even if a future host contract expands.
 need(canonical(before.manifest.modules.map(({name,path})=>({name,path})))===canonical(candidate.manifest.modules.map(({name,path})=>({name,path}))),'CLICKSTACK_EDIT_TOPOLOGY');
 const manifest=structuredClone(before.manifest);
 for(const row of manifest.modules)row.sha256=sha(canonical(candidate.modules[row.name])+'\n');
 need(canonical(manifest)===canonical(candidate.manifest),'CLICKSTACK_EDIT_MANIFEST');
 const patch=patchFor(before,candidate),changed=before.manifest.modules.filter(row=>canonical(before.modules[row.name])!==canonical(candidate.modules[row.name])).map(row=>row.name);
 const preflight=sourceView(snapshotSource(path.join(run.git_root,projectPath)));
 need(canonical(preflight)===canonical(current)&&canonical(identity(run.git_root))===canonical(id),'CLICKSTACK_EDIT_STALE_SOURCE');
 checkIndex(run.git_root,current);
 if(initial){
  git(run.git_root,['apply','--index','--check','--whitespace=nowarn','-'],patch);
  // Any Git failure is left for exact retry/inspection; never reset user work.
  git(run.git_root,['apply','--index','--whitespace=nowarn','-'],patch);
 }else need(canonical(current)===canonical(candidate),'CLICKSTACK_EDIT_STALE_SOURCE');
 need(canonical(sourceView(snapshotSource(path.join(run.git_root,projectPath))))===canonical(candidate),'CLICKSTACK_EDIT_STAGING_OUTCOME_UNKNOWN');
 checkIndex(run.git_root,candidate);
 // Export is an audit artifact only; every application above requalifies.
 const patchFile=path.join(out,'candidate.patch');auditFile(patchFile,patch);
 const result={ok:true,result:initial?'APPLIED':'ALREADY_APPLIED',authority:'TEST_ONLY_ADMITTED_ROOT',release_authorized:false,
  proof_level:committed.receipt.proof_level,stored_root:committed.stored_root,receipt_id:committed.receipt.receipt_id,mutation_id:committed.receipt.mutation_id,
  changed_modules:changed,patch:patchFile,patch_sha256:sha(patch),flat_sha256:sha(canonical(stored.program)+'\n'),
  scenarios:committed.verification.execution.scenarios.length,prefixes:committed.verification.execution.prefixes};
 auditFile(path.join(out,initial?'applied.json':'replayed.json'),canonical(result)+'\n');return result;
}
try{
 const [action,...args]=process.argv.slice(2);
 need((action==='prepare'&&args.length===4)||(action==='apply'&&args.length===3),'usage: prepare GAME_ROOT CONFIG CONFIG_SHA OUT; apply RUN RUN_SHA PROPOSAL');
 console.log(canonical(action==='prepare'?prepare(...args):apply(...args)));
}catch(error){console.log(canonical({ok:false,error:error.message}));process.exitCode=1;}
