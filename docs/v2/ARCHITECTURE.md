# ClickStack 2: project continuity for AI programmers

Status: architecture candidate. Implementation and release are separate gates.
Baseline: `559cdeeec864c9810994baa35830d7f68a37f502` (public ClickStack 0.1.1).

## Product outcome

An agent joining an existing project without its previous conversations can find
the relevant declarations, their consumers, mandatory rules and accepted reasons;
propose a change; receive executable feedback; and preserve a versioned result
for the next agent. Multiple agents can prepare work against immutable revisions.
Acceptance checks the complete combined candidate against the current revision.

The principal user is a coding agent. A person owns the intended outcome and
approval of business-rule changes. The model's conversational memory is not a
source of program authority.

## Current reality and compatibility

The baseline already has canonical typed JSON, explicit imports, checked
references, exact declaration edits, Native/Wasm scenario execution, immutable
candidate objects, durable receipts and checked Git staging. Preserve these.
Its 2 MiB bundle / 1 MiB executable / 64-module / 256 KiB context limits and
existing-declaration-only editing do not establish large-project capacity.
Its bidirectional import impact closure covers the connected bundle. It is not
a declaration-level behavioral impact analysis. All pinned scenarios still run.

Old wire versions, hashes, fixtures, ABI, receipts and commands remain valid.
New authoritative inputs require an explicit versioned protocol. A project that
requires v2 knowledge must fail closed in v1 authoring; a plain v1 receipt cannot
claim v2 rule verification. Adding unknown fields to an existing closed schema
is not a compatibility strategy.

## Owners and layers

1. **Language and Rust semantic core:** typed declarations, resolved identities,
   static dependency and effect summaries, typed contracts, deterministic rule
   selection and verification. This owns meaning and acceptance.
2. **Versioned project knowledge:** canonical rule and decision records with
   stable IDs, scope, provenance and supersession. Required rules and their
   digests are frozen by the task owner before a proposal. Decisions distinguish
   accepted requirements from suggestions; explanations alone are not proofs.
3. **Authoring host and CLI:** immutable task preparation, bounded context views,
   checked proposals, exact retry and source/index preconditions. Network-backed
   retrieval never changes the ordinary verifier's offline behavior.
4. **Team-memory adapter:** PostgreSQL with pgvector for immutable revision
   records, derived graph/search indices and idempotent audit ingestion. Canonical
   bytes and roots identify source truth. JSONB and vectors are derived views.
5. **Explicit retrieval adapter:** the existing Ollama embedding model selected
   by configuration. Model identity, dimension, content digest and revision are
   part of embedding identity. Retrieval is advisory, project/revision-scoped,
   opt-in, bounded and never invoked by normal tests or verification.

SQLite is not the primary team store. PostgreSQL 19 with compatible pgvector is
the target integration profile. A local offline path remains available.
Salsa is a candidate for incremental semantic queries, not a prerequisite for
the first dependency graph. A dependency library is admitted only after the
query contract and correctness/invalidation checks exist. Z3 is a later bounded
contract backend; unsupported or inconclusive results cannot be accepted as
proof. Protocol state-machine checks must state their finite bounds.

## Semantic graph contract

The graph is derived from verified source, never accepted from an agent or DB.
Nodes cover named declarations, individual state fields and global policies.
Edges distinguish references/types, command/transaction triggers, emitted and
consumed events, deadlines, reads, writes and policy obligations. An interference
relation connects readers and writers of a shared state field. Dynamic or
unresolved effects conservatively expand scope or refuse a completeness claim.

Stable node IDs and sorted edges make repeated builds deterministic. Graph
identity binds source root, language profile and analyzer version. Static impact
means possible dependency/interference reachability, not exact behavior.
It does not authorize skipping existing scenario verification.

Agent views have separate roles: compact interfaces, selected bodies, callers,
state effects, applicable contracts and decisions. Every view is revision-bound
and reports completeness/truncation. Mandatory obligations are never silently
removed by a context budget, approximate search or a top-K cutoff.

## Rule and decision lifecycle

Records are proposed, accepted, rejected, superseded or revoked. Only accepted records in
the frozen revision can impose acceptance obligations. Every replacement names
its predecessor and the task that authorizes it. Ordinary implementation proposals
cannot weaken, delete, reclassify or rewrite required rules or expected results.

Contracts contain typed expression trees, explicit scope and a check profile.
Distinguish scenario evidence, runtime invariant checks, bounded state exploration
and supported formal proofs. Reports preserve these proof levels. Cross-module
and temporal rules require transition/interaction obligations; a local postcondition
alone does not establish them.

Project knowledge membership and its canonical digest are included in the v2
project root and authoring admission/run/context/receipt chain. Tampered, stale,
unknown-version or incomplete knowledge fails closed before materialization.

## Revision and failure semantics

Preparation observes an immutable base. Verification assembles and checks the
candidate. Acceptance compares its expected base to the current accepted root;
stale candidates require reprepare and requalification. Parallel proposals use
separate worktrees; acceptance is serialized initially. Disjoint paths do not
establish semantic independence.

Local durable candidate commit, Git staging and team-DB audit ingestion are
separate effects. An immutable operation ID and payload digest make ingestion
retryable. A timeout is UNKNOWN; reconcile by exact ID/root rather than inventing
a success or blindly applying again. Team DB failure cannot turn an unverified
candidate into an accepted change, or erase an already durable local receipt.
Rebuildable indices never become a second source of accepted program truth.

PostgreSQL operations are scoped by an authenticated project capability; an
arbitrary project ID from a proposal does not grant access. Embeddings and query
results retain project/revision/model identity. No credentials, private endpoints,
provider logs or application data belong in the public repository.

## Evolution and scale

Interface, event and persisted-state changes are explicit evolution operations
with compatibility obligations and, where needed, a typed migration. Check old
state fixtures, failure/retry behavior and rollback/forward-fix boundaries.
Do not silently treat an interface change as an ordinary body replacement.

Large-project authoring needs individually addressable verified modules,
interface summaries, lazy views and dependency-complete cache keys. Increasing
global byte limits alone is not scaling. Introduce modular verification before
changing execution layout; preserve Native/Wasm semantics and resource bounds.
A five-million-line maintenance claim requires separate evidence. Comparative
agent benchmarks are deferred; development acceptance tests still run.

## Invariants

- I01: actual canonical source and its immutable revision own program identity.
- I02: graph edges are derived and conservative for all supported reference/effect families.
- I03: retrieval cannot omit or weaken deterministic mandatory obligations.
- I04: required knowledge is versioned, frozen, integrity checked and receipt-bound.
- I05: proposals cannot rewrite their trusted task, targets, rules or oracle.
- I06: existing Native/Wasm checks and proof levels remain truthful.
- I07: revision conflicts require fresh verification of the combined candidate.
- I08: local commit, Git and DB effects retain distinct retry/UNKNOWN outcomes.
- I09: project/revision/model scope is enforced before durable reads or writes.
- I10: ordinary verification and tests make no network/provider calls.
- I11: new schemas, interface changes and state migrations have explicit versions.
- I12: bounded context reports incompleteness; it never silently drops required rules.
- I13: caches bind all relevant source, rules, dependencies, checker and language versions.
- I14: publication contains only reviewed public code/docs and demonstrated claims.

## Acceptance target

Use a multi-module reference project with a cross-module state rule, accepted
decision, two competing proposals and a durable knowledge revision. A fresh agent
gets sufficient structured context without old conversations. A proposal that
passes a local example but violates the required linked rule is rejected; a valid
proposal is verified and saved. Stale/poisoned knowledge, top-K omission, wrong
project, model changes, unavailable providers, stale concurrent proposals and
interrupted audit ingestion have executable negative cases.

Release 2.0 requires its supported workflow, PostgreSQL/pgvector profile, explicit
Ollama integration, compatibility, independent review, clean source build and
public CI to pass. Architecture acceptance alone cannot create a release.
