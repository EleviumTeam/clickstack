# P04d: checked project application and Git staging

Status: contract candidate. Upstream P04c code is independently accepted at
93290fa901349c606c9a4c74ae316d6f6659fe93. This packet connects existing actual v2 preparation, guarded qualification
and durable project commit to source application. It has no provider or DB calls.

## Result and compatibility

`prepare-v2 PROJECT TASK_JSON` returns its existing canonical schema2 project-run,
context and template, plus apply_supported=true and explicit apply_argv/command.
`apply-v2 RUN_JSON RUN_RAW_SHA256 PROPOSAL_JSON` reconstructs and actually
requalifies the proposal on each invocation, commits the opaque result locally,
then applies/stages only its checked declaration changes and module hash manifest.
It does not create a Git commit, push or release. The agent can inspect the staged
diff and make its own intentional commit. v1 commands/wires are unchanged.

Do not extend the closed schema2 preparation admission/run. Add a separate exact
store wrapper with domain=clickstack.project-store-admission, schema_version=1,
preparation (the complete original schema2 admission value), repository (absolute
private path). Canonical JSON without newline, max5242880B. The fixed wrapper
adds one level: depth<=65; the original inner admission still independently
passes its unchanged depth64 parser. Do not apply depth64 to the new wrapper. The wrapper
SHA pins every byte and its repository path for the native invocation. Its inner
source, project, task, targets, profile and tool pins still pass the original
schema2 admission parser; this does not deserialize a preparation/token.

Preparation creates a fresh private repository in its already private run directory,
with the P04c explicit v2 ABSENT root and objects/receipts/state/lock layout. Save
store-admission.json exclusively with mode0400. Use the actual host's initial
admission to save source data; it makes no execution claim. Run/status remain
PREPARED_NOT_APPLIED. Preparation remains free of source/index mutations.

The original admission.json/run.json are unchanged schema2 wire. On application,
verify owner-supplied raw run hash, closed run schema, canonical encoding, exact
Git root/HEAD/attached branch and all original source/admission/host pins. Derive
the sole allowed repository location from this real run directory; compare the
entire stored wrapper to {preparation:pinned admission,repository:derived path,...}
before passing its raw hash to the host. A proposal cannot select another store,
project, expected root, task, oracle, tool or knowledge revision. Earlier
preparation-only runs without their wrapper require new preparation, not implicit
upgrade/reset. Audit exports are never trusted to skip requalification.

## Native stages

Add init/read/commit operations for the separate store-wrapper wire, keeping
existing prepare/qualify schema2 actions unchanged. CLI arguments retain the
explicit --test-only flag and raw admission SHA. Bound regular no-follow file
reads and existing stdin caps apply. Open/pin the P04c project repository before
reconstructing preparation/qualifying. The pinned project ID comes from the
independently checked inner admission; the expected/candidate roots come only
from the actual preparation and qualification.

- init: original source admission, INITIAL_PROJECT_ADMISSIBLE receipt only.
- read: checked ProjectSource audit, no token reconstruction or execution claim.
- commit: reconstruct preparation; verify_test(canonical proposal); commit_verified
  using the actual token and pinned repository. Read back the candidate and
  return exact receipt, verification and candidate data. These values report an
  effect that already happened; they never confer a new effect's authority.

A native commit response must bind receipt proof PROJECT_VERIFIED_CANDIDATE_COMMIT,
base/candidate roots, project, unchanged knowledge, actual verification and readback.
An UNKNOWN root outcome reports failure and triggers no Git application. A later
identical invocation requalifies and reconciles the existing operation.

## Source and Git preconditions

Reuse the descriptor-pinned P03c complete source snapshot including knowledge.
All source members remain tracked stage0/mode100644 and index bytes must equal
the exact complete current source. No source path/topology/header/knowledge
change is permitted beyond canonical module-content hashes in the manifest.
Unrelated dirty/staged files are preserved. Filter inherited GIT_* variables,
use literal pathspecs, disable hooks/external diff/textconv and optional read-only
index refresh; never stash, reset, clean or overwrite a mismatching source.

Before local commit, current source must be either the exact admitted base with
its original source inode/root identities and no source diff from HEAD, or the
exact already-stored candidate staged in the index. Candidate retry requires
actual native store readback; a saved applied.json/PASS flag is insufficient.
A mixed source/index, changed knowledge, untracked/member mode change, symlink,
changed HEAD/branch/root identity or unknown candidate rejects before commit.

After native commit, verify its source/root/knowledge/manifest/topology and complete
unchanged-knowledge binding. Re-snapshot source/index and Git identity immediately
before Git. Generate a patch only from the actual admitted base and actual stored
candidate. Its path set is the manifest plus changed module files; knowledge is
byte-identical and not in the patch. ASCII portable paths avoid ambiguous patch
quoting. No shell command is constructed from paths or JSON.

Use the existing checked `git apply --index --check` then `git apply --index` path.
Git owns its index locking. Do not write source files through a second unguarded
writer. If current source is already the exact candidate/index, report
ALREADY_APPLIED after fresh qualification/receipt reconciliation. After application,
full source readback and index hashes must equal the checked candidate. Preserve
unrelated work and surface any uncertain Git effect for inspection/exact retry.
The operator must serialize source writers in one worktree; separate agent
worktrees/shared-current-root convergence are P10, not a claim of this packet.

## Split effects, retries and audit

Local durable commit and Git staging are separate effects. A local commit followed
by source/index/branch drift or Git failure is not APPLIED. Return nonzero with a
structured phase and available local receipt IDs, distinguishing no commit,
LOCAL_COMMITTED_GIT_PENDING and GIT_OUTCOME_UNKNOWN. Do not invent a rollback,
rename UNKNOWN to failure-before-effect, or reset user files. An exact retry from
an intact base can finish Git application; a staged exact candidate can replay.
Mixed/corrupt state requires explicit operator recovery and is never overwritten.

Normal success has ok=true, result=APPLIED or ALREADY_APPLIED,
authority=TEST_ONLY_ADMITTED_ROOT, release_authorized=false, the actual project and
knowledge roots, exact local operation/receipt IDs, guarded proof scope, changed
modules, staged status, patch digest and scenario/prefix counts. Export exact
immutable audit/patch files with create-or-byte-equal semantics. They are data.
An export failure reports its actual already-completed effect; it cannot erase
or authorize a commit. No source application can follow an unverified response.

## Scope and precode/acceptance proof

Allowed: project_authoring CLI/export seams and project native bin; narrow shared
Node project workflow/host/Git helper extraction; new project application adapter;
public CLI command/help; generated AGENTS-v2; focused wire/state/reference and
actual integration tests, docs. Reuse P04c API/shared CAS and P03c snapshots.
Forbidden: language/runtime/Wasm meaning, old v1 wire/store behavior, DB/retrieval,
interface migration, global agent acceptance, infrastructure or publication.

Before code: store-wrapper wire/identity fixture, exact inner admission binding,
wrong domain/version/project/store/proposal-origin negatives, and explicit split-
effect/retry state cases. Source-contract review is required. After code: actual
private-state valid apply/staged diff/receipt readback and identical retry; hidden
linked violation leaves store/source/index unchanged; staged unrelated work;
changed knowledge/source/index/HEAD/branch/inode/root/host/admission/proposal
bindings; v1 downgrade refusal; missing/corrupt receipt; local-commit-success then
Git failure followed by exact retry; post-host source drift refuses overwrite;
canonical/raw hash and unsafe-path limits. Normal npm tests stay offline.
Independent exact-commit code review and legacy quickstart remain required.
