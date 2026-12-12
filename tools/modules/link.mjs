import {canonical,sha,limits,exact,fail} from './source.mjs';
export const sections=Object.freeze(['types','commands','transactions','deadlines','events','diagnostics','projections']);
const singles=['domain','schema_version','language_version','limits','privacy','roles','state'];
const builtins=new Set(['CL_WIRE_INVALID','CL_UNKNOWN_SCHEMA','CL_RESOURCE_LIMIT','CL_UNKNOWN_KIND','CL_DUPLICATE_ID','CL_UNKNOWN_REFERENCE','CL_TYPE_MISMATCH','CL_EFFECT_VIOLATION','CL_CAPABILITY_GAP','CL_QUALIFICATION_REQUIRED','CL_VALUE_OUT_OF_RANGE','BIT_INDEX_OUT_OF_RANGE','IDEMPOTENCY_CONFLICT','STALE_STATE','TERMINAL_IMMUTABLE','UNKNOWN']);
export const pointer=value=>String(value).replaceAll('~','~0').replaceAll('/','~1');
export function assemble(source,expectedRoot){
 if(typeof expectedRoot!=='string'||!/^[a-f0-9]{64}$/.test(expectedRoot)||expectedRoot!==source.sourceRoot)fail('MOD_EXPECTED_ROOT_MISMATCH');
 const {manifest,modules}=source;exact(manifest.link_order,sections);
 const origins=new Map(),symbols=new Map(),pool=Object.fromEntries(sections.map(kind=>[kind,new Map()]));
 for(const[name,module]of modules){
  for(const key of Object.keys(module.body))if(![...sections,...singles].includes(key))fail('MOD_UNKNOWN_BODY');
  for(const key of singles)if(Object.hasOwn(module.body,key)){if(key!=='state'&&name!==manifest.entry)fail('MOD_HEADER_OWNER');if(origins.has(key))fail('MOD_DUPLICATE');origins.set(key,{module:name,path:'/body/'+key,value:module.body[key]});}
  for(const kind of sections)if(Object.hasOwn(module.body,kind)){
   if(!Array.isArray(module.body[kind]))fail('MOD_SCHEMA');
   module.body[kind].forEach((value,i)=>{if(!value||typeof value!=='object'||Array.isArray(value))fail('MOD_SCHEMA');const id=kind==='diagnostics'?value.code:value.id;if(typeof id!=='string'||pool[kind].has(id))fail('MOD_DUPLICATE');pool[kind].set(id,value);symbols.set(kind+':'+id,{module:name,path:`/body/${kind}/${i}`});});
  }
 }
 if(!modules.has(manifest.entry))fail('MOD_ENTRY');
 const visiting=new Set(),visited=new Set();
 function visit(name){if(visiting.has(name))fail('MOD_CYCLE');if(visited.has(name))return;const module=modules.get(name);if(!module)fail('MOD_MISSING_MODULE');visiting.add(name);module.imports.forEach(visit);visiting.delete(name);visited.add(name);}
 visit(manifest.entry);if(visited.size!==modules.size)fail('MOD_UNREACHABLE');
 const program={};
 for(const key of singles){const origin=origins.get(key);if(!origin)fail('MOD_MISSING_SECTION');program[key]=origin.value;}
 if(program.domain!=='clickstack.program'||program.schema_version!==1||program.language_version!==manifest.language_version)fail('MOD_BACKEND_VERSION');
 for(const kind of sections){const order=manifest.link_order[kind];if(!Array.isArray(order)||order.length!==pool[kind].size||new Set(order).size!==order.length||order.some(id=>!pool[kind].has(id)))fail('MOD_LINK_ORDER');program[kind]=order.map(id=>pool[kind].get(id));}
 function use(module,kind,id){const target=symbols.get(kind+':'+id);if(!target)fail('MOD_UNKNOWN_REFERENCE');if(target.module!==module&&!modules.get(module).imports.includes(target.module))fail('MOD_MISSING_IMPORT');}
 if(!program.state||typeof program.state.fields!=='object'||!program.roles||!program.privacy||typeof program.privacy.fields!=='object')fail('MOD_SCHEMA');
 const stateOrigin=origins.get('state').module;
 function walk(value,module){
  if(!value||typeof value!=='object')return;
  if(typeof value.target==='string'&&value.target.startsWith('state.'))walk({kind:'ref',path:value.target},module);
  if(value.kind==='const'){use(module,'types',value.type);return;}
  if(value.kind==='bool_to_u64')use(module,'types',value.type);
  if(value.kind==='ref'&&typeof value.path==='string'&&/^(state|before)\./.test(value.path)){const pieces=value.path.split('.');if(pieces.length!==2||!Object.hasOwn(program.state.fields,pieces[1]))fail('MOD_UNKNOWN_REFERENCE');if(module!==stateOrigin&&!modules.get(module).imports.includes(stateOrigin))fail('MOD_MISSING_IMPORT');}
  Object.values(value).forEach(child=>walk(child,module));
 }
 for(const[name,module]of modules){
  for(const type of module.body.types??[]){for(const id of Object.values(type.fields??{}))use(name,'types',id);if(type.item_type)use(name,'types',type.item_type);}
  for(const command of module.body.commands??[]){use(name,'types',command.input);use(name,'transactions',command.transaction);}
  for(const transaction of module.body.transactions??[]){
   use(name,'types',transaction.input);if(!transaction.trigger||!Array.isArray(transaction.steps))fail('MOD_SCHEMA');if(transaction.trigger.command)use(name,'commands',transaction.trigger.command);if(transaction.trigger.deadline)use(name,'deadlines',transaction.trigger.deadline);
   for(const step of transaction.steps){if(step.code&&!builtins.has(step.code))use(name,'diagnostics',step.code);if(step.event_type)use(name,'events',step.event_type);if(step.deadline_id)use(name,'deadlines',step.deadline_id);}walk(transaction,name);
  }
  for(const event of module.body.events??[])use(name,'types',event.payload);
  for(const deadline of module.body.deadlines??[]){use(name,'types',deadline.payload);use(name,'transactions',deadline.event_type);}
  for(const diagnostic of module.body.diagnostics??[])use(name,'types',diagnostic.details_type);
  for(const projection of module.body.projections??[])walk(projection,name);
 }
 use(stateOrigin,'types',program.state.type);Object.values(program.state.fields).forEach(id=>use(stateOrigin,'types',id));
 const roleOrigin=origins.get('roles').module;for(const[key,id]of Object.entries(program.roles))if(key!=='terminal_path')use(roleOrigin,'types',id);
 if(!/^state\.[^.]+$/.test(program.roles.terminal_path))fail('MOD_UNKNOWN_REFERENCE');walk({kind:'ref',path:program.roles.terminal_path},roleOrigin);
 for(const field of Object.keys(program.privacy.fields)){if(!/^state\.[^.]+$/.test(field))fail('MOD_UNKNOWN_REFERENCE');walk({kind:'ref',path:field},origins.get('privacy').module);}
 const flat=Buffer.from(canonical(program)+'\n');if(flat.length>limits.flat)fail('MOD_FLAT_RESOURCE');
 const map=Object.create(null),sourceMap={domain:'clickstack.module-source-map',schema_version:1,module_root:source.sourceRoot,flat_sha256:sha(flat),origins:map};
 let mapBytes=Buffer.byteLength(canonical(sourceMap)+'\n'),entries=0;
 function add(to,origin){if(Object.hasOwn(map,to))fail('MOD_MAP_INTEGRITY');mapBytes+=Buffer.byteLength(JSON.stringify(to))+1+Buffer.byteLength(canonical(origin))+(entries?1:0);if(mapBytes>limits.map)fail('MOD_MAP_RESOURCE');map[to]=origin;entries++;}
 function mapped(value,to,from){add(to,{module:from.module,path:from.path});if(value&&typeof value==='object')for(const[key,child]of Object.entries(value))mapped(child,to+'/'+pointer(key),{module:from.module,path:from.path+'/'+pointer(key)});}
 add('',{kind:'ASSEMBLY_ROOT'});
 for(const key of singles)mapped(program[key],'/'+key,origins.get(key));
 for(const kind of sections){add('/'+kind,{kind:'MANIFEST_ORDER',path:'/link_order/'+kind});manifest.link_order[kind].forEach((id,i)=>mapped(program[kind][i],`/${kind}/${i}`,symbols.get(kind+':'+id)));}
 const mapFile=Buffer.from(canonical(sourceMap)+'\n');if(mapFile.length>limits.map||mapFile.length!==mapBytes)fail('MOD_MAP_RESOURCE');
 return{status:'ASSEMBLED_UNQUALIFIED',source,program,flat,sourceMap,mapFile};
}
