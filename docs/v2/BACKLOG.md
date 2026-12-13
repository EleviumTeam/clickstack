# ClickStack 2 implementation backlog

Owner: current root coordinator. One writer owns integration and shared schemas.
Public source baseline: `559cdeeec864c9810994baa35830d7f68a37f502`.
Mode before source acceptance: BACKLOG_PREPARATION_ONLY.

## Delivery order

| Packet | User-visible outcome | Direct dependencies | Risk / proof |
|---|---|---|---|
| S0 | Immutable architecture/source authority and accepted first packet | baseline | R0; registry positive/negative fixtures; independent review |
| P01 | Agent can inspect declaration/state relationships and conservative impact | S0 | R1; graph/reference/interference fixtures, deterministic roots, existing tests |
| P02 | Project retains typed accepted rules and decisions across sessions | P01 | R1; lifecycle, provenance, scope, supersession, malformed/stale records |
| P03 | Prepared task includes all applicable frozen knowledge | P02 | R1; versioned v2 admission/context/run; tampering and omission rejected |
| P04 | Linked rules participate in real candidate acceptance | P03 | R1; actual Native/Wasm executions, rule violations, fresh-agent reference flow |
| P05 | PostgreSQL/pgvector stores revision-scoped team memory | P02 | R2; dedicated real PostgreSQL, migrations, wrong-project denial, concurrency and retry |
| P06 | Explicit semantic retrieval uses existing configured Ollama | P05 | R1; live synthetic embedding, dimension/model pins, outage and malformed response |
| P07 | Verified changes have idempotent team audit ingestion | P04,P05 | R2; local/DB split failures, UNKNOWN reconciliation, duplicate payload conflicts |
| P08 | Agent gets bounded on-demand views and complete invalidation | P01,P03 | R1; mandatory context completeness, cache/version changes, graph cycles |
| P09 | Interface/state evolution is explicit and checked | P04 | R2; old-state upgrade, rejected incompatible changes, interrupted migration |
| P10 | Separate agent worktrees converge through checked acceptance | P07,P09 | R1; stale combined candidate, shared-state conflicts, exact retry |
| P11 | Supported module composition has complete invalidation and real checks | P08,P09 | R1; summary/body/contract changes invalidate consumers, Native/Wasm parity |
| P12 | Fresh download and team-memory workflows are reproducible | P06,P10,P11 | R1; reference demo, Linux/macOS, offline tests and real DB profile |
| R20 | Reviewed public version 2.0 publication | P12 and all required reviews | scoped release; exact SHA, CI, tag/assets readback |

No parallel builders before P01 is independently accepted. Read-only reviews may
run alongside the single writer. Later non-overlapping implementation lanes need
explicit frozen shared contracts. No other application edits, infrastructure
migration, shared DB changes, new paid models or background runners are included.
The user authorized the existing Ollama integration and eventual public v2 release.

## First implementation packet: P01

- Outcome: derive a deterministic machine-readable dependency/effect graph from
  a verified existing module bundle; inspect a declaration and its conservative
  static impact without reading every module.
- Exact base: source-authority accepted commit recorded in CONTROL.json after S0.
- Allowed production paths: new `crates/click-core/src/project_graph/`;
  `crates/click-core/src/lib.rs`; narrowly scoped read-only traversal seams in
  `module_authoring/bundle.rs`; graph-only additions to the Rust CLI if needed.
  A dedicated read-only graph host may add one binary entry in
  `crates/click-core/Cargo.toml` and `src/bin/clickstack-project-graph.rs`.
- Allowed proof paths: focused graph fixtures/tests and P01 docs/review evidence.
- Forbidden: changing source/receipt hashes, v1 wire schemas, program/runtime
  semantics, existing check obligations, DB/provider calls, imports or application
  files; push/release/deploy; editing another worktree.
- Inputs: verified ModuleBundle and explicit existing declaration IDs. Never
  accept caller-supplied edges or a saved graph as verification authority.
- Wire contract: `docs/v2/graph-contract.schema.json` and `GRAPH-SEMANTICS.md`; its valid example and
  expected rejection cases are checked before implementation. Internal Rust
  construction remains opaque even though output has a JSON schema.
- Output: versioned JSON graph with stable IDs, sorted node/edge collections,
  source/language/analyzer identity, explicit edge kinds and conservative impact.
- Nodes/edges: supported declaration families, state fields, types and global
  policy; reads/writes interference; triggers, events and deadlines. Unrecognized
  source is rejected or conservatively marked, never claimed complete.
- Failure contract: unknown ID, invalid bundle, malformed references, resource
  bound and unsupported graph version produce structured errors. No writes.
- Compatibility: additive API, old tests/fixtures byte-identical. Graph data is
  explanatory; it does not skip existing frozen scenario execution.
- Feature default: graph inspection is explicit; existing commands unchanged.
- Acceptance: downstream reference and shared-field impact are included;
  independent declarations stay distinguishable; before/state references,
  transaction effects, events/deadlines and policy boundaries are represented;
  repeated graph construction is byte-identical and source changes alter identity.
- Negative cases: bad reference, unknown target, same field shared by distinct
  declarations, unrelated field, changed type, changed event/deadline consumer,
  changed global privacy/role/header input, stale source/analyzer version.
- Proof: focused `cargo test --locked -p click-core --features
  module-authoring-qualification project_graph`; existing native lib/doc tests;
  existing `npm test` with shared existing build artifacts and no provider calls.
- Review: independent source/code/logic reviewer; root integrates only after
  findings are resolved on an exact commit. No self-review labelled independent.
- Rollback: additive graph paths can be reverted; existing authoring remains.
- Remaining packets are refined against accepted upstream SHAs before coding.

## Release boundary

Each packet is one bounded local delivery unit with explicit commit and review.
The final release is separate. A 2.0 tag must not imply unmeasured five-million-line
capacity, universal correctness or improved agent benchmark results. Document the
exact supported scope and unresolved limitations in English.
