import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {validateRegistry,validateShape,validateGraphOutput} from '../scripts/validate-v2-sources.mjs';

const load=name=>JSON.parse(fs.readFileSync(new URL('../docs/v2/'+name,import.meta.url)));
test('v2 source authority checks immutable members and refuses poisoned registries',()=>{
 const registry=load('source-registry.json'),base=registry.design_baseline;
 assert.equal(validateRegistry(registry,base).sources,registry.sources.length);
 const mutations=[
  r=>{r.design_baseline='main';},
  r=>{r.code_baseline='0'.repeat(40);},
  r=>{r.sources[0].commit=r.code_baseline;},
  r=>{r.sources[0].path='untracked.md';},
  r=>{r.sources[0].blob='0'.repeat(40);},
  r=>{r.sources[0].sha256='0'.repeat(64);},
  r=>{r.sources[0].status='HOLD';},
  r=>{r.sources[0].role='advisory';},
  r=>{r.sources[0].precedence=r.sources[1].precedence;},
  r=>{r.sources[1].id=r.sources[0].id;},
  r=>{r.sources.push(r.sources[0]);},
  r=>{r.sources.pop();},
  r=>{r.policy_sha256='0'.repeat(64);},
  r=>{r.policy_blob='0'.repeat(40);},
  r=>{r.extra=true;}
 ];
 for(const mutate of mutations){const r=structuredClone(registry);mutate(r);assert.throws(()=>validateRegistry(r,base));}
 assert.throws(()=>validateRegistry(registry,'main'));
});

test('v2 graph output contract accepts the fixture and rejects shape/version drift',()=>{
 const schema=load('graph-contract.schema.json'),good=load('graph-contract.fixture.json');
 assert.equal(validateShape(good,schema),true);
 assert.equal(validateGraphOutput(good,schema),true);
 for(const mutate of [
  v=>{v.schema_version=2;},v=>{v.language_version=3;},v=>{v.source_root='main';},
  v=>{v.impact_semantics='ALL_BEHAVIOR_PROVEN';},v=>{v.edges[0].kind='guessed';},
  v=>{delete v.nodes[0].owner;},v=>{v.nodes[0].extra=true;},v=>{delete v.graph_id;}
 ]){const v=structuredClone(good);mutate(v);assert.throws(()=>validateShape(v,schema));}
 for(const[mutate,code]of[
  [v=>{v.graph_id='0'.repeat(64);},'GRAPH_HASH'],
  [v=>{v.nodes.splice(1,0,v.nodes[0]);},'GRAPH_DUPLICATE_NODE'],
  [v=>{v.nodes.reverse();},'GRAPH_NODE_ORDER'],
  [v=>{v.edges[0].to='state/missing';},'GRAPH_EDGE_TARGET'],
  [v=>{v.edges.push(v.edges[0]);},'GRAPH_EDGE_ORDER_OR_DUPLICATE'],
  [v=>{v.edges.reverse();},'GRAPH_EDGE_ORDER_OR_DUPLICATE'],
  [v=>{v.nodes[0].id='decl/transactions/wrong';},'GRAPH_NODE_ID']
 ]){const v=structuredClone(good);mutate(v);assert.throws(()=>validateGraphOutput(v,schema),new RegExp(code));}
});
