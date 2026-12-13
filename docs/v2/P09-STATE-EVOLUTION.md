# Explicit declared-interface and logical-state evolution

## Supported outcome and boundary

An agent can compare two verified source revisions, see changed declared
interfaces, freeze a supported compatibility/migration plan, and convert an exact
old logical-state snapshot to a typed/rule-checked snapshot for the new revision.
Code baseline: accepted P08 2a47ed565316b2f65f4c1e4e64a2e8e470d4470e.

This packet is a pure compatibility/data transformation API. It does not apply or
accept candidate source, commit a project root, change Git, alter a database, or
restore a live Session. Native candidate qualification/application remains its
existing separate gate. No evolution audit/serialized snapshot can construct a
ProjectVerification or replace those checks. Session counters, dedup receipts,
pending events/deadlines and live workers are not logical state fields; no claim
is made that these runtime checkpoint objects were migrated or restored.

The initial supported profiles are explicit and conservative:
1. same_declared_interface: rebind unchanged logical-state data to a new source
   root only when its typed state schema, complete declared-interface signatures,
   project ID, language profile and frozen knowledge are unchanged. Transaction
   steps may differ; this is not a proof of behavioral compatibility.
2. add_private_scalar_field: preserve every old logical field and add one named
   bool or bounded_u64 field with an explicit typed default and PRIVATE visibility.
   The candidate must equal the exact derived structural patch; unrelated source,
   old type/field/default/privacy/rule changes are refused. No implicit rename,
   removal, narrowing/widening, repair, lossy conversion or arbitrary script.

No production/live application migration or general schema-migration capability
is implied. Applications own checkpoint/transaction/rollout policy. These bounded
profiles provide usable typed snapshot conversion without introducing another
commit algorithm or widening existing Native receipt formats.

## Derived interfaces and state-schema identity

Add analyze_project_evolution(base,candidate) -> Result<Value>, accepting only
opaque verified ProjectSource values for the same project. Derive each graph
node's declared interface from P08's exact body/interface selection; do not infer
a new graph or language parser. Transaction steps alone are omitted, and the
other declared bodies remain conservative interfaces, including projection field
expressions. Reuse/factor the P08 private selection helper, keeping P08 output
unchanged. Compare node metadata plus canonical selected data independently of
full-root view_id, which deliberately changes for every source modification.

Return sorted added/removed/changed node records with before/after interface
SHA256s and owner/name metadata; no successful truncated comparison. Include
base/candidate source roots, knowledge revisions, language/analyzer/evolution
versions and state-schema fingerprints. Report DECLARED_INTERFACE_COMPARISON_ONLY,
behavioral_compatibility=NOT_PROVEN, authority=EVOLUTION_DATA_ONLY,
release_authorized=false; analysis_id hashes the complete canonical report without
its own ID. Entire report<=262144B; unknown graph/source or overflow fails.

State-schema fingerprint is SHA256 of canonical descriptor:
{domain:"clickstack.logical-state-schema",schema_version:1,project_id,
state_type:<declared program state type>,fields:<complete state field/type map>,
types:<all type declarations transitively reachable from the state type>}.
Use existing verified graph type edges, sorted IDs and a visited set. Preserve
complete type bodies/bounds/brands, not just type names. Initial values/privacy
are bound by full project root and interface comparison, not this shape hash.
No external cache/summary can provide the descriptor. Interfaces are a
conservative declared boundary, not formal behavioral summaries.

## Frozen plan and opaque migration stage

New canonical plan domain clickstack.logical-state-evolution-plan, schema_version1,
project_id,base_project_root,candidate_project_root,base_state_schema_sha256,
candidate_state_schema_sha256,interface_delta_sha256,operation. Plan<=16384B,
depth<=16, exact closed fields. interface_delta_sha256 binds the complete sorted
interface delta from actual analysis. plan_id=SHA256(canonical plan). Both project
roots and all hashes are actual derived identities, never chosen independently.

operation is exactly {kind:"same_declared_interface"} or
{kind:"add_private_scalar_field",field,type,default,visibility:"PRIVATE"}.
New field is a fresh ASCII [A-Za-z_][A-Za-z0-9_]{0,63} identifier. Type must be an
existing bool or bounded_u64 declaration; no new type declaration is added.

ProjectEvolution::prepare(base,candidate,canonical_plan) returns an opaque
non-deserializable stage holding both checked sources, descriptor/analysis/plan
bindings and selected transformation. Reject wrong project/root/schema/delta,
unchanged source root, unknown profile, changed frozen knowledge or language.

For same_declared_interface require identical descriptors and an empty complete
interface delta. Preserve supplied state bytes/values; update only snapshot
source/schema identity. A changed initial value or projection expression is
conservatively an interface change and requires a different supported profile.

For add_private_scalar_field derive the entire expected candidate from the base:
add field/type to the state layout and its existing record type declaration,
add the exact default to state.initial, and add an explicit PRIVATE privacy field.
Add only the required type-provider imports to the state/type owning modules if
not already present. Preserve topology, all other imports/source/headers/types/
old state fields and their defaults, knowledge and link order; recalculate only
affected canonical module hash pins. Candidate canonical source must equal this
exact expected source. Full existing native type/effect/source checks still run.

Reject an existing state field/type alias collision, unsupported field type,
invalid typed default or state record type used by other declarations: adding a
required member to a shared public input/output type is not automatically safe.
The existing graph's incoming declaration type consumers identify that escape;
policy/state-layout itself is allowed. Do not silently reinterpret these cases
as compatible. Other interface changes are reportable by analyze but unsupported
by the initial migration profiles.

## Logical snapshot and transformation

New canonical snapshot domain clickstack.logical-state-snapshot, schema_version1,
project_id,project_root,state_schema_sha256,state,snapshot_id. snapshot_id hashes
the entire canonical body without its own ID. Snapshot<=2097152B; state<=1048576B
and the original state depth64 bound; finite outer parser allows its one wrapper
level. Existing state type/byte/projection bounds remain enforced, not increased.

Provide a data-only snapshot_project_state(source,canonical_state) helper. Parse
strict canonical state JSON, validate it through the real VerifiedProgram and
Session::start(...,Some(state)), then evaluate all accepted frozen invariants via
existing knowledge.evaluate_state with policy/program impact (whole project).
Require complete evaluation/all_hold, never remove a rule to admit a snapshot.
Session::start is a fresh temporary type/projection validator here, not a restored
runtime; none of its counters/queues is represented by the output snapshot.

ProjectEvolution::migrate_state(snapshot_bytes) reparses/rechecks the exact old
snapshot, hash, project/root/schema and typed state/invariants. Apply the fixed
pure transformation, preserving all old JSON values exactly, then validate the
new state and all frozen rules against the candidate. A resource overflow, false
rule, extra/missing/wrong typed old field or malformed/partial/stale snapshot fails
without a result. No repair/default insertion for old fields is allowed.

Return closed clickstack.logical-state-migration-result/schema1 containing project,
base/candidate roots, plan_id, old snapshot ID, complete new snapshot, before/after
state hashes, complete rule IDs/check results, authority=STATE_DATA_MIGRATION_ONLY,
release_authorized=false, source_applied=false,runtime_checkpoint_restored=false,
proof_level=TYPED_LOGICAL_STATE_CONVERSION_ONLY. migration_id hashes complete
canonical result without itself. Entire result<=3145728B; no truncation. Actual
candidate behavior still needs independent actual qualification, especially state
byte/resource effects of the new field on future commands.

Serialization is output data, not a migration/qualification stage. Reuse always
revalidates full snapshots and the opaque source/plan; truncated output or a
saved claimed PASS cannot skip checks. A crash/interruption changes no project,
input snapshot, Git, DB or live Session: the API and CLI perform no such writes.
Applications must persist a complete checked output through their own transaction.

## Read-only host/CLI integration

Explicit commands:
- evolution-analyze-v2 BASE_PROJECT CANDIDATE_PROJECT
- state-snapshot-v2 PROJECT STATE_JSON STATE_RAW_SHA256
- state-migrate-v2 BASE_PROJECT CANDIDATE_PROJECT PLAN_JSON PLAN_RAW_SHA256 SNAPSHOT_JSON SNAPSHOT_RAW_SHA256

Owner-supplied raw file hashes and strict canonical files bind plan/state/snapshot
inputs; compare raw bytes again after the host call. Snapshots/plans/state use
canonical JSON plus one newline in CLI files, canonical objects without newline
inside native requests. All paths are explicit regular no-follow bounded files.

Use separate closed versioned request domains/actions for analysis/snapshot/
migration, with actual source(s) and expected project/root bindings. Up to two
4MiB sources plus2MiB snapshot and16KiB plan require an11MiB request budget. Extend
host/common bounded I/O by explicit trusted action only; old action/request bounds
remain5MiB and all old wire versions are unchanged. No proposal/store payload is
consumed, no commit action is called. Outer TEST_ONLY_ADMITTED_ROOT transport
remains; returned payload authority is data-only. Response cap<=3MiB.

Node reads both project snapshots through existing descriptor-pinned source I/O,
uses the pinned actual host, validates response identity/project/roots/authority
and fresh plan/snapshot digests, then rechecks both full source/root/file pins and
all input bytes before emitting complete JSON. Temporary request files are private,
exclusive and removed; there are no project/output file mutations or Git calls.
Read-only CLI output may be saved by the caller, but this packet makes no durable
write acknowledgement or live checkpoint acceptance claim for shell redirection.

## Scope and evidence

Allowed: new project_authoring/evolution.rs and focused tests, narrow internal P08
interface-body helper extraction, exports and read-only native host dispatch;
new Node evolution adapter, action-specific common input caps, explicit CLI/help/
docs/fixtures/tests. Reuse real Session/Knowledge/Graph/Source APIs; no parser or
state-machine/commit algorithm replacement, DB/provider/runtime/Wasm meaning,
source apply, old wire/receipt changes, other applications or publication.

Compatibility inspection: existing Session::start accepts validated supplied
logical state and checks real program types/projection limits; ProjectKnowledge
already evaluates strict canonical state with complete scoped rules. No state-
evolution mechanism exists yet. The initial operation therefore remains a pure
logical-state transformation with explicit scope, rather than a live-session
upgrade or an unproven new acceptance receipt. Existing P04c/P07 commits/audit
identity and authority boundaries stay untouched. Serena will trace these owning
symbols before implementation; Node paths use direct reads with the Rust-only LSP.

Before code: closed plan/snapshot/result schemas, old-state positive/negative
fixtures, descriptor/identity/patch and rule-preservation reference cases; immutable
source pins and independent source acceptance. After code: actual typed old state
from real command execution, same-schema rebind, private scalar addition, preserved
old fields/rules, rejected shared state type/interface/removal/narrowing/unknown
changes, wrong roots/hash/PID/default/false rule/partial snapshot, budgets and source
/input drift, no source/index/HEAD/live state changes. Compare continuations for
recorded fixtures using actual Native/Wasm test programs initialized from the
checked snapshots; label this finite fixture evidence, not universal compatibility.
Independent exact-commit code/logic/security review and existing checks remain
required before acceptance. Global convergence/compositional/release are later.

Precode compatibility evidence: the exact P08 native source inspector admitted
all three actual public reference source variants in state-evolution.fixture.json
(base, changed transaction steps, private scalar field addition). The summaries
are recorded separately in state-evolution-source-check.json. This establishes
source/type compatibility only; no new migration API was executed. The independent
Python reference derives schema/interface/snapshot identities and preserves five
old-state fixtures; its authority is DESIGN_MODEL_ONLY. Serena resolved actual
Session::start and ProjectKnowledge::evaluate_state; no missing runtime restore
API is assumed or fabricated. Source views' private body selection can be factored
without changing their public output or project acceptance.

The state descriptor closure starts with the declared state type and every state
field type, then follows the existing graph's type edges to closure. Interface
fingerprints hash {node:<exact graph metadata>,data:<P08 declared interface data>}.
Delta rows are sorted by node_id and contain change=ADDED/REMOVED/CHANGED,
before_node/after_node and before_sha256/after_sha256 (null when absent).
interface_delta_sha256=SHA256(canonical complete delta array). The logical snapshot
and migration-result schemas name all exact output fields; a result's snapshot
must satisfy the closed snapshot schema and its independent snapshot_id.
