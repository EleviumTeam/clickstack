import fs from 'node:fs';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
export const limits=Object.freeze({manifest:262144,module:524288,total:2097152,flat:1048576,map:16777216,audit:262144});
export class ModuleError extends Error {constructor(code){super(code);this.code=code;}}
export const fail=code=>{throw new ModuleError(code);};
export const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
export const canonical=value=>Array.isArray(value)?`[${value.map(canonical).join(',')}]`:value&&typeof value==='object'?`{${Object.keys(value).sort((a,b)=>Buffer.compare(Buffer.from(a),Buffer.from(b))).map(key=>JSON.stringify(key)+':'+canonical(value[key])).join(',')}}`:JSON.stringify(value);
export function exact(value,keys){if(!value||Array.isArray(value)||typeof value!=='object')fail('MOD_SCHEMA');const actual=Object.keys(value).sort(),expected=keys.slice().sort();if(actual.length!==expected.length||actual.some((key,i)=>key!==expected[i]))fail('MOD_SCHEMA');}
export function parseCanonical(bytes,{maxBytes,maxDepth=64}={}){
 if(bytes.length>maxBytes)fail('MOD_RESOURCE');
 let text;try{text=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(bytes);}catch{fail('MOD_UTF8');}
 let depth=0,tokens=0,string=false;
 for(let i=0;i<bytes.length;i++){const ch=bytes[i];if(string){if(ch===92)i++;else if(ch===34)string=false;continue;}if(ch===34){string=true;continue;}if(ch===123||ch===91){if(++depth>maxDepth)fail('MOD_PARSE_RESOURCE');}if(ch===125||ch===93)depth--;if([123,91,44,58].includes(ch)&&++tokens>250000)fail('MOD_PARSE_RESOURCE');}
 let value;try{value=JSON.parse(text);}catch{fail('MOD_JSON');}
 function scalar(s){for(let i=0;i<s.length;i++){const unit=s.charCodeAt(i);if(unit>=0xD800&&unit<=0xDBFF){const next=s.charCodeAt(++i);if(!(next>=0xDC00&&next<=0xDFFF))fail('MOD_UNICODE_SCALAR');}else if(unit>=0xDC00&&unit<=0xDFFF)fail('MOD_UNICODE_SCALAR');}}
 function strings(v){if(typeof v==='string')scalar(v);else if(Array.isArray(v))v.forEach(strings);else if(v&&typeof v==='object')for(const[k,x]of Object.entries(v)){scalar(k);strings(x);}}
 strings(value);
 if(text!==canonical(value)+'\n')fail('MOD_CANONICAL');
 function integers(v){if(typeof v==='number'&&!Number.isSafeInteger(v))fail('MOD_INTEGER_RANGE');if(v&&typeof v==='object')Object.values(v).forEach(integers);}integers(value);
 return value;
}
const helper=fileURLToPath(new URL('./file_io.py',import.meta.url));
export function io(request){
 const result=spawnSync('python3',[helper],{input:JSON.stringify(request),encoding:'utf8',maxBuffer:32*1024*1024,timeout:30000});
 const unknown=['publish','reconcile'].includes(request.operation)?'MOD_PUBLISH_OUTCOME_UNKNOWN':'MOD_IO_FAILURE';
 if(result.error)fail(unknown);let output;try{output=JSON.parse(result.stdout);}catch{fail(unknown);}
 if(!output.ok)fail(output.code??'MOD_IO_FAILURE');return output.result;
}
export function relativePath(value){if(typeof value!=='string'||path.isAbsolute(value)||value.includes('\\')||!value.split('/').every(p=>/^[a-zA-Z0-9._-]+$/.test(p)&&p!=='.'&&p!=='..'))fail('MOD_PATH');return value;}
export function snapshotSource(project){
 const absolute=path.resolve(project);let root;try{root=fs.realpathSync(path.dirname(absolute));}catch{fail('MOD_PATH');}
 const manifestPath=relativePath(path.basename(absolute));
 const first=io({operation:'read',root,root_id:null,files:[{path:manifestPath,limit:limits.manifest}],total_limit:limits.manifest});
 const manifestBytes=Buffer.from(first.files[0].data,'base64'),manifest=parseCanonical(manifestBytes,{maxBytes:limits.manifest,maxDepth:16});
 exact(manifest,['domain','schema_version','language_version','entry','modules','link_order']);
 if(manifest.domain!=='clickstack.module-project'||manifest.schema_version!==1||![1,2].includes(manifest.language_version))fail('MOD_VERSION');
 if(!Array.isArray(manifest.modules)||manifest.modules.length<1||manifest.modules.length>64)fail('MOD_RESOURCE');
 let last='';for(const row of manifest.modules){exact(row,['name','path','sha256']);if(typeof row.name!=='string'||!/^[a-z][a-z0-9._-]{0,95}$/.test(row.name)||row.name<=last)fail('MOD_DUPLICATE_OR_ORDER');last=row.name;relativePath(row.path);if(typeof row.sha256!=='string'||!/^[a-f0-9]{64}$/.test(row.sha256))fail('MOD_STALE_SOURCE');}
 const files=[{path:manifestPath,limit:limits.manifest},...manifest.modules.map(row=>({path:row.path,limit:limits.module}))];
 const second=io({operation:'read',root,root_id:first.root_id,files,total_limit:limits.total+limits.manifest});
 if(second.files[0].sha256!==sha(manifestBytes))fail('MOD_STALE_SOURCE');
 let total=0;const modules=new Map();
 manifest.modules.forEach((row,i)=>{const entry=second.files[i+1],bytes=Buffer.from(entry.data,'base64');total+=bytes.length;if(total>limits.total)fail('MOD_RESOURCE');if(entry.sha256!==row.sha256)fail('MOD_STALE_SOURCE');const module=parseCanonical(bytes,{maxBytes:limits.module});exact(module,['domain','schema_version','name','imports','body']);if(module.domain!=='clickstack.source-module'||module.schema_version!==1||module.name!==row.name)fail('MOD_IDENTITY');if(!Array.isArray(module.imports)||module.imports.length>64||module.imports.some((v,j)=>typeof v!=='string'||(j&&v<=module.imports[j-1])))fail('MOD_IMPORT');if(!module.body||Array.isArray(module.body)||typeof module.body!=='object')fail('MOD_SCHEMA');modules.set(row.name,module);});
 const sourceRoot=sha(canonical({domain:'clickstack.module-root',schema_version:1,manifest_sha256:sha(manifestBytes),modules:manifest.modules}));
 return{root,manifest,manifestBytes,modules,sourceRoot,readback:{root,root_id:second.root_id,total_limit:limits.total+limits.manifest,files:second.files.map((file,i)=>({path:file.path,limit:files[i].limit,sha256:file.sha256}))}};
}
