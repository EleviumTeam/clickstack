# P04b: real guarded Native/Wasm qualification

Status: contract candidate. Upstream P04a data evaluator is independently accepted
at 73c0eee50b32084e806ebfaea5cddbd7669c5e62. No code before independent acceptance.
This packet qualifies an immutable candidate in memory. It does not commit it,
change Git source, write a receipt or grant production release authority.

## Checked proposal and project candidate

ProjectPreparation::verify_test(canonical_proposal_bytes) returns an opaque
ProjectVerification only after every required check succeeds. No Deserialize,
constructor from audit, public mutable fields or serialized verification reuse.
At most294912 strict duplicate-free integer JSON bytes, depth64, canonical without
newline. The exact P03b outer proposal fields/version, project_root,
knowledge_revision, preparation_id and intent must equal this actual preparation.
Only replacement declarations are untrusted. Reuse the existing opaque module
plan/materialization/qualification; do not weaken no-op/targets/types/effects,
source, profile, tool or scenario-prefix checks.

Construct the candidate ProjectSource from the verified ModuleCandidate by
copying the original v2 manifest, replacing only its module pins with those from
the materialized bundle, preserving all other metadata and the exact knowledge
value. Parse it through P03a again against the same project ID. The normalized
module view must equal the actual candidate bundle, not a caller-declared root.
This also retypes all active knowledge against the candidate source.

## Complete obligation set

Recompute P02 contexts for the resolved target graph IDs on BOTH the base and
candidate, using the identical frozen knowledge bytes. Select the union of
mandatory rules and all accepted decisions selected by those contexts (including
every referenced reason). Sorted IDs, exact record
equality and no duplicate IDs; refuse contradictory content. Never lose a rule
after a dependency disappears or miss a newly affected field. Both individual
context limits remain; the canonical combined object
`{rules:[...],decisions:[...]}` is at most262144 bytes, never clipped.

This selection is deterministic and independent of retrieval. The preparation
view describes the base graph; newly affected rules may be discovered in the
candidate, but come from the already frozen full ProjectSource knowledge.
Verification reports their union and both graph IDs. A proposal cannot submit
its own obligations or their digest.

## Guard compiler and initial state

Compile every selected P02 predicate to existing LanguageV2 expression/require
nodes in a COPY of the complete verified candidate program. The original source
and candidate remain unchanged. Deterministic compiler version
`clickstack.rule-guards/1` identifies this transformation. Its output must pass
the real VerifiedProgram parser/type/effect/privacy/resource checks. Any
unsupported type, overflow, namespace collision, expression/depth/program bound
or unrepresentable guard fails the WHOLE qualification; no skipped rules.

Bool/not/all/any become role-Bool constants/not/and/or. is_true and equality on
Bool fields normalize different Bool type IDs by comparing each field to a true
constant of its own type; resulting expressions use the program's role Bool.
Numeric comparisons use normal operators when type/range compatibility is
established; pure constants and out-of-range constant comparisons may be folded
only when their full meaning follows from the verified field bounds.

A general brand-independent unsigned lowering uses exact bit_test expressions
with a fresh bounded index type, indices0–52 (source integers are JavaScript-safe).
Literal bits are Bool constants. Numeric equality compares every relevant bit.
Numeric less-than splits high/low ranges recursively:
`lt(high) OR (eq(high) AND lt(low))`; one bit is `NOT x AND y`.
Less-or-equal is `lt OR eq`. A balanced split bounds depth; the width comes from
the maximum possible operand value, never from a single observed state.
Checked source fields may have nonzero minima. Signed, floating, aggregate,
temporal or host predicates are not added. Native tests must cover brand/range
boundaries and generated expression resource refusal.

Each rule gets internal diagnostic code `CS_V2_RULE_` followed by lowercase
SHA-256 of its full UTF-8 rule ID. A fresh empty diagnostic record type
`cs_rule_details` and (when needed) unsigned bit-index type `cs_rule_bit_index`
(min0/max63) use the reserved compiler namespace. Reject a collision with source
declarations rather than reinterpreting a source diagnostic. Append one
unconditional require per selected rule to EVERY transaction, after its existing
steps. Add STATE_READ to the derived transaction's declared effects if needed.
Guard diagnostics have empty constant details, never private state values.
Charge generated nodes/depth/bytes while constructing expressions and the
expanded program; stop at existing checker/program bounds before producing a
large expansion. A source satisfying P02's AST limits can still fail the guarded
program's stricter existing runtime bounds; report this explicitly, never pass it.

Initial state is checked against the exact selected typed predicates before
execution, using P04a's already-typed primitive semantics on the complete verified
initial state. Report this as INITIAL_TYPED_RULE_EVALUATION, NOT a Wasm initial-
state trace. A false initial invariant refuses qualification. Terminal initial
states are not forced through an artificial state-changing command.

Guard requires check post-transaction candidate state before commit. This covers
each committed transition actually executed by the frozen scenarios, including
deadline transactions within advance_time. Intermediate assignments that are
rolled back by a failed transaction are not required to be globally invariant.
Idempotent replays do not weaken the earlier checked state. This is finite
scenario evidence, not a proof over all possible executions.

## Actual execution and failure

First run the existing ModuleSession qualification on the ORIGINAL candidate.
Separately execute the checked derived guard program on actual pinned Native
and Wasm using the identical frozen profile and all its prefixes. Reuse the
existing artifact loader, timeout/output bounds, tool checks, differential
normalization and product oracle. A narrowly crate-private execute-checked-
program seam may extract the existing driver; the v1 wrapper/result must stay
byte-compatible. No new Wasm export, ABI, memory profile or loader authority.

On EVERY guarded prefix, any emitted internal guard diagnostic is a rule
violation, even if a task's expected error happens to name it. Any guarded
CL_RESOURCE_LIMIT is fatal regardless of the oracle; host time/output failures
remain fatal too. An expected original resource failure cannot excuse lost
guard coverage. Check these before product-oracle acceptance. Map guard failures
to the exact rule ID; compiler codes cannot collide with original diagnostics.

Also compare the original and guarded semantic prefix traces, not just their
last expected result. The driver computes an internal fingerprint over the
canonical ordered [{scenario,prefix,envelope}] frames for every frozen prefix.
Version `clickstack.module-prefix-semantics/1` removes only provenance:
the already-validated envelope program_root, and validated program_root on the
documented COMMAND_APPLIED payload.receipt or TIME_ADVANCED payload.receipts.
Each removed receipt root must equal that execution's actual backend root.
Preserve ALL business projection/event/diagnostic keys, even if named
program_root or receipt. Error envelopes retain their complete diagnostics.
An unsupported/malformed semantic frame establishes no coverage.

Keep the original execution fingerprint as a PRIVATE, nonserialized field of
the actual ModuleVerification token. Old audit/id/wire/receipt values remain
unchanged. An internal execution report can carry audit plus an optional
fingerprint; an unavailable fingerprint does not alter v1 audit behavior, but
cannot qualify a guarded v2 change. Compare this actual original token's
fingerprint to the actual guarded execution fingerprint; require equality.
Never obtain either from a saved/caller-supplied audit.

For a nonempty rule union, require at least one successful observed transaction
receipt in the guarded traces (COMMAND_APPLIED, or nonempty TIME_ADVANCED
receipts). A project-only profile establishes no actual require execution and
must fail guarded coverage. The observation count may include replayed prefixes;
it is not a count of distinct operations. Existing v1 and empty-union profiles
retain their previous behavior. Other errors/divergence preserve existing checks.
Tools are checked before/after both executions. No provider, network or DB calls.
An empty rule union runs the original qualification, records no guarded execution
and explicitly says NO_SELECTED_RULES; it is not presented as nonempty rule proof.

## Audit wire and proof scope

ProjectVerification.audit() has exactly domain=clickstack.project-verification,
schema_version=1, authority=TEST_ONLY_ADMITTED_ROOT, release_authorized=false,
status=PASS, preparation_id, base_project_root, candidate_project_root,
knowledge_revision, module_verification (existing actual v1 audit), rule_check.
No self-declared result can construct this type. Canonical audit at most262144B.
candidate() returns the checked ProjectSource data, not a commit capability.

rule_check has exactly compiler_version, selection_sha256, rule_ids,
decision_ids, base_graph_id, candidate_graph_id, initial, guarded_program_sha256,
execution, proof_level. Sorted IDs; selection_sha256 hashes the complete canonical
union object above. For a nonempty union: initial has exactly mode=
INITIAL_TYPED_RULE_EVALUATION, all_hold=true and state_sha256; execution is the
actual guarded-driver audit, augmented with semantic_trace_schema,
original_semantic_trace_sha256, semantic_trace_sha256 and
successful_receipts_observed (positive integer). Both semantic digests must match
under the exact schema above. Guarded checks include STATE_RULE_GUARDS.
guarded_program_sha256 hashes canonical verified
program bytes, proof_level=SCENARIO_TRANSITION_RULE_CHECKS. For no rules,
initial/guarded_program_sha256/execution are null and proof_level=NO_SELECTED_RULES.
Raw source and state are not copied into the verification audit.

Add native `qualify ADMISSION_FILE ADMISSION_SHA --test-only < proposal.json`
alongside the unchanged P03c prepare action. It reconstructs the preparation from
the operator-pinned admission; returns payload with exactly verification and
candidate (ProjectSource audit). Stdin is bounded294913 sentinel bytes. No local
store, init, read, commit, apply command or receipt. Read-only qualification of a
frozen revision does not assert that a current Git worktree still has that base.

Diagnostics: PA_PROPOSAL_INVALID, PA_STALE_PREPARATION,
PA_CANDIDATE_INVALID, PA_RULE_SELECTION_LIMIT, PA_RULE_COMPILER_INVALID,
PA_RULE_NAMESPACE_COLLISION, PA_RULE_INITIAL_FAILED, PA_RULE_VIOLATION,
PA_MODULE_QUALIFICATION, PA_RULE_EXECUTION, PA_RULE_COVERAGE_GAP and
PA_RULE_RESOURCE_LIMIT; preserve nested existing codes and
the rule ID on an actual guard violation. No raw private values in diagnostics.

## Scope and proof

Allowed: project_authoring/verification.rs and tests; private stage access seams
in preparation.rs, cli.rs, mod.rs and the existing project host; project_knowledge/
guards.rs, guard compiler tests and narrow read-only/evaluator seams; a strictly
internal driver extraction/private nonserialized fingerprint field in
module_authoring/qualify.rs and mod.rs. Focused
reference fixtures/tests/docs. No AST/wire/lifecycle changes, v1 receipt or store
changes, application/Git writes, runtime semantics/Wasm changes, DB or publication.

Before code: independent guard-lowering reference cases and audit/selection wire
schema fixtures with wrong-version/pin/omission/guard-error cases. After code:
all operators/primitive brands/minima/maxima/safe53-bit constants; actual private-
state multi-module fixture where local oracle passes a bad proposal but a frozen
linked rule rejects it; valid non-no-op candidate passes both actual executions;
new dependency introduces mandatory rule and removed edge cannot drop one;
initial failure, namespace/resource failures, empty union, spoofed oracle error,
expected source resource errors with earlier guard-induced exhaustion; every-
prefix outcome parity and preservation of business keys during normalization;
project-only profiles without a successful guarded transaction;
source/knowledge/task/target/profile/tool/outer pin tampering; opaque compile-fail;
no store/Git writes; v1 regression and fresh source build. Independent exact
source/contract and code reviews precede integration. No benchmark superiority
or unbounded-correctness claim.
