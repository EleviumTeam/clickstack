import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {root,load} from '../scripts/common.mjs';
import {createWideBuildIdentity} from '../tools/wasm/language-build-profile.mjs';
test('source-built Wasm enforces memory identity and input-channel reservations',async()=>{
 const tools=load(path.join(root,'.clickstack/toolchain.json'),16384),bytes=fs.readFileSync(tools.toolchain.wasm.path);
 const identity=createWideBuildIdentity(bytes);assert.equal(identity.linear_memory_max_bytes,67108864);
 const {instance}=await WebAssembly.instantiate(bytes,{}),api=instance.exports;
 const response=()=>JSON.parse(Buffer.from(new Uint8Array(api.memory.buffer,api.response_ptr(),api.response_len())));
 assert.equal(api.reserve_program_v2(2097153),0);assert.equal(response().diagnostics[0].code,'CL_RESOURCE_LIMIT');
 const pointer=api.reserve(1);assert.ok(pointer);new Uint8Array(api.memory.buffer,pointer,1)[0]=123;
 assert.equal(api.load_verified_program_v2(pointer,1),1);assert.equal(response().diagnostics[0].code,'CL_WIRE_INVALID');
 assert.equal(api.load_verified_program(pointer,1),1,'A failed reservation attempt must be consumed');
 assert.equal(api.reserve(0),0);assert.equal(response().diagnostics[0].code,'CL_WIRE_INVALID');
});
