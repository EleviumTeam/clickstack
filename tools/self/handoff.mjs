#!/usr/bin/env node
// Produce a fresh, source-linked SDK task handoff for a coding agent.
import {root,canonical} from '../../scripts/common.mjs';
import {selfContext} from './source.mjs';

try {
 const args=process.argv.slice(2);
 if(args.length>1)throw new Error('SS_USAGE');
 const context=selfContext(root,args[0]);
 const handoff={
  ok:true,domain:'clickstack.sdk-agent-handoff',schema_version:1,
  authority:context.authority,native_code_verified:false,release_authorized:false,
  sdk_head:context.sdk_head,knowledge_project_root:context.knowledge_project_root,
  knowledge_revision:context.knowledge_revision,bindings_sha256:context.bindings_sha256,
  task:context.task,task_sha256:context.task_sha256,components:context.components,
  instructions:[
   'Read this exact task, the source-linked decisions and the referenced source before proposing an SDK change.',
   'If the task or source has advanced, rerun this handoff; do not reuse this output as verification authority.',
   'Use the native SDK contribution workflow for Rust/JavaScript and the existing prepare/apply workflow only for supported ClickStack declarations.',
   'Report the actual checks, review and delivery state separately.'
  ]
 };
 process.stdout.write(canonical(handoff)+'\n');
} catch(error) {
 process.stdout.write(canonical({ok:false,error:error.message.startsWith('SS_')?error.message:'SS_OPERATION_FAILED'})+'\n');
 process.exitCode=1;
}
