import {test} from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {root,canonical,load} from '../scripts/common.mjs';
import {snapshotSource} from '../tools/modules/source.mjs';
import {assemble} from '../tools/modules/link.mjs';
import {validateGraphOutput} from '../scripts/validate-v2-sources.mjs';

test('source-built graph host exposes conservative views and rejects corrupt source',()=>{
 const source=snapshotSource(path.join(root,'fixtures/clickstack-modules/v1/counter-v2/modules.project.json'));
 const assembled=assemble(source,source.sourceRoot);
 const bundle={domain:'clickstack.module-bundle',schema_version:1,manifest:source.manifest,modules:Object.fromEntries(source.modules),program:assembled.program};
 const host=path.join(root,'target/release/clickstack-project-graph');
 function call(args,input=bundle){
  const r=spawnSync(host,args,{input:canonical(input),encoding:'utf8',timeout:10000,maxBuffer:5*1024*1024});
  if(r.error)throw r.error;assert.equal(r.stderr,'');return{status:r.status,...JSON.parse(r.stdout)};
 }
 const response=call(['graph']);assert.equal(response.status,0,JSON.stringify(response));
 const graph=response.payload;
 assert.equal(validateGraphOutput(graph,load(path.join(root,'docs/v2/graph-contract.schema.json'))),true);
 assert.equal(graph.source_root,source.sourceRoot);
 assert.equal(Object.hasOwn(response,'receipt'),false);
 const view=call(['inspect','decl/transactions/counter.advance']);
 assert.equal(view.status,0);assert.equal(view.payload.graph_id,graph.graph_id);
 assert.ok(view.payload.dependencies.some(e=>e.to==='state/value'&&e.kind==='write'));
 const impact=call(['impact','decl/transactions/counter.advance']);assert.equal(impact.status,0);
 assert.ok(impact.payload.affected_nodes.includes('decl/transactions/counter.next'));
 assert.ok(!impact.payload.affected_nodes.includes('decl/transactions/counter.close'));
 assert.equal(call(['impact','state/missing']).diagnostic.code,'PG_UNKNOWN_TARGET');
 assert.equal(call(['inspect']).diagnostic.code,'PG_ARGUMENTS');
 const corrupt=structuredClone(bundle);corrupt.manifest.modules[0].sha256='0'.repeat(64);
 assert.equal(call(['graph'],corrupt).diagnostic.code,'MA_BUNDLE_INVALID');
});
