#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { verifyWideBuildIdentity, moduleMemoryLimits } from './language-build-profile.mjs';

const canonical = value => {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') return `{${Object.keys(value).sort().map(key => `${JSON.stringify(key)}:${canonical(value[key])}`).join(',')}}`;
  return JSON.stringify(value);
};
const [wasmPath, manifestPath, fixturePath, identityPath, admittedIdentitySha256] = process.argv.slice(2);
if (!fixturePath) throw new Error('usage: run-clickstack-language.mjs WASM MANIFEST FIXTURE');
const manifest = JSON.parse(fs.readFileSync(manifestPath));
const fixture = JSON.parse(fs.readFileSync(fixturePath));
const root = path.dirname(manifestPath);
const selected = manifest.applications.find(value => value.path === fixture.program || value.artifact === fixture.program);
if (!selected) throw new Error(`unknown fixture program: ${fixture.program}`);
const programBytes = fs.readFileSync(path.join(root, selected.artifact));
const program = JSON.parse(programBytes);
const receipt = JSON.parse(fs.readFileSync(path.join(root, manifest.qualification_receipt)));
const qualificationManifest = JSON.parse(fs.readFileSync(path.join(root, manifest.qualification_manifest)));
const wasmBytes = fs.readFileSync(wasmPath);
if(manifest.language_version === 2) {
  if(!identityPath) throw new Error('V2 requires explicit admitted wide build identity');
  const identity=verifyWideBuildIdentity(wasmBytes,fs.readFileSync(identityPath),admittedIdentitySha256);
  if(identity.schema_sha256!==manifest.language_schema_sha256 || identity.semantics_sha256!==manifest.semantics_sha256)throw new Error('mixed build/language identity');
} else {
  if(identityPath || moduleMemoryLimits(wasmBytes).max !== 16777216) throw new Error('V1 requires legacy memory profile');
}
const instance = await WebAssembly.instantiate(wasmBytes, { env: { entropy: () => 1 } });
const api = instance.instance.exports;

function call(name, input, reserve = api.reserve) {
  const bytes = Buffer.from(canonical(input));
  const pointer = reserve(bytes.length);
  if (!pointer) throw new Error(`${name}: reserve failed`);
  new Uint8Array(api.memory.buffer, pointer, bytes.length).set(bytes);
  api[name](pointer, bytes.length);
  const response = JSON.parse(Buffer.from(new Uint8Array(api.memory.buffer, api.response_ptr(), api.response_len())));
  api.response_release();
  return response;
}

const wide = manifest.language_version === 2;
if (![1, 2].includes(manifest.language_version) || program.language_version !== manifest.language_version
    || receipt.language_version !== manifest.language_version || qualificationManifest.language_version !== manifest.language_version
    || receipt.language_schema_sha256 !== manifest.language_schema_sha256
    || receipt.semantics_sha256 !== manifest.semantics_sha256
    || qualificationManifest.language_schema_sha256 !== manifest.language_schema_sha256
    || qualificationManifest.semantics_sha256 !== manifest.semantics_sha256) throw new Error('inconsistent language profile');
const loaded = call(wide ? 'load_verified_program_v2' : 'load_verified_program', {
  admissibility_receipt: receipt,
  application_path: selected.path,
  authority: manifest.authority,
  program_bytes_base64: programBytes.toString('base64'),
  protocol_version: wide ? 2 : 1,
  qualification_manifest: qualificationManifest,
}, wide ? api.reserve_program_v2 : api.reserve);
if (!loaded.ok) { console.log(canonical(loaded)); process.exit(1); }
const started = call('start_session', {
  initial_state: fixture.initial_state ?? program.state.initial,
  program_handle: loaded.payload.program_handle,
  session_id: fixture.session_id,
});
if (!started.ok) { console.log(canonical(started)); process.exit(1); }
const sessionHandle = started.payload.session_handle;
let last = started;
let authoritativeNowMs = 0;
for (const operation of fixture.operations) {
  if (operation.kind === 'command') {
    last = call('advance_time', { authoritative_now_ms: authoritativeNowMs, session_handle: sessionHandle });
    if (!last.ok) break;
    const { kind: _kind, ...input } = operation;
    last = call('apply_command', { ...input, session_handle: sessionHandle });
  } else if (operation.kind === 'advance_time') {
    authoritativeNowMs = operation.authoritative_now_ms;
    last = call('advance_time', {
      authoritative_now_ms: authoritativeNowMs,
      session_handle: sessionHandle,
    });
  } else if (operation.kind === 'project') {
    last = call('project', { projection_id: operation.projection_id, session_handle: sessionHandle });
  } else {
    throw new Error(`unknown fixture operation: ${operation.kind}`);
  }
  if (!last.ok) break;
}
console.log(canonical(last));
process.exit(last.ok ? 0 : 1);
