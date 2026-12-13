# Revision-bound on-demand agent views

## Outcome and authority

An agent can inspect one supported declaration/state/policy node without reading
all module bodies: its interface, exact body, conservative consumers/impact,
direct static effects or complete applicable knowledge. Every view is derived
from a freshly parsed typed ProjectSource and bound to its exact full root.
Code baseline: accepted P07 e8877b90fc2b8862d7b316656dd98a2e45ff8b9f.

Views are DATA_VIEW_ONLY, never a prepared task, qualification, cache token,
source edit or release authority. No provider, database, Git mutation or module
execution is involved. Actual edits still require normal prepared/qualified
application; views cannot replace its frozen mandatory obligations.
No five-million-line capacity or performance/agent benchmark claim is introduced.

## Explicit view API

Rust: ProjectSource::view(node_id,view_kind) -> Result<Value>. It always builds
the existing ProjectGraph from that immutable verified bundle and reads existing
ProjectKnowledge; serialized graphs/views cannot construct this source/session.
Kinds: interface,body,consumers,effects,knowledge. Target IDs use the existing
exact graph node ID/JSON-pointer escaping. Require an existing graph node; unknown
kind/target and graph/resource errors fail without a partial success.

The complete existing graph node metadata (id,kind,owner,name) accompanies data.
For declaration nodes, use the actual owning module and original section/id;
never treat an arbitrary JSON pointer as a source lookup capability. Seven
sections: types,commands,transactions,deadlines,events,diagnostics,projections.
State/policy nodes follow the existing graph's validated owner/name mapping.

- body: exact verified declaration JSON. For a state field: declared type,
  initial value and effective privacy (explicit field value or default). For
  policy/program: domain/schema_version/language_version; policy/state-layout:
  the complete state value; other policy nodes: the exact roles/privacy/limits.
- interface: same data except transaction.steps omitted, with explicit
  omitted_fields=["steps"]. Other supported nodes return their complete body and
  omitted_fields=[]. Projections have no independent declared return annotation,
  so retain their field expressions rather than invent inferred signature types.
  This is the declared interface view, not a proven behavior/independence summary.
- consumers: exact sorted direct incoming typed graph edges plus complete
  conservative graph.impact([node_id]). Cycles terminate through the existing
  visited-set closure. Label possible static interference, not exact call sites.
- effects: exact direct read/write/emit/deadline/trigger/reference/type/interference/policy edges
  for the selected node, preserving graph edge kinds. Include direct transaction
  dispatch targets for commands/deadlines where the existing graph provides them;
  do not pretend a command's direct edge set is its transitive runtime behavior.
  No new effect inference or interpretation of literal payload objects is added.
- knowledge: the complete existing knowledge.context(bundle,[node_id]), including
  mandatory_rules and relevant accepted decisions/reasons. Use its existing
  project-scope, predicate-state-read and conservative impact selection unchanged.
  Overflow fails; no top-K, filtering or truncation. This covers the base source
  target only; actual candidate verification can add obligations from its new
  dependencies and still performs the existing base/candidate union check.

## Response, budgets and cache invalidation

Native response domain clickstack.project-view, schema_version1:
project_id,project_root,knowledge_revision,graph_id,analyzer_version,
viewer_version="clickstack.views/1",view_kind,node,view_id,data,omitted_fields,
complete_for_view=true,truncated=false,cache_policy=RECOMPUTE,
edit_preparation_required=true,mandatory_obligations_included=(kind==knowledge),
obligation_scope=BASE_SOURCE_TARGET_ONLY,
impact_semantics=CONSERVATIVE_STATIC_NOT_BEHAVIORAL_PROOF,
authority=DATA_VIEW_ONLY,release_authorized=false.

view_id=SHA256(canonical complete response without view_id). The full project root
binds every source module/header/import/order, project ID and all knowledge.
graph_id additionally binds analyzer/language/schema/semantics identity. Changing
any of those inputs changes the response identity even when selected body data
is unchanged. viewer_version explicitly versions the selection protocol.

No persistent/global cache or Salsa dependency is installed. RECOMPUTE is the
chosen safe invalidation policy: every call revalidates the full supported source
and graph. Coarse full-root binding is deliberate; this adds bounded on-demand
output, not lazy source loading or incremental semantic reuse. External display
caches must compare full project root and exact native host SHA as well as view
identity; cached data never grants a verifier shortcut. Module verification and
source byte/module count limits remain unchanged.

The entire canonical response, including metadata/obligations, must fit262144B.
No successful partial/truncated response, silent field removal or fake complete
flag. Interface's declared omission is part of that view definition, not an
unreported context-budget truncation. Mandatory knowledge retains its existing
256KiB bound; wrapper overhead may cause a view resource error, never rule loss.
Root-bound views describe a snapshot, not a promise the working tree stays current.

## Native/Node wire and actual source observation

Add a separate canonical request domain clickstack.project-view-request,
schema_version1,project_id,project_root,source,node_id,view_kind. Exact closed
fields; raw request SHA supplied through the existing pinned regular-file host
call. Request<=5MiB, finite outer parser; unchanged inner ProjectSource still
parses with its original4MiB/depth64 limits. Compare expected project/root to the
actual typed source. Never relax the original preparation/store wires.

Add read-only view-source action to the existing native host. Existing action
signatures and outer TEST_ONLY_ADMITTED_ROOT/release=false transport envelope
remain unchanged; the returned view itself only claims DATA_VIEW_ONLY. No store
or proposal input is consumed; do not call the runtime or repository commit.

CLI: view-v2 PROJECT NODE_ID VIEW_KIND [EXPECTED_PROJECT_ROOT]. Optional expected
root is64 lowercase hexadecimal; if supplied, refuse a mismatching current source.
Read the actual project using the existing descriptor-pinned complete snapshot
including knowledge; compare before/after roots, full source-file pins and root
inode identity around the actual native call. Reject source/knowledge/inode drift.
Use the pinned .clickstack/project-toolchain host. Temporary request files are
private/exclusive/regular, bounded and removed after the call; no project writes.
No Git clean/index/HEAD condition is asserted by this read-only display command.

CLI output: ok=true,view=<native response>,host_sha256=<actual pinned host hash>,
source_snapshot_rechecked=true. Validate exact response headers, expected root,
knowledge revision, requested target/kind, full response size and its canonical
view_id. Saved view JSON is never an input to an apply/preparation/verification
API. Re-read source even when the caller provides a matching old expected root.

## Scope and precode/acceptance proof

Allowed production: new project_authoring/views.rs and focused tests, small
ProjectSource/project_authoring exports, read-only host dispatch; new Node
project-authoring/views.mjs and explicit CLI/help/generated-agent guidance.
Reuse existing graph/knowledge/source APIs without changing their meaning or
existing command wires. Setup naturally rebuilds/pins the existing host; no new
binary/provider/server/dependency. No runtime/Wasm, DB/model, state evolution,
compositional skipping, global acceptance or other application changes.

Serena resolved ProjectGraph::inspect and ProjectKnowledge::context at the exact
accepted worktree. Source reads confirmed ProjectSource's public checked bundle/
knowledge/audit APIs and graph owner/node/edge/impact structure. Node views can
reuse snapshotProject/callHost/pinned config. Installed Serena is Rust-only;
Node paths were inspected directly. No missing ownership seam requires a new
language parser or duplicate graph/knowledge algorithm.

Before code: schema/fixture and reference checks for response identity, explicit
omission/mandatory flags, all view kinds, changed-root/version invalidation,
unknown target/kind and output-budget failure; source registry and independent
source acceptance. These are design checks, not actual view implementation proof.
After code: real native/API/CLI views for all node/section kinds; exact source and
interface omission; stable repeat and changed body/type/import/policy/knowledge/
viewer inputs; shared state/event/deadline consumers and cycles; complete mandatory
predicate/project-scoped rules/reasons; literal payloads cannot create edges;
unknown/noncanonical/stale/poisoned request or wrong pins; resource overflow;
actual source drift and unsafe paths refuse output; no project/index/HEAD writes.
Run focused Rust checks, rebuilt actual host, legacy/native/Wasm and relevant CLI
checks. Independent exact-commit review remains required before acceptance.
