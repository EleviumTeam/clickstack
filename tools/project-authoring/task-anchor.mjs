// A digest of the complete operator task and its exact project source.
// Approval is supplied by the operator outside the proposing agent's authority.
import {canonical,sha} from '../../scripts/common.mjs';

export function taskAnchor(source,task){
 return sha(canonical({domain:'clickstack.operator-task-anchor',schema_version:1,
  project_id:source.manifest.project_id,project_root:sha(canonical(source)),
  knowledge_revision:source.manifest.knowledge.sha256,
  task:task.task,scope:task.scope,targets:task.targets,profile:task.profile}));
}
