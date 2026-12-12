// Generic outer artifact admission. This identity grants no language/release authority.
import { createHash } from 'node:crypto';
export const canonicalBuildJson = x => Array.isArray(x) ? `[${x.map(canonicalBuildJson).join(',')}]` : x && typeof x === 'object' ? `{${Object.keys(x).sort().map(k => `${JSON.stringify(k)}:${canonicalBuildJson(x[k])}`).join(',')}}` : JSON.stringify(x);
export const buildSha256 = x => createHash('sha256').update(x).digest('hex');
// Accepted memory addendum 4b876df; S2/M2 and base ABI remain frozen.
export const WIDE_BUILD_PROFILE = Object.freeze({
  base_wasm_abi_sha256:'4a5ec598b64c5af42bfa21b2d3c43f678971358b1ec56347de3f68a7f0fbf791',
  build_profile_id:'clickstack-language-v2-wide-64mib-v1',
  effective_wasm_abi_sha256:'def0f201ea85c81f873469f4752cc52ba6d59fa4e1914b6385c9e05ceccc063c',
  language_version:2, linear_memory_initial_bytes:1179648, linear_memory_max_bytes:67108864,
  load_protocol_version:2, qualification_profile:'experimental-language-qualification-v2',
  schema_sha256:'8c8ac060edea1f2b339a0286f11079d80920961962166162b9a87c4514b5069a',
  semantics_sha256:'cf3c1b1969f1ba55a047c53fe16f7d04be541076d100cb83688be50ee4b96d78',
});
function reject(message) { throw new Error(`CL_BUILD_PROFILE_INVALID: ${message}`); }
export function moduleMemoryLimits(bytes) {
  if (!WebAssembly.validate(bytes)) reject('invalid Wasm');
  const module = new WebAssembly.Module(bytes);
  if(WebAssembly.Module.imports(module).some(x=>x.kind==='memory')) reject('imported memory');
  let offset=8,found=null;
  function leb(end=bytes.length) {let value=0,shift=0;for(let i=0;i<5;i++){if(offset>=end)reject('truncated LEB');const byte=bytes[offset++];value+=(byte&127)*2**shift;if(!(byte&128)){if(value>0xffffffff)reject('LEB range');return value;}shift+=7;}reject('LEB range');}
  while(offset<bytes.length){const id=bytes[offset++],size=leb(),end=offset+size;if(end>bytes.length)reject('section range');if(id===5){if(found||leb(end)!==1)reject('memory count');if(leb(end)!==1)reject('unshared wasm32 memory with explicit maximum required');const initial=leb(end)*65536,max=leb(end)*65536;if(offset!==end)reject('memory section');found={initial,max};}offset=end;}
  if(!found)reject('missing memory');return found;
}
function verifyProfile(identity) {
  const keys=['domain','schema_version','wasm_sha256',...Object.keys(WIDE_BUILD_PROFILE)].sort();
  if(!identity||typeof identity!=='object'||Array.isArray(identity)||JSON.stringify(Object.keys(identity).sort())!==JSON.stringify(keys))reject('closed identity');
  if(identity.domain!=='clickstack.language-wasm-build-identity'||identity.schema_version!==1)reject('identity version');
  for(const [key,value]of Object.entries(WIDE_BUILD_PROFILE))if(identity[key]!==value)reject(key);
  if(typeof identity.wasm_sha256!=='string'||!/^[a-f0-9]{64}$/.test(identity.wasm_sha256))reject('module hash');
}
export function createWideBuildIdentity(wasmBytes) {
  const identity={domain:'clickstack.language-wasm-build-identity',schema_version:1,...WIDE_BUILD_PROFILE,wasm_sha256:buildSha256(wasmBytes)};
  verifyProfile(identity);
  const memory=moduleMemoryLimits(wasmBytes);
  if(memory.initial!==identity.linear_memory_initial_bytes||memory.max!==identity.linear_memory_max_bytes)reject('actual memory limits');
  return identity;
}
export function verifyWideBuildIdentity(wasmBytes, identityBytes, admittedIdentitySha256) {
  const text=Buffer.from(identityBytes).toString('utf8');let identity;
  try{identity=JSON.parse(text);}catch{reject('identity JSON');}
  verifyProfile(identity);
  const canonical=canonicalBuildJson(identity);
  if(text!==canonical&&text!==canonical+'\n')reject('identity framing');
  if(typeof admittedIdentitySha256!=='string'||!/^[a-f0-9]{64}$/.test(admittedIdentitySha256)||buildSha256(canonical)!==admittedIdentitySha256)reject('operator-admitted identity hash');
  if(identity.wasm_sha256!==buildSha256(wasmBytes))reject('actual module hash');
  const memory=moduleMemoryLimits(wasmBytes);
  if(memory.initial!==identity.linear_memory_initial_bytes||memory.max!==identity.linear_memory_max_bytes)reject('actual memory limits');
  return identity;
}
