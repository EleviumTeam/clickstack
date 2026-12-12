import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {root,canonical,sha,load} from '../scripts/common.mjs';
import {snapshotSource} from '../tools/modules/source.mjs';

test('composite source roots agree across canonical encoders and v1 loader refuses v2',()=>{
 const fixture=path.join(root,'docs/v2/project-source.fixture.json');
 const raw=fs.readFileSync(fixture),source=JSON.parse(raw);
 const roots=load(path.join(root,'docs/v2/project-source.roots.json'));
 assert.equal(raw.toString(),canonical(source));
 assert.equal(sha(raw),roots.project_root);
 assert.equal(sha(canonical(source.knowledge)),roots.knowledge_revision);
 const manifest=structuredClone(source.manifest);
 delete manifest.project_id;delete manifest.knowledge;manifest.schema_version=1;
 assert.equal(sha(canonical({domain:'clickstack.module-root',schema_version:1,manifest_sha256:sha(canonical(manifest)+'\n'),modules:manifest.modules})),roots.module_source_root);
 const temporary=fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-source-v2-'));
 try{
  fs.writeFileSync(path.join(temporary,'modules.project.json'),canonical(source.manifest)+'\n');
  // The actual old loader must stop on v2 metadata, before opening modules.
  assert.throws(()=>snapshotSource(path.join(temporary,'modules.project.json')),e=>e.code==='MOD_SCHEMA');
 }finally{fs.rmSync(temporary,{recursive:true});}
});
