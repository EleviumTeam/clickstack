# P04c: durable project objects and verified local receipts

Status: contract candidate. Upstream P04b is independently accepted at
f683cf633d605c5fbe5223cce45d01eb3968a156. This packet saves checked project data
and actual opaque qualification. It does not apply Git source or contact a DB.

## Public stages and project namespace

Add ProjectRepository::open_test(absolute_path, expected_project_id), read(),
read_receipt(mutation_id), initialize_project_test_repository(source, repository),
and ProjectPreparation::commit_verified(repository, &ProjectVerification).
The repository pins existing objects/receipts/state/lock directory/file FDs using
the existing MutationRepositoryHandle before qualification. It contains no
public mutable handle and no constructor from audit JSON. Project ID is the P02
short ASCII identifier. This binding prevents project mixups; filesystem access
still depends on the operator's OS permissions, not possession of an ID string.

Use a DISTINCT root-file format, fixed state/root:
domain=clickstack.project-root-ref, schema_version=2, project_id, root (the existing
ABSENT/HASH RootRef wire). Canonical JSON plus exactly one newline, <=16384B.
The expected project ID must match on every root read/write/reconciliation.
The original domain=clickstack.root-ref/schema1 remains byte-identical for v1.
Project repositories refuse legacy root files; legacy readers/committers refuse
project root files. No implicit upgrade, downgrade, reset or root-kind guessing.
In particular a generic structural/v1 module commit cannot replace a v2 root.

An internal root profile may parameterize the EXISTING shared CAS and recovery
path. It must keep legacy calls on their old format and bounds. Root profile is
pinned by the repository constructor, not selected from proposal/evidence data.
Initially the caller creates a fresh private repository with its v2 ABSENT root,
objects/receipts/state directories and regular state/lock. No directory creation
or project-source write is added to the public API in P04c.

## Objects and reads

Add a distinct internal ObjectKind/VerifiedObject for ProjectSource. Store exact
P03a canonical bytes, object ID=project_root, max4194304B, schema2, through the
existing immutable descriptor-relative object publisher and durability checks.
Never store a v2 project as ModuleBundle or relabel its normalized module root.
On read rederive/parse the complete source, verify SHA/canonical encoding/types/
knowledge, and enforce repository expected project ID. A generic internal stored-
source parser may use the embedded ID to check DATA shape, but cannot confer
project access or qualification. ProjectRepository.read performs the bound check.

read() returns an opaque checked ProjectSource snapshot of the root observed at
read start, not a new verification or a promise to be the latest revision after
concurrent mutation. Immutable object/hash rechecks prevent a mixed snapshot.
Opening another project's store, or a root pointing to another project's valid
object, fails before returning its data. A read cannot reconstruct a
ProjectVerification token or bypass a fresh qualification.

## Admission and verified commit

Initialization reparses the source and checks its project against the repository.
It requires expected ABSENT and produces proof INITIAL_PROJECT_ADMISSIBLE only.
Initial evidence has exactly domain=clickstack.project-initial-admission,
schema_version=2, candidate_project_root, project_id, knowledge_revision,
authority=TEST_ONLY_ADMITTED_ROOT and release_authorized=false. This admits data;
it makes no scenario/rule-execution claim. Initial false rules are still data.

Ordinary commit requires the actual opaque ProjectVerification from verify_test,
not an audit/receipt/blob of booleans. Match this preparation ID, base project
root, candidate root, identical frozen knowledge and project membership, actual
module-verification token/audit and all frozen profile/tool bindings. Recheck
actual tool bytes immediately before persistence. Reject a no-op, a foreign
preparation/project, altered evidence or a stale current root. The actual
qualification already executed; committing its still-bound opaque token does
not rerun it in process. A CLI added later must reconstruct and requalify rather
than deserialize a saved qualification response.

Expected root is this preparation's base ProjectSource root; candidate is its
checked v2 source. Publish the immutable object, then use the existing shared
receipt-before-root CAS under the existing local mutex/flock. No caller-supplied
expected root or mutation ID is accepted by the public verified-commit method.

## Versioned receipt identity and bounds

Reuse the internal ReceiptBody fields, but a separate domain
clickstack.project-mutation.receipt, schema_version=2,
checker_version=clickproject-authoring-v2. proof_level is
INITIAL_PROJECT_ADMISSIBLE for admission or PROJECT_VERIFIED_CANDIDATE_COMMIT
for actual qualification. verification holds the exact initial evidence or
P04b audit. Old structural/module receipt bytes and proof levels remain valid.

Checks are ordered PASS records. Initial: project.source, project.knowledge,
project.evidence, object.persisted. Verified: project.source, project.knowledge,
project.evidence, project.scenarios, project.rules, object.persisted. Empty-rule
audits retain their explicit NO_SELECTED_RULES proof scope; no rules are invented.

Mutation ID is SHA-256 of canonical JSON with exactly
domain=clickstack.project-mutation.intent, schema_version=2, expected_root,
candidate_root (HASH), verification_sha256=SHA-256(canonical evidence).
Receipt ID is SHA-256 of the entire canonical ReceiptBody without newline.
Different knowledge/task/tools/scenarios/required rules/evidence must change the
operation identity or fail earlier; an identical retry has identical bytes.

Root/state files remain <=16384B. Project receipts alone permit <=294912B;
P04b evidence remains <=262144B. Parameterize receipt reading/observing/recovery
by the trusted repository profile; do not broaden v1's 16384B receipt bound.
Classifiers validate exact domain/version/check list/proof/evidence/intent
bindings and per-kind size limits before accepting conflicting/corrupt records.
Serialized receipt shape is audit integrity, never execution authority.

read_receipt uses no-follow/nonblocking bounded FD reads from the pinned receipt
namespace, validates the requested ID, complete canonical receipt and its intent,
candidate object/hash and bound project. Return data with exactly domain=
clickstack.recorded-project-receipt, schema_version=1, project_id, receipt_id,
receipt, authority=RECORDED_AUDIT_ONLY, release_authorized=false. It cannot mint a
new verification or confer deployment authority. No raw application state is
added beyond the canonical stored source the operator already owns.

## Concurrency, failure and scope

Preserve all twelve existing receipt/root reconciliation outcomes: exact orphan
receipt completes the same CAS; current candidate with exact receipt replays;
missing receipt for current candidate refuses; conflicting/corrupt receipt wins
over stale-root classification; unrelated root is stale. Use the same fsync,
receipt/root ordering, bounded unknown-outcome reconciliation and pinned namespace.
Two distinct candidates against one base have one winner; exact simultaneous
retry has one operation/receipt. An object orphan is not accepted project state.
Never overwrite a corrupt immutable object/receipt, reset user work or pretend
that a renamed root is durable when bounded readback is inconclusive.

Allowed: project_authoring/repository.rs and focused repository tests; narrow
read-only/private stage seams in source.rs/verification.rs/preparation.rs/mod.rs;
distinct project-object branch in lib.rs; root-profile/project-receipt integration
in mutation.rs and focused tests. Reuse shared storage/CAS primitives. No public
CLI/Git/source modifications, semantic/runtime/Wasm changes, database, provider,
infrastructure, release or other-application edits.

Before code: v2 root/receipt wire fixtures, independent canonical identity model,
legacy-format/project-scope negatives and reconciliation cases. After code:
actual qualified private-state project save/readback; raw object/receipt hashes;
same retry, changed evidence, two-candidate race, missing/corrupt/conflicting
receipt, orphan retry, object corruption, wrong project/legacy namespace,
symlink/FIFO/renamed-directory protection, fault-injected root/receipt durability
and bounded UNKNOWN recovery; opaque compile-fail; legacy graph/module goldens
and actual quickstart. Independent source/contract and exact code review are
required before integration. Git staging remains a separate next packet.
