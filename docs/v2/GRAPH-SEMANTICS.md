# Project graph v1 semantics

This document is normative for P01 and supplements graph-contract.schema.json.
It describes supported static source relationships, not every possible runtime
causal relationship or behavioral equivalence. No existing scenario is skipped.

## IDs and canonical identity

Escape each variable ID component as JSON Pointer: replace `~` with `~0`, then
`/` with `~1`. Preserve all other UTF-8 bytes. No Unicode normalization.

- Declaration: `decl/<section>/<escaped declaration id>`. Section is one of
  types, commands, transactions, deadlines, events, diagnostics, projections.
- State field: `state/<escaped field name>`.
- Policy: `policy/<name>` where name is program, roles, privacy, limits or
  state-layout. The program policy represents domain/schema/language identity;
  state-layout represents the declared record shape and initial state.
- `name` is the unescaped declaration ID, field name or policy name; `owner` is
  the source module containing that declaration/header/state definition.

Nodes are unique by ID and sorted by the bytewise UTF-8 order of ID. Edges are
unique by `(from,to,kind)` and sorted by the bytewise lexicographic order of that
tuple. Both endpoints must exist. Duplicates are removed by the constructor and
rejected by a serialized-output validator. Missing endpoints are errors.

Serialize the complete graph object without `graph_id` using the existing
ClickStack canonical JSON algorithm: sorted object keys, original array order,
no whitespace and no trailing newline. `graph_id` is lowercase SHA-256 of those
UTF-8 bytes. Source root, language/schema/semantics and analyzer identities are
therefore included. The fixture has a recomputed golden hash; output validation
checks its structure, ordering, endpoints and hash, not its source provenance.
Source provenance always requires reconstruction from the verified bundle.

## Edge directions

Ordinary edges point from the consumer to what it depends on:

| Kind | From → to |
|---|---|
| type | declaration/state field/policy → referenced type declaration |
| reference | command → transaction; transaction → custom diagnostic |
| trigger | transaction → command/deadline named by its trigger |
| emit | transaction → emitted event declaration |
| deadline | transaction → scheduled/cancelled deadline; deadline → handler transaction |
| read | transaction/projection → state field read via state/before expressions |
| write | transaction → updated state field |
| interference | state field → each transaction that may write it; emitted event or scheduled/cancelled deadline → its producer/mutator transaction |
| policy | consumer → applicable global policy, or roles policy → its terminal state field |

Record field/item types, command/transaction inputs, event/deadline payloads and
diagnostic detail types produce type edges. Type-bearing expression nodes also
produce type edges. A literal `const` payload is data and is not recursively
interpreted as source expressions. `increment_checked` and collection updates
both read and write their target. A plain `set` writes its target and reads only
its expressions. Every transaction implicitly reads the roles terminal field.

Every non-program-policy node depends on the program policy. Transactions depend
on roles, limits and state-layout; projections depend on privacy and state-layout;
events depend on privacy. State fields depend on state-layout and their field
types. State-layout and roles depend on their declared type references. These
policy edges are conservative; a policy change may affect many declarations.

Interference edges deliberately point back to producers so changing a writer
can reach readers and other writers through the field/event/deadline hub without
materializing a quadratic pairwise relation. This is possible static interference,
not evidence that every reached declaration changes behavior.

## Impact and inspection

Given one or more existing node IDs, impact starts with the deduplicated seeds
and repeatedly follows **incoming edges**, for every edge kind, to a fixed point.
Return the unique affected IDs in bytewise sorted order, including all seeds.
Cycles are allowed and visited once. No outbound dependency closure is added to
impact; inspection reports outgoing dependencies and incoming consumers separately.

Unknown or empty seed sets produce `PG_UNKNOWN_TARGET`. Graphs are constructed
only from an opaque verified ModuleBundle. If graph nodes exceed 100000 or edges
exceed 1000000, produce `PG_RESOURCE_LIMIT`; never return a truncated successful
graph. These are graph bounds, not a change to the smaller v1 source/runtime
bounds. Unsupported versions and invalid source fail through the existing
language/bundle checks. No parser grants authority to a saved graph.

P01 does not model external consumers, inferred business intent, arbitrary host
effects, temporal liveness, complete trace equivalence or distributed execution.
Its output explicitly says `CONSERVATIVE_STATIC_NOT_BEHAVIORAL_PROOF`.
