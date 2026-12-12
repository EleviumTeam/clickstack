import fs from 'node:fs';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {canonical} from '../tools/modules/source.mjs';

const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
const digest=x=>createHash('sha256').update(x).digest('hex');
const check=(condition,code)=>{if(!condition)throw new Error(code);};
const exact=(value,keys)=>check(value&&typeof value==='object'&&!Array.isArray(value)&&JSON.stringify(Object.keys(value).sort())===JSON.stringify([...keys].sort()),'SOURCE_CLOSED_SHAPE');
const git=(...args)=>execFileSync('git',args,{cwd:root,maxBuffer:8*1024*1024,env:Object.fromEntries(Object.entries(process.env).filter(([k])=>!k.startsWith('GIT_')))});
const hex=/^[a-f0-9]{40}(?:[a-f0-9]{24})?$/;
const blob=(commit,file)=>git('show',`${commit}:${file}`);

export function validateRegistry(registry,expectedDesign){
 exact(registry,['schema_version','design_baseline','code_baseline','policy_blob','policy_sha256','sources']);
 check(registry.schema_version===1&&hex.test(expectedDesign)&&registry.design_baseline===expectedDesign,'SOURCE_BASELINE');
 const policyPath='docs/v2/source-policy.json',policyBytes=blob(expectedDesign,policyPath);
 check(git('rev-parse',`${expectedDesign}^{commit}`).toString().trim()===expectedDesign,'SOURCE_BASELINE');
 check(registry.policy_blob===git('rev-parse',`${expectedDesign}:${policyPath}`).toString().trim(),'SOURCE_POLICY_BLOB');
 check(registry.policy_sha256===digest(policyBytes),'SOURCE_POLICY_DIGEST');
 const policy=JSON.parse(policyBytes);
 check(registry.code_baseline===policy.code_baseline&&hex.test(registry.code_baseline),'SOURCE_CODE_BASELINE');
 check(Array.isArray(registry.sources)&&registry.sources.length===policy.sources.length,'SOURCE_MEMBERSHIP');
 const ids=new Set(),precedence=new Set();
 for(let i=0;i<policy.sources.length;i++){
  const expected=policy.sources[i],row=registry.sources[i];
  exact(row,['id','base','path','role','precedence','commit','blob','sha256','status']);
  check(!ids.has(row.id)&&!precedence.has(row.precedence),'SOURCE_DUPLICATE');ids.add(row.id);precedence.add(row.precedence);
  for(const key of ['id','base','path','role','precedence'])check(row[key]===expected[key],'SOURCE_POLICY_MISMATCH');
  check(['normative','accepted_evidence'].includes(row.role)&&row.status==='verified','SOURCE_UNVERIFIED_AUTHORITY');
  check(row.commit===(row.base==='design'?expectedDesign:policy.code_baseline)&&hex.test(row.commit),'SOURCE_BASELINE');
  check(row.blob===git('rev-parse',`${row.commit}:${row.path}`).toString().trim(),'SOURCE_BLOB_MISMATCH');
  check(git('cat-file','-t',row.blob).toString().trim()==='blob','SOURCE_NOT_BLOB');
  check(row.sha256===digest(blob(row.commit,row.path)),'SOURCE_DIGEST_MISMATCH');
 }
 return{status:'ACCEPT_CANDIDATE',design_baseline:expectedDesign,code_baseline:registry.code_baseline,sources:ids.size};
}

// The contract uses this deliberately small JSON Schema subset. Unsupported
// schema constructs are not introduced by the checked, immutable graph schema.
export function validateShape(value,schema,document=schema){
 if(schema.$ref){check(schema.$ref.startsWith('#/$defs/'),'SHAPE_REF');return validateShape(value,document.$defs[schema.$ref.slice(8)],document);}
 if('const'in schema)check(value===schema.const,'SHAPE_CONST');
 if(schema.enum)check(schema.enum.includes(value),'SHAPE_ENUM');
 if(schema.type==='object'){
  check(value!==null&&typeof value==='object'&&!Array.isArray(value),'SHAPE_OBJECT');
  for(const k of schema.required??[])check(Object.hasOwn(value,k),'SHAPE_REQUIRED');
  for(const[k,v]of Object.entries(value)){
   check(Object.hasOwn(schema.properties??{},k)||schema.additionalProperties!==false,'SHAPE_EXTRA');
   if(schema.properties?.[k])validateShape(v,schema.properties[k],document);
  }
 }else if(schema.type==='array'){
  check(Array.isArray(value)&&value.length<=(schema.maxItems??Infinity),'SHAPE_ARRAY');
  for(const item of value)validateShape(item,schema.items,document);
 }else if(schema.type==='string')check(typeof value==='string'&&[...value].length>=(schema.minLength??0)&&[...value].length<=(schema.maxLength??Infinity)&&(!schema.pattern||new RegExp(schema.pattern).test(value)),'SHAPE_STRING');
 else if(schema.type==='integer')check(Number.isSafeInteger(value),'SHAPE_INTEGER');
 return true;
}

export function validateGraphOutput(graph,schema){
 validateShape(graph,schema);
 const pointer=s=>s.replaceAll('~','~0').replaceAll('/','~1');
 const sections=['types','commands','transactions','deadlines','events','diagnostics','projections'];
 const policies=['program','roles','privacy','limits','state-layout'];
 const compare=(a,b)=>Buffer.compare(Buffer.from(a),Buffer.from(b));
 const ids=new Set();let previous=null;
 for(const n of graph.nodes){
  check(!ids.has(n.id),'GRAPH_DUPLICATE_NODE');
  check(previous===null||compare(previous,n.id)<0,'GRAPH_NODE_ORDER');
  const parts=n.id.split('/');
  if(n.kind==='declaration')check(parts.length===3&&sections.includes(parts[1])&&n.id===`decl/${parts[1]}/${pointer(n.name)}`,'GRAPH_NODE_ID');
  else check(n.id===`${n.kind}/${pointer(n.name)}`&&(n.kind!=='policy'||policies.includes(n.name)),'GRAPH_NODE_ID');
  previous=n.id;ids.add(n.id);
 }
 previous=null;
 for(const e of graph.edges){
  check(ids.has(e.from)&&ids.has(e.to),'GRAPH_EDGE_TARGET');
  const key=[e.from,e.to,e.kind];
  if(previous){
   let c=0;for(let i=0;i<3&&!c;i++)c=compare(previous[i],key[i]);
   check(c<0,'GRAPH_EDGE_ORDER_OR_DUPLICATE');
  }
  previous=key;
 }
 const {graph_id,...body}=graph;
 check(graph_id===digest(canonical(body)),'GRAPH_HASH');
 return true;
}

if(process.argv[1]&&path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  check(process.argv.length===4,'USAGE: node scripts/validate-v2-sources.mjs REGISTRY EXPECTED_DESIGN_COMMIT');
  const input=fs.readFileSync(process.argv[2]);check(input.length<=262144,'SOURCE_RESOURCE');
  console.log(JSON.stringify(validateRegistry(JSON.parse(input),process.argv[3])));
 }catch(error){console.error(error.message);process.exitCode=1;}
}
