import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {root,canonical,sha,load} from '../scripts/common.mjs';
import {clientConfig} from '../tools/team-memory/config.mjs';
import {inspectSource} from '../tools/team-memory/source.mjs';
const base=()=>structuredClone(load(path.join(root,'docs/v2/team-memory.fixture.json'),5242880));
function u64Bytes(){const source=base().request.source;source.modules.types.body.types.find(t=>t.id==='Count').max='__RAW_U64__';const raw=canonical(source.modules.types).replace('"__RAW_U64__"','18446744073709551615');source.manifest.modules.find(p=>p.name==='types').sha256=sha(raw+'\n');return Buffer.from(canonical(source).replace('"__RAW_U64__"','18446744073709551615'));}
test('native data inspection preserves accepted identities and does not invent qualification authority',()=>{
 const fixture=base(),raw=Buffer.from(canonical(fixture.request.source)),checked=inspectSource(raw,'counter');assert.deepEqual(checked.summary,fixture.summary);assert.deepEqual(checked.bytes,raw);assert.equal(checked.summary.authority,'DATA_SNAPSHOT_ONLY');assert.equal(Object.hasOwn(checked.summary,'status'),false);assert.equal(checked.records.length,2);
 const compatibility=load(path.join(root,'docs/v2/team-memory.compatibility.json'),5242880),nul=inspectSource(Buffer.from(canonical(compatibility.wire.request.source)),'counter');assert.deepEqual(nul.summary,compatibility.wire.summary);assert.ok(nul.knowledge.toString().includes('\\u0000'));assert.ok(!nul.knowledge.includes(0));
});
test('native inspection preserves the existing safe-integer source boundary instead of normalizing a wide value',()=>{
 const raw=u64Bytes();assert.notEqual(sha(canonical(JSON.parse(raw))),sha(raw));assert.throws(()=>inspectSource(raw,'counter'),/CM_SOURCE_INVALID/);
});
test('native source inspection refuses malformed, noncanonical, stale and foreign data',()=>{
 const value=base().request.source;
 for(const raw of [Buffer.from('{}'),Buffer.from(canonical(value)+'\n'),Buffer.from('{"domain":1,"domain":2}'),Buffer.from([255]),Buffer.alloc(4194305)])assert.throws(()=>inspectSource(raw,'counter'));
 assert.throws(()=>inspectSource(Buffer.from(canonical(value)),'other'),/CM_SOURCE_INVALID/);
 const changed=structuredClone(value);changed.knowledge.decisions[0].reason='poison';assert.throws(()=>inspectSource(Buffer.from(canonical(changed)),'counter'),/CM_SOURCE_INVALID/);
});
test('explicit complete connection config blocks ambient redirects and TLS URL overrides without network calls',()=>{
 const env={CLICKSTACK_MEMORY_DATABASE_URL:'postgresql://test:dummy@127.0.0.1:5433/testdb',PGHOST:'foreign.example',PGUSER:'wrong',PGDATABASE:'wrong',PGOPTIONS:'-c role=postgres'};
 const local=clientConfig(env);assert.equal(local.host,'127.0.0.1');assert.equal(local.user,'test');assert.equal(local.port,5433);assert.equal(local.database,'testdb');assert.equal(local.ssl,false);assert.equal(local.options,'-c search_path=pg_catalog');
 const remote=clientConfig({...env,CLICKSTACK_MEMORY_DATABASE_URL:'postgresql://test:dummy@memory.example.test/testdb'});assert.equal(remote.ssl.rejectUnauthorized,true);assert.ok(remote.ssl.checkServerIdentity('ignored',{subject:{CN:'foreign.example'}}));assert.ok(remote.connectionTimeoutMillis>0&&remote.query_timeout>0&&remote.lock_timeout>0);
 for(const url of ['postgresql://test:dummy@memory.example.test/testdb?sslmode=no-verify','postgresql://test@localhost/testdb','postgresql://test:dummy@localhost/testdb#fragment','postgresql://test%00fake:dummy@localhost/testdb','https://test:dummy@localhost/testdb'])assert.throws(()=>clientConfig({CLICKSTACK_MEMORY_DATABASE_URL:url}),/CM_CONFIG_/);
 assert.throws(()=>clientConfig({PGHOST:'ambient'}),/CM_CONFIG_REQUIRED/);
});
test('memory CLI does not auto-provision or connect with absent explicit configuration',()=>{
 const env=Object.fromEntries(Object.entries(process.env).filter(([k])=>!k.startsWith('CLICKSTACK_MEMORY_')));
 const r=spawnSync(process.execPath,[path.join(root,'bin/clickstack.mjs'),'memory','status','counter'],{env,encoding:'utf8',timeout:30000});assert.equal(r.status,1);const value=JSON.parse(r.stdout);assert.equal(value.error,'CM_CONFIG_REQUIRED');assert.equal(Object.hasOwn(value,'scope'),false);
});
