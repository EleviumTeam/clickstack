# P04: required rules in candidate acceptance

Status: design refinement. No implementation gate is opened by this document.
P04a is the nearest bounded contract candidate after P03c code acceptance.
P04b/c/d must be refined against accepted preceding APIs and independently
reviewed before code. The complete outcome still requires actual Native/Wasm
execution, durable project receipts and checked source/index application.

## P04a: typed state-rule evaluation (data only)

Add ProjectKnowledge::evaluate_state(source, targets, canonical_state_bytes).
It reuses the existing same-source deterministic context selection. It accepts
no caller-supplied rule list, accepted statuses, context, graph or revision.
The opaque knowledge is already parsed/typed against the supplied ModuleBundle.

Input state is strict canonical JSON without newline, duplicate-free integers,
depth64, at most1048576 bytes. No deserialization into a checked stage. Reuse
VerifiedProgram::parse and an ephemeral Session::start with this state to enforce
the actual program's complete state types, fields, bounds and projection/state
resource limits. This starts no child, service, network or filesystem operation.
It does not execute a task scenario. Invalid or oversized input fails before
evaluation; stale source or unknown target retains existing P02 diagnostics.

Evaluate every selected accepted state_invariant using the existing typed P02
Predicate/Operand enums. Bool/not/all/any, eq/lt/lte/is_true have their ordinary
Bool/U64 meaning. Equality requires the same primitive family, not the same
branded type ID; ordering is unsigned numeric only. Constants may lie outside a
particular field's bound; their predicate meaning is still defined. All nested
branches were validated on knowledge admission, including unreachable branches.
The previous depth16/nodes256 limits remain. No host expression or arbitrary code.

Output has exactly domain=clickstack.state-rule-evaluation, schema_version=1,
source_root, knowledge_revision, state_sha256 (digest of the exact state bytes),
checks (sorted objects with rule_id and holds boolean), all_hold, complete=true,
proof_level=TYPED_STATE_RULE_EVALUATION_NOT_EXECUTION. Every selected mandatory
rule appears once, including a false result; false is data, never approval.
No raw state values or reasons are copied into this output. No receipt, candidate
acceptance, cache reuse, source edit or reconstruction of verification authority.
No selected rules means checks=[] and all_hold=true, still not verification.

At most262144 canonical output bytes, fail PK_EVALUATION_RESOURCE_LIMIT instead
of truncating. State parse errors use PK_STATE_WIRE/PK_STATE_RESOURCE_LIMIT;
program/session state validation uses PK_STATE_INVALID with an explicit nested
language code. Existing KnowledgeError has code+detail, so the nested code stays
in a named detail message unless a separately versioned diagnostic is adopted.

Allowed implementation: project_knowledge/evaluate.rs, focused evaluator tests,
mod.rs API/export. No changes to P02 AST shapes/lifecycle/context selection,
language/runtime/Wasm, preparation, CLI/store/receipts, DB/provider or publication.
State checking here is data analysis only, not the real rule-execution claim.

Before code: schema/wire fixture and independent reference truth-table examples
with expected errors. After code: every operator, nested predicates, both scalar
families, different branded types of the same family, constant-outside-field-
bound semantics, true/false/no-rules, full-state validation, unknown/missing/
extra/wrong-type/out-of-range fields, canonical/duplicate/depth/bytes, source
revision and mandatory selection. Existing lifecycle/source/native checks stay.
Independent exact source/contract and code reviews are separate gates.

## P04b design questions to close before code

Proposal validation must reconstruct P03b from the operator admission and match
all outer v2 pins and exact targets before reusing the existing module plan and
materialization. The candidate must preserve the admitted knowledge and project
membership; only module hashes change. A plain v1 verification cannot claim v2
rule execution.

Rule selection must cover BOTH base and candidate impact graphs using the same
frozen full knowledge. A replacement can introduce a new read/write dependency
absent from the base graph. Never drop base obligations after an edge disappears,
or miss newly affected rules because they were absent from the initial focused
view. Report the exact union and its digest, and refuse any unsupported or
oversized obligation set. A vector top-K is not an input to this selection.

Private state is absent from ordinary public projection traces. Reading only
those projections cannot establish private-field invariants. Choose and review
an execution strategy explicitly before implementation. One candidate is a
deterministic guard compiler that appends checked require steps to a separate
derived program, preserving the original source and existing Native/Wasm ABI.
Original candidate qualification and derived-rule qualification are separate
evidence. Every selected rule must compile or fail closed with a capability
gap. Brand/range differences, initial state, terminal state, idempotency,
compound deadline transitions, resource limits and oracle-error collisions need
explicit treatment. Another strategy needs an explicit versioned qualification
ABI/profile; do not silently relabel the frozen base Wasm ABI.

No rule-validation decision has been made by these notes. Do not invent a
runtime proof from P04a state evaluation or a snapshot supplied by a caller.

## P04c/P04d direction (not open)

P04c adds a distinct checked project object and receipt kind to the secure local
store, binding original/candidate project roots, full knowledge revision,
prepared ID, task, tools, complete rule set and real execution evidence. Reuse
the existing pinned-FD locking, CAS and exact retry machinery. Keep old v1
objects/receipts/fixtures valid and byte-identical. An audit object is not new
verification authority. Root updates require the opaque successful v2 chain.

P04d connects explicit application commands to actual Git worktrees. Recheck
source, knowledge, expected base, HEAD/branch and index; read the exact committed
project object back; apply only the verified module/manifest patch; preserve
knowledge and unrelated user work. Local durable commit, Git staging and later
team-DB ingestion remain separate effects with exact retry/UNKNOWN recovery.
Preparation-only historical runs cannot silently gain application authority;
new authoritative input/run fields require an explicit wire version.
