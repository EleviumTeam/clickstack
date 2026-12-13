import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {sha,read,gitEnv,command} from '../../scripts/common.mjs';
import {exact} from '../modules/source.mjs';
export const need=(ok,code)=>{if(!ok)throw new Error(code);};
const readOnlyGitEnv={...gitEnv,GIT_OPTIONAL_LOCKS:'0'};
export function git(project,args,input){
 try{return command('git',['--literal-pathspecs','-c','core.hooksPath=/dev/null','-c','diff.autoRefreshIndex=false',...args],{cwd:project,env:readOnlyGitEnv,input,timeout:30000});}
 catch{throw new Error('PA_CLI_GIT');}
}
export function identity(project){
 need(git(project,['rev-parse','--show-toplevel'])===project,'PA_CLI_GIT_ROOT');
 return{head:git(project,['rev-parse','HEAD']),branch:git(project,['symbolic-ref','--quiet','HEAD'])};
}
export function index(project,snapshot){
 for(const[file,bytes]of snapshot.fileBytes){
  const entries=git(project,['ls-files','--stage','-z','--',file]).split('\0').filter(Boolean);
  const mode=entries[0]?.match(/^100644 ([a-f0-9]{40,64}) 0\t/);
  need(entries.length===1&&mode,'PA_CLI_INDEX_MODE');
  need(mode[1]===git(project,['hash-object','--stdin'],bytes),'PA_CLI_INDEX_CONTENT');
 }
}
export function cleanBase(project,snapshot){
 index(project,snapshot);
 need(git(project,['diff','--no-ext-diff','--no-textconv','HEAD','--',...snapshot.fileBytes.keys()])==='','PA_CLI_DIRTY_SOURCE');
}
export function callHost(host,file,digest,action,input){
 let started=false;try{
 const max=['evolution-analyze','state-snapshot','state-migrate'].includes(action)?11534336:5242880;
 exact(host,['path','sha256']);need(path.isAbsolute(host.path),'PA_CLI_HOST_PATH');
 need(sha(read(host.path,67108864))===host.sha256,'PA_CLI_HOST_PIN');
 need(sha(read(file,max))===digest,'PA_CLI_ADMISSION_PIN');
 started=true;const result=spawnSync(host.path,[action,file,digest,'--test-only'],{env:gitEnv,input,encoding:'utf8',timeout:action==='commit'?300000:30000,maxBuffer:6291456});
 need(!result.error&&result.stderr==='','PA_CLI_HOST_IO');
 need(sha(read(host.path,67108864))===host.sha256,'PA_CLI_HOST_PIN');
 need(sha(read(file,max))===digest,'PA_CLI_ADMISSION_PIN');
 let response;try{response=JSON.parse(result.stdout);}catch{throw new Error('PA_CLI_HOST_ENVELOPE');}
 if(result.status!==0||response.ok!==true){
  const diagnostic=response.diagnostic;
  const error=new Error(`PA_CLI_NATIVE:${diagnostic?.code??'FAILED'}${diagnostic?.cause_code?':'+diagnostic.cause_code:''}`);
  error.nativeDiagnostic=diagnostic;throw error;
 }
 exact(response,['ok','authority','release_authorized','payload']);
 need(response.authority==='TEST_ONLY_ADMITTED_ROOT'&&response.release_authorized===false,'PA_CLI_HOST_AUTHORITY');
 return response.payload;
 }catch(error){error.hostStarted=started;throw error;}
}
