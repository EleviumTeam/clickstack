# P03c: actual-worktree preparation adapter

Status: contract candidate. Opens preparation only, no candidate acceptance.

## Commands and native owner

Add explicit `init-v2 DIRECTORY PROJECT_ID` and `prepare-v2 PROJECT TASK_JSON`
commands; v1 init/prepare/apply/demo remain byte-compatible. Init refuses an
existing destination, validates a P02 short project ID, writes a canonical v2
counter starter with pinned canonical no-newline knowledge, task and English
agent instructions, then creates a local Git main baseline using the existing
starter-only identity (no global Git config). No remote or provider access.

Setup builds a separate `clickstack-project-authoring` binary, required feature
module-authoring-qualification, and writes a separate private
`.clickstack/project-toolchain.json`: domain=clickstack.project-tools,
schema_version=2, host and toolchain. Existing toolchain.json is unchanged.
The host pin identifies this new binary; the six execution tool pins are the
same actual artifacts as the v1 source build.

The new host supports only
`prepare ADMISSION_FILE ADMISSION_RAW_SHA256 --test-only`. Read admission with
no-follow/nonblocking regular-file checks, at most 5 MiB. No proposal stdin is
used. Check the operator raw digest, strict duplicate-free integer JSON,
canonical bytes without newline, depth64 and exact fields before deriving
anything. Missing command/flag/pin, future schema and other actions fail closed.

Admission has exactly domain=clickstack.project-admission, schema_version=2,
authority=TEST_ONLY_ADMITTED_ROOT, release_authorized=false, project_id, source,
task, scope, targets, profile and toolchain. Source is a complete P03a
ProjectSource value. The checked constructor, typed profile/tools and P03b
prepare_test own validation; no audit value reconstructs an opaque stage.

Success is an envelope with ok=true, authority/release flags and payload with
exactly preparation_id, context, proposal_template. Those are P03b outputs,
not an accepted edit. Failure is ok=false and a structured ProjectError (code,
detail,cause_code); a diagnostic grants no proof. Stdout has one JSON envelope,
no raw logs/source dumps; exit0 success, exit1 failure. No repository is opened
or initialized and no candidate object, root ref or receipt is written.

## Safe source snapshot

The manifest is fixed at modules.project.json under the actual project root.
It uses the original v2 fields/262144-byte file limit; modules retain newline
canonical JSON, per-file524288/aggregate2097152 limits; knowledge is strict
canonical JSON WITHOUT newline and at most1048576 bytes. No scalar coercion,
unknown fields, duplicate keys, unsafe integer or implicit file repair.

Use the existing descriptor-relative Python read operation unchanged, with
root inode pin and bounded files, no-follow ancestors/leaves, regular-file and
before/after checks. Validate safe ASCII paths and case-folded reserved,
equality and prefix collisions before opening declared paths. Keep v1's
65-files-per-read limit: first pin the manifest; read manifest+knowledge;
read manifest+up-to64 modules. Both later reads use the original root identity
and recheck exact manifest bytes. Compare file IDs across ALL batches to reject
hardlink aliases. Validate every module/knowledge digest from that same pinned
manifest and rederive ProjectSource in the native host. Mixed content cannot
be admitted merely because its filenames still exist. Node snapshot data is
not verification authority.

## Git, run and failure contract

Require a real Git top-level root, attached branch and HEAD. Ignore inherited
GIT_* environment overrides, disable hooks for commands, and use literal path
arguments (`--literal-pathspecs`) for all source members. Source members include
manifest, every declared module AND knowledge. Each must be tracked at mode
100644/stage0; its index hash equals actual canonical bytes, and source members
have no diff from HEAD. Unrelated dirty/staged/untracked work is preserved.
Before publishing PREPARED, repeat actual source snapshot, Git identity and
source-index checks and require the same project content/root/inodes as the
first snapshot. Refuse changes; never stash/reset/update-index/source-write.

Trusted task has the existing exact id/task/scope/targets/profile keys; task ID
is filesystem-safe1–64. Node freezes a canonical private admission from the
source, trusted task and actual project-tools pins. It hashes the host before
invocation and hashes admission before/after, then checks the envelope, source
root, knowledge revision, context/preparation hash and exact output membership.
No proposer-supplied context/metadata is used. Node does not reinterpret rules.

Write only a fresh private .clickstack/runs/<task-id>-*/ directory, excluding
symlinks and with exclusive files: admission.json (readonly0400), context.json,
proposal-template.json, run.json. Private partial outputs on a failure may
remain for inspection, but no PREPARED is returned. The run has exactly domain=
clickstack.project-run, schema_version=2, git_root, head, branch, host,
admission_sha256, project_id, project_root, knowledge_revision, preparation_id,
source_files (path/hash/file_id), root_id and status=PREPARED_NOT_APPLIED.
Run hash covers canonical bytes including its file newline. File IDs/root ID
are observational local preconditions, not portable source identity.
Return run path/hash, context/template paths and PREPARED_NOT_APPLIED, with
apply_supported=false. No apply command is advertised until P04 is accepted.

Bound diagnostics retain native nested error codes; Node prefix PA_CLI_ marks
adapter/config/Git/I/O/precondition failures. An unavailable tool, corrupt pin,
symlink/FIFO/directory, stale source/index/branch, bad manifest, wrong project,
untracked knowledge, collision, noncanonical knowledge and unsupported request
must fail before claiming preparation. No network/model/DB calls or changes to
shared infrastructure, v1 wires/runtime/receipts or other applications.

## Allowed paths and proof

Allowed: project_authoring/cli.rs and focused tests/export; new native bin and
Cargo bin registration; tools/project-authoring/{source,workflow}.mjs;
bin/clickstack.mjs dispatch; setup's separate project config output;
templates/AGENTS-v2.md; focused public tests/fixtures/docs. Existing core
semantics, v1 adapters, Python I/O primitives and canonical encoders are reused
without changing their contracts.

Before code: valid admission/run wire fixtures and shape/reference checks with
pin/version/required/extra-field rejection. After code: fresh setup, actual
init-v2/prepare-v2 using source-built host, identical native/P03b context,
complete mandatory rules and reproducible hashes; read-only source/index;
dirty unrelated work preserved; wrong project/source/knowledge/tool/admission
pin; unsafe/symlink/hardlink/nonregular paths; knowledge canonical newline;
untracked/staged/dirty knowledge; injected GIT_*; legacy workflow regression.
Source snapshots and task preparation establish no rule-execution evidence.
Independent exact source/contract and code reviews remain separate gates.
