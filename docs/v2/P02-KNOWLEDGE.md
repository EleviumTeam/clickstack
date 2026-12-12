# P02: revisioned project knowledge

Status: contract candidate. Upstream P01 is independently accepted at
`93da48b52db307cc008902ada55194f025744c42`.

## One outcome

A project retains machine-readable accepted state rules and their reasons after
an agent session ends. A new task obtains every applicable mandatory rule through
deterministic source relationships, independently of optional semantic search.
P02 is a pure local data/analysis API. It does not change authoring acceptance yet.

## Authority and identity

The operator supplies the expected project ID and admits canonical knowledge
before a proposal. A record's `status` string alone grants no permission. Parsing
proves shape, supported predicate types, scope and snapshot consistency, not
owner approval. No model response, saved context, graph JSON or DB row constructs
a trusted authoring session. P03 must bind the admitted knowledge digest.

The canonical document has domain `clickstack.project-knowledge`, schema_version
1, project_id, parent, rules and decisions. Its revision is SHA-256 of exact
canonical JSON without whitespace/trailing newline. The revision is derived,
not a self-declared field. Parent is null or a lowercase SHA-256 revision.
Project IDs and record/task IDs use `[A-Za-z0-9._-]{1,96}`. Source is limited to
1 MiB and JSON depth 64. Each record family has at most 256 records, sorted by
bytewise ID; IDs are unique across both families. Unknown fields/duplicates,
unsafe integers, noncanonical bytes and unsupported versions are rejected.

## Records

Both families contain id, status, scope, source_task and replaces (explicit null
or predecessor ID). Status is proposed, accepted, rejected, superseded or revoked. Scope
is `{kind:"project"}` or `{kind:"nodes",nodes:[...]}` with 1–64 unique sorted P01
node IDs. Active scopes must resolve against a graph rederived from the supplied
opaque ModuleBundle. Retired scopes remain historical and need not resolve in a
later source revision.

A decision additionally contains a nonempty reason (at most 4096 characters).
A rule additionally contains kind=`state_invariant`, predicate and decision_ids
(1–16 unique sorted IDs). An accepted rule references only accepted decisions.
Reasons are provenance, not executable assertions. All decision links must name
existing decision records; retired rules may retain links to retired decisions.

## Initial typed predicate subset

Predicates are bool(value), not(value), all(values), any(values), eq(left,right),
lt(left,right), lte(left,right), or is_true(value). Operands are state(field),
u64(value) or bool(value). Comparison operands must have the same primitive type;
ordering supports only u64 and is_true only bool. A referenced state field must
have a verified Bool or bounded_u64 type. Numeric literals are safe unsigned JSON
integers (0..9007199254740991). No arithmetic or coercion is implicit.

All/any contain 1–16 predicates. A rule has at most 256 predicate/operand nodes
and depth 16. References to unknown fields and unsupported aggregate/ID types
fail explicitly. This subset has no before-state, command transition, temporal,
network or arbitrary host expression. Unsupported forms cannot be marked proven.
P04 evaluates these rules on actual Native/Wasm scenario states with a truthful
scenario proof level; P02 only checks typing and derives referenced state nodes.

## Lifecycle

`validate_successor(old,new)` requires the same project ID and new.parent equal
to old.revision. Existing records cannot disappear. Their content other than
status cannot change. Permitted status changes are proposed→accepted/rejected,
accepted→superseded/revoked, or no change. Rejected, superseded and revoked are
terminal states. Rejected means never admitted; revoked means previously admitted.
New records start proposed or accepted; acceptance belongs to the operator.

A proposed or rejected replacement is an advisory pointer to an existing
same-family record that has been admitted (accepted/superseded/revoked). Multiple
competing proposals are allowed and do not retire their target. A pending proposal
may remain after its target becomes stale; approving it must still satisfy all
current history/parent checks. Its immutable replaces pointer is not retargeted.

Historical replacement edges come only from admitted records: accepted,
superseded or revoked. Such an edge must target a superseded record of the same
family. Each superseded record has exactly one historical successor, regardless
of whether that successor is now accepted, superseded or revoked. Thus A→B→C and
revoking the final C preserve A→B and B→C. A record cannot replace itself, a
missing record or another family; cycles and historical forks are rejected.

Approving proposed B replacing accepted A is atomic in one successor snapshot:
A becomes superseded and B becomes accepted. Accepting B while leaving A accepted
is rejected. Rejecting B leaves A accepted. Later C may replace B, but another
accepted replacement of A would fork history and is rejected even if B is retired.

Root snapshots have no retired records or replacement links. Snapshot parsing
checks internal consistency; parent-chain validation is a separate operation and
its outcome must be reported honestly. A context is not evidence that its parent
transition or owner approval was checked. P03 freezes operator-admitted snapshots;
future knowledge-update acceptance must run the immediate-parent validator.

## Deterministic task context

Given source-bound graph targets, compute P01 conservative static impact. An
accepted rule is mandatory if its project scope applies, an explicit scope node
intersects impact, or one of its predicate's referenced state nodes intersects
impact. Accepted decisions are included if selected by scope or referenced by a
mandatory rule. Proposed/retired records never impose acceptance obligations.
Return revision, graph/source identity, complete=true, sorted mandatory rule and
decision records, and explicit proof level `KNOWLEDGE_CONTEXT_NOT_VERIFICATION`.
Resource overflow fails; no top-K truncation is permitted. No network is used.

## Implementation packet

- Allowed: new `crates/click-core/src/project_knowledge/`, cfg export in lib.rs,
  focused tests/fixtures and knowledge-specific read-only graph access if needed.
- Forbidden: changing v1 hashes/wires/runtime/oracle/receipts, DB/provider calls,
  mutation of application source, publication, weakening existing checks.
- Exact implementation base is the reviewed contract candidate/control successor;
  P01 API contract is the accepted commit above. One root writer integrates.
- Proof: focused native tests for canonical/duplicate/unknown fields, project
  mismatch, sorted unique IDs, predicate types/depth/complexity, missing scope,
  status/provenance, lineage tampering/cycles/branch conflicts, mandatory selection
  through shared state and global rules, independence from vector availability,
  and different revisions on any semantic record change. Compile-fail test shows
  knowledge cannot be deserialized as authority. Existing native/doc/CLI checks.
- Review: independent source/contract review before code, then exact code commit
  code/logic review. Rollback is additive; existing authoring remains unchanged.
- Output gate: ACCEPTED_LOCAL P02, not rule-verified authoring or v2 release.
