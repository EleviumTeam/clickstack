import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
export {canonical,sha} from '../tools/modules/source.mjs';
export const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
export const gitEnv=Object.fromEntries(Object.entries(process.env).filter(([key])=>!key.startsWith('GIT_')));
export function read(file,max=262144){
 const fd=fs.openSync(file,fs.constants.O_RDONLY|fs.constants.O_NOFOLLOW|fs.constants.O_NONBLOCK);
 try{const s=fs.fstatSync(fd);if(!s.isFile()||s.size>max)throw new Error('Expected a bounded regular file');return fs.readFileSync(fd);}finally{fs.closeSync(fd);}
}
export const load=(file,max)=>JSON.parse(read(file,max));
export function privateDir(dir){
 try{fs.mkdirSync(dir,{mode:0o700});}catch(e){if(e.code!=='EEXIST')throw e;}
 const stat=fs.lstatSync(dir);if(!stat.isDirectory()||stat.isSymbolicLink())throw new Error('Expected a private real directory');
 return fs.realpathSync(dir);
}
export function command(binary,args,{cwd=root,env=gitEnv,input,inherit=false,timeout=300000}={}){
 const r=spawnSync(binary,args,{cwd,env,input,encoding:'utf8',timeout,maxBuffer:5*1024*1024,...(inherit?{stdio:'inherit'}:{})});
 if(r.error)throw r.error;
 if(r.status!==0)throw new Error(inherit?`${path.basename(binary)} exited with ${r.status}`:(r.stderr||r.stdout||`${binary} failed`).trim());
 return r.stdout?.trimEnd();
}
