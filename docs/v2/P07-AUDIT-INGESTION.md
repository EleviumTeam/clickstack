# Durable ingestion of freshly reverified local changes

## User outcome and authority

An explicit command records a genuinely verified local candidate and its frozen
rules/reasons in shared project history, so another agent can fetch the exact
base/candidate and evidence. A failed database write does not erase the durable
local result. Exact retry neither invents success nor creates a duplicate.
Code baseline: accepted P06 0ef66feefd2df100cd6717138288017e3c38af57.

This records LOCAL_VERIFIED_CANDIDATE_COMMIT evidence, not Git application, Git
commit, deployment or the current globally accepted root. Those effects remain
separate. Fetched audit JSON is RECORDED_VERIFICATION_AUDIT_ONLY and cannot create
an opaque native token or authorize execution/acceptance. SQL membership is not
a native prover. An authorized raw SQL writer/admin may falsify its own recorded
audit data; all future acceptance still requires actual native verification.

## Explicit command and local stage

CLI: memory ingest-run RUN_JSON RUN_RAW_SHA256 PROPOSAL_JSON.
CLI: memory get-change PROJECT_ID MUTATION_ID.
Existing prepare-v2/apply-v2 and ordinary tests stay offline and unchanged.
The normal agent flow is prepare -> actual apply-v2 -> intentional Git commit,
with optional explicit ingest-run for team history. Ingestion itself performs no
Git/source/index application or Git commit. It also works after the source has
advanced, using its pinned self-contained run/admission and actual local store.
It never claims the currently checked-out source equals the historical candidate.

Read the exact owner-pinned regular run file, bounded512KiB canonical schema2;
verify domain/status, closed fields, project ID and original admission SHA/source/
knowledge binding. Resolve real run path without a final symlink. Derive and
compare the complete store wrapper/repository path from that run directory;
never accept a caller-selected store. Use the same P04d helper/shape contracts,
not a new wire or a saved applied.json/PASS flag. Do not require old HEAD/index
still current: this records historical local evidence, not a fresh source apply.

Open the scoped ordinary DB connection and require can_write and schema3 before
calling the local commit host, so missing configuration/denied scope/read-only
membership cannot cause a new local effect. The project ID is obtained from the
pinned run and independently checked against the native result and DB scope.

Every ingestion call reconstructs the original native preparation and calls the
existing store commit action: actual verify_test -> opaque commit_verified ->
actual durable candidate/receipt readback. P04d's actual candidate/verification/
receipt/frozen knowledge/manifest/topology checks remain required. Re-read the
host/admission pins before and after the call through existing callHost. Compare
the stored candidate to the actual verified candidate. No JSON token import and
no treating an existing audit file/receipt as fresh qualification authority.

If the run has never committed, this explicitly verifies and durably commits the
candidate in its private run store; no source files are applied. If the identical
operation already committed, reverify and reconcile it. A different candidate,
corrupt/missing receipt, stale repository or changed tool/task/proposal/knowledge
must fail before DB ingestion. Never bypass Native/Wasm or linked-rule checks.
Native local outcome UNKNOWN means no DB ingestion; report UNKNOWN honestly.

## Stable immutable audit payload

New canonical envelope domain clickstack.verified-change, schema_version1:
project_id, mutation_id, receipt_id, base_project_root, candidate_project_root,
knowledge_revision, preparation_id, proof_level=PROJECT_VERIFIED_CANDIDATE_COMMIT,
verification=<complete actual native verification audit>,
authority=RECORDED_VERIFICATION_AUDIT_ONLY, release_authorized=false,
git_application=UNASSERTED. Keep exact native proof scope; finite scenarios and
rule-transition coverage never become a universal proof claim.

The body binds original base/candidate/knowledge/preparation and actual receipt.
Exclude replayed, run path/hash, Git paths/state, timestamps, staging result and
process-specific retry status from the immutable payload: one native operation
must produce the same bytes across exact retries. Full actual verification may
include frozen tool paths/profile metadata; it is deliberately shared only with
authorized project readers. No environment secrets/provider responses are added.

Canonical UTF8 body<=294912B, structural depth<=128, existing safe integer/scalar
rules. Validate using the shared bounded canonical parser with explicit128 depth,
not its default64: existing valid receipt/audit wrappers can exceed64. This is a
new audit-only bound, not a relaxation of source/preparation/rule parsing. Preserve
NUL/unicode in accepted reasons/source using BYTEA, no full-record JSONB.

Before persistence validate the complete finished body with the same parser and
identity checks as fetch. Native data inspection checks both exact source byte
roots and project/knowledge identities. Reject rather than truncate any body.
P05 exact source storage is reused, not independently reimplemented.

## Transaction and schema3

Append003-changes.sql;001/002 bytes and checksums remain unchanged. Version table
accepts1..3 with contiguous exact checksums; migration remains serialized,
transactional, explicit administrator-only and non-resetting. P05 source commands
accept validated schemas1..3; P06 retrieval accepts validated schemas2..3;
new audit commands require3. No implicit upgrade from an app command.

New verified_changes table: project_id,mutation_id,receipt_id,base_project_root,
candidate_project_root,knowledge_revision,payload_sha256,canonical_payload BYTEA.
PK(project_id,mutation_id); FKs to exact (project_id,root) revisions for both base
and candidate. ASCII hashes/ID and payload byte/hash checks. No mutable latest
pointer, timestamp ordering or new acceptance authority. ENABLE/FORCE RLS read/
insert policies use existing SESSION_USER project membership; app SELECT/INSERT
only, all forbidden-role/owner/DDL/mutation checks include the new table.

One transaction stores/compares the exact base and candidate source/derived
records through the existing P05 internal persistence seam, then inserts or
compares the complete audit body and all identity columns. No nested BEGIN or
provider calls. Any source/audit conflict or transaction failure rolls back every
new row; never overwrite. First insertion returns RECORDED; exact full data
returns ALREADY_RECORDED. Native mutation_id is the operation identity and the
payload SHA detects conflicting duplicates. A timeout/lost acknowledgement after
COMMIT is CM_OUTCOME_UNKNOWN, scoped by project/mutation/base/candidate; close
connection, no blind success or auto replay. get-change/exact fresh retry
reconciles data only. Local durable commit remains intact in every DB failure.

Distinguish local NOT_COMMITTED, LOCAL_OUTCOME_UNKNOWN, LOCAL_VERIFIED_MEMORY_PENDING,
LOCAL_VERIFIED_MEMORY_UNKNOWN and RECORDED outcomes. Known DB rollback is pending,
not no-local-commit. A lost local host acknowledgement cannot be renamed a known
failed commit. An operation that never reached the host remains NOT_COMMITTED.
No automatic source rollback/reset or temporary receipt deletion.

## Fetch and proof limits

get-change reads only the explicit authenticated project/mutation and bounded
payload; check canonical envelope/columns/operation/hash/roots/knowledge plus both
native-validated source revisions. Compare knowledge byte identity across base/
candidate and against the audit. Return the complete payload as recorded data,
not as requalification or current-root authority. Corrupt/wrong-project/missing
source/metadata payload fails closed. No mutable accepted/latest root is implied.
Audit rows are not semantic search inputs in this packet.

## Allowed implementation and acceptance

Allowed production: new tools/project-authoring/recording.mjs; small data-only
helper exports in application.mjs (original apply behavior unchanged); narrowly
factored P05 source-row persistence and audit methods in postgres.mjs/new changes.mjs;
003 SQL, version-aware schema/migration guards and explicit CLI/help/docs.
No Rust/runtime/Wasm meaning, old wire/CAS algorithm, ordinary apply/network,
retrieval/model settings, other applications, shared infrastructure or publication.

Before code: finite local/SQL split-effect and duplicate-identity cases; source
registry pins and independent source acceptance. Compatibility inspection traces
actual run_project_store_test commit/readback and ProjectVerification binding via
Serena, plus targeted Node helper reads (installed Serena only has Rust LSP).

Implementation proof: actual supported valid and hidden-rule-invalid proposals,
real Native/Wasm host with full frozen run, same-operation replay after later Git
commit, no Git/source/index change during ingestion, missing/corrupt receipt,
changed run/tool/proposal/knowledge/store/PID pins, read-only/foreign denial before
local effect, real dedicated SQL transaction rollback at source/audit boundaries,
conflicting immutable duplicates, two-connection retry, local/DB lost acknowledgement
and exact reconciliation. Include valid depth>64 and NUL/unicode compatibility.
Test schema2->3/fresh3 migration/retry/rollback and continued source/retrieval
compatibility. Normal tests make no DB/provider calls; explicit profiles own and
stop their disposable containers. Independent exact-commit code/security review
is required. Global convergence/evolution/compositional/release are later packets.

Preflight authorization is an observation, not a distributed lock: if an operator
revokes membership after preflight, SQL still denies the write and the already
verified local result remains MEMORY_PENDING. NOT_COMMITTED describes this
attempt's local effect, not absence of historical objects in its private store.

Compatibility: Serena resolved run_project_store_test in cli.rs; its actual
commit path already reconstructs verification, commits the opaque token and
compares candidate/receipt/verification readback. Targeted Node source reads
confirmed committedCandidate, knownNoLocalCommit, wrapper/run shapes and callHost
pin checks; only data-only helper exports are needed. The installed Rust-only
Serena ignores Node files, so they were inspected directly. No Rust change or
new native/serialized authority is needed. The P04d original apply behavior stays
covered by its existing real application tests.
