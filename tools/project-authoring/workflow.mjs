// A preparation adapter only. It never writes application source or the Git index.
import fs from 'node:fs';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {root,canonical,sha,read,load,gitEnv,command,privateDir} from '../../scripts/common.mjs';
import {exact} from '../modules/source.mjs';
import {snapshotProject} from './source.mjs';

const need=(ok,code)=>{if(!ok)throw new Error(code);};
const readOnlyGitEnv={...gitEnv,GIT_OPTIONAL_LOCKS:'0'};
function git(project,args,input){
 try{return command('git',['--literal-pathspecs','-c','core.hooksPath=/dev/null','-c','diff.autoRefreshIndex=false',...args],{cwd:project,env:readOnlyGitEnv,input,timeout:30000});}
 catch{throw new Error('PA_CLI_GIT');}
}
function identity(project){
 need(git(project,['rev-parse','--show-toplevel'])===project,'PA_CLI_GIT_ROOT');
 return{head:git(project,['rev-parse','HEAD']),branch:git(project,['symbolic-ref','--quiet','HEAD'])};
}
function index(project,snapshot){
 for(const[file,bytes]of snapshot.fileBytes){
  const entries=git(project,['ls-files','--stage','-z','--',file]).split('\0').filter(Boolean);
  const mode=entries[0]?.match(/^100644 ([a-f0-9]{40,64}) 0\t/);
  need(entries.length===1&&mode,'PA_CLI_INDEX_MODE');
  need(mode[1]===git(project,['hash-object','--stdin'],bytes),'PA_CLI_INDEX_CONTENT');
 }
 need(git(project,['diff','--no-ext-diff','--no-textconv','HEAD','--',...snapshot.fileBytes.keys()])==='','PA_CLI_DIRTY_SOURCE');
}
function hostPrepare(config,file,digest){
 exact(config.host,['path','sha256']);need(path.isAbsolute(config.host.path),'PA_CLI_HOST_PATH');
 need(sha(read(config.host.path,67108864))===config.host.sha256,'PA_CLI_HOST_PIN');
 need(sha(read(file,5242880))===digest,'PA_CLI_ADMISSION_PIN');
 const result=spawnSync(config.host.path,['prepare',file,digest,'--test-only'],{env:gitEnv,encoding:'utf8',timeout:30000,maxBuffer:2097152});
 need(!result.error&&result.stderr==='','PA_CLI_HOST_IO');
 need(sha(read(file,5242880))===digest,'PA_CLI_ADMISSION_PIN');
 let response;try{response=JSON.parse(result.stdout);}catch{throw new Error('PA_CLI_HOST_ENVELOPE');}
 if(result.status!==0||response.ok!==true){
  const diagnostic=response.diagnostic;
  throw new Error(`PA_CLI_NATIVE:${diagnostic?.code??'FAILED'}${diagnostic?.cause_code?':'+diagnostic.cause_code:''}`);
 }
 exact(response,['ok','authority','release_authorized','payload']);
 need(response.authority==='TEST_ONLY_ADMITTED_ROOT'&&response.release_authorized===false,'PA_CLI_HOST_AUTHORITY');
 exact(response.payload,['preparation_id','context','proposal_template']);return response.payload;
}
function verifyOutput(payload,snapshot,task,tools){
 const context=payload.context,template=payload.proposal_template;
 exact(context,['domain','schema_version','project_root','knowledge_revision','task_sha256','profile_sha256','toolchain_sha256','module_context','knowledge_context','proof_level']);
 exact(template,['domain','schema_version','project_root','knowledge_revision','preparation_id','intent','plan']);
 need(context.domain==='clickstack.project-context'&&context.schema_version===2&&context.proof_level==='PREPARATION_NOT_VERIFICATION','PA_CLI_CONTEXT');
 need(Buffer.byteLength(canonical(context))<=524288&&Buffer.byteLength(canonical(template))<=294912,'PA_CLI_CONTEXT_LIMIT');
 need(payload.preparation_id===sha(canonical(context))&&template.preparation_id===payload.preparation_id,'PA_CLI_PREPARATION_PIN');
 need(context.project_root===snapshot.projectRoot&&template.project_root===context.project_root,'PA_CLI_PROJECT_PIN');
 need(context.knowledge_revision===snapshot.source.manifest.knowledge.sha256&&template.knowledge_revision===context.knowledge_revision,'PA_CLI_KNOWLEDGE_PIN');
 need(context.task_sha256===sha(task.task)&&context.profile_sha256===sha(canonical(task.profile))&&context.toolchain_sha256===sha(canonical(tools)),'PA_CLI_TASK_PIN');
 const normalized=structuredClone(snapshot.source.manifest);delete normalized.project_id;delete normalized.knowledge;normalized.schema_version=1;
 const moduleSourceRoot=sha(canonical({domain:'clickstack.module-root',schema_version:1,manifest_sha256:sha(canonical(normalized)+'\n'),modules:normalized.modules}));
 need(context.module_context.source_root===moduleSourceRoot&&context.knowledge_context.source_root===moduleSourceRoot,'PA_CLI_MODULE_ROOT');
 need(context.knowledge_context.knowledge_revision===context.knowledge_revision&&context.knowledge_context.complete===true,'PA_CLI_KNOWLEDGE_CONTEXT');
 need(context.knowledge_context.project_id===snapshot.source.manifest.project_id,'PA_CLI_PROJECT_PIN');
 need(template.domain==='clickstack.project-proposal'&&template.schema_version===2,'PA_CLI_TEMPLATE');
 need(template.plan.context_id===sha(canonical(context.module_context))&&canonical(template.intent.targets)===canonical(context.module_context.targets),'PA_CLI_TEMPLATE');
 const targets=structuredClone(task.targets).sort((a,b)=>Buffer.compare(Buffer.from(a.section),Buffer.from(b.section))||Buffer.compare(Buffer.from(a.id),Buffer.from(b.id)));
 need(canonical(context.module_context.targets)===canonical(targets)&&template.plan.base_root===context.module_context.base_root,'PA_CLI_TARGET_PIN');
}
function prepare(destination,taskPath){
 const project=fs.realpathSync(path.resolve(destination));
 const task=load(path.resolve(project,taskPath));exact(task,['id','task','scope','targets','profile']);
 need(typeof task.id==='string'&&/^[A-Za-z0-9._-]{1,64}$/.test(task.id),'PA_CLI_TASK_ID');
 const config=load(path.join(root,'.clickstack/project-toolchain.json'),16384);exact(config,['domain','schema_version','host','toolchain']);
 need(config.domain==='clickstack.project-tools'&&config.schema_version===2,'PA_CLI_TOOL_CONFIG');
 const before=identity(project),snapshot=snapshotProject(project);index(project,snapshot);
 const directory=fs.mkdtempSync(path.join(privateDir(path.join(privateDir(path.join(project,'.clickstack')),'runs')),task.id+'-'));
 const admission={domain:'clickstack.project-admission',schema_version:2,authority:'TEST_ONLY_ADMITTED_ROOT',release_authorized:false,
  project_id:snapshot.source.manifest.project_id,source:snapshot.source,task:task.task,scope:task.scope,targets:task.targets,profile:task.profile,toolchain:config.toolchain};
 const file=path.join(directory,'admission.json'),raw=canonical(admission);need(Buffer.byteLength(raw)<=5242880,'PA_CLI_ADMISSION_LIMIT');
 fs.writeFileSync(file,raw,{flag:'wx',mode:0o400});
 const payload=hostPrepare(config,file,sha(raw));verifyOutput(payload,snapshot,task,config.toolchain);
 const after=snapshotProject(project);index(project,after);
 need(after.projectRoot===snapshot.projectRoot&&canonical(after.rootId)===canonical(snapshot.rootId)&&canonical(after.sourceFiles)===canonical(snapshot.sourceFiles),'PA_CLI_STALE_SOURCE');
 need(canonical(identity(project))===canonical(before),'PA_CLI_GIT_BASE_CHANGED');
 const run={domain:'clickstack.project-run',schema_version:2,git_root:project,...before,host:config.host,admission_sha256:sha(raw),
  project_id:admission.project_id,project_root:snapshot.projectRoot,knowledge_revision:snapshot.source.manifest.knowledge.sha256,
  preparation_id:payload.preparation_id,source_files:snapshot.sourceFiles,root_id:snapshot.rootId,status:'PREPARED_NOT_APPLIED'};
 const save=(name,value)=>{const file=path.join(directory,name);fs.writeFileSync(file,canonical(value)+'\n',{flag:'wx',mode:0o600});return file;};
 const context=save('context.json',payload.context),proposal_template=save('proposal-template.json',payload.proposal_template),runFile=save('run.json',run);
 return{ok:true,result:'PREPARED_NOT_APPLIED',apply_supported:false,run:runFile,run_sha256:sha(read(runFile,524288)),context,proposal_template,
  project_root:run.project_root,knowledge_revision:run.knowledge_revision,preparation_id:run.preparation_id};
}
function init(destination,projectId){
 need(typeof projectId==='string'&&/^[A-Za-z0-9._-]{1,96}$/.test(projectId),'PA_CLI_PROJECT_ID');
 const out=path.resolve(destination);fs.mkdirSync(out,{mode:0o700});const project=fs.realpathSync(out);
 const source=load(path.join(root,'docs/v2/project-source.fixture.json'),4194304);
 source.manifest.project_id=projectId;source.knowledge.project_id=projectId;
 source.manifest.knowledge.sha256=sha(canonical(source.knowledge));
 const write=(file,bytes)=>{const target=path.join(project,file);fs.mkdirSync(path.dirname(target),{recursive:true});fs.writeFileSync(target,bytes,{flag:'wx',mode:0o600});};
 write('modules.project.json',canonical(source.manifest)+'\n');
 for(const pin of source.manifest.modules)write(pin.path,canonical(source.modules[pin.name])+'\n');
 write(source.manifest.knowledge.path,canonical(source.knowledge));
 write('tasks/increment-by-two.json',read(path.join(root,'examples/increment-by-two.json')));
 const quote=s=>"'"+s.replaceAll("'","'\\''")+"'";
 write('AGENTS.md',read(path.join(root,'templates/AGENTS-v2.md')).toString().replaceAll('__CLICKSTACK_CLI__',quote(path.join(root,'bin/clickstack.mjs'))));
 write('.gitignore','.clickstack/\nproposal.json\n');
 write('README.md','# ClickStack v2 counter starter\n\nRead AGENTS.md. This reference project includes an explicit value limit and its accepted reason. The operator freezes tasks before agent proposals.\n');
 const initialize=args=>command('git',['-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',...args],{cwd:project});
 initialize(['init','--quiet','-b','main']);initialize(['add','--','.']);
 initialize(['-c','user.name=ClickStack Starter','-c','user.email=starter@localhost.invalid','commit','--quiet','-m','Initialize ClickStack v2 project and knowledge']);
 return{ok:true,result:'INITIALIZED_V2',project,project_id:projectId,next_argv:[process.execPath,path.join(root,'bin/clickstack.mjs'),'prepare-v2',project,'tasks/increment-by-two.json']};
}
function adapter(operation,args){
 try{return operation(...args);}catch(error){
  if(error.message.startsWith('PA_CLI_'))throw error;
  throw new Error(`PA_CLI_IO:${error.code??'FAILED'}`);
 }
}
export const prepareProject=(...args)=>adapter(prepare,args);
export const initProject=(...args)=>adapter(init,args);
export function writeProjectTools(directory,config){
 const local=privateDir(directory),temporary=fs.mkdtempSync(path.join(local,'.project-tools-'));
 const file=path.join(temporary,'config.json');
 try{
  fs.writeFileSync(file,canonical(config)+'\n',{flag:'wx',mode:0o600});
  // Replace only the directory entry; never truncate a symlink/hardlink target.
  fs.renameSync(file,path.join(local,'project-toolchain.json'));
 }finally{
  try{fs.unlinkSync(file);}catch(error){if(error.code!=='ENOENT')throw error;}
  fs.rmdirSync(temporary);
 }
}
