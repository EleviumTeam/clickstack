# SDK self-use: source-linked project knowledge

Owner instruction: use ClickStack while maintaining ClickStack itself. The
observed failure was proposing capabilities already implemented after losing
accepted context. Preserve the active application delivery and all existing
native verification. This package is additive and isolated.

## Existing boundary and outcome

Rust source is not ClickStack program source. Existing ProjectKnowledge requires
a checked language ModuleBundle. Do not feed Rust to apply-v2, fake a counter
proof for native code, change language/runtime semantics, or claim self-hosting.

Create a real read-only ClickStack catalogue project under self/project. Its
projections identify SDK components and their source-binding digests; it has no
commands, transactions or mutable business workflow. Accepted decisions explain
existing implementation and its boundaries. No ornamental state invariants or
fake native-validation receipt. The required terminal state is immutable false.

A small tools/self/context.mjs adapter uses the EXISTING native-backed view-v2
implementation to load this catalogue's knowledge. It also checks the actual
native/JS/document source files against reviewed source bindings. Output is
SDK_KNOWLEDGE_DATA_ONLY, native_code_verified=false, release_authorized=false.
This verifies data identity/freshness, not Rust correctness or task completion.

The actual task and remaining integration state live in self/current-task.json.
They are versioned handoff data, not a second queue/lease/authority system.

## Write scope

Allowed: self/**, tools/self/**, tests/sdk-self-use.test.mjs,
docs/SDK-SELF-USE*.md; additive sections in AGENTS.md and CONTRIBUTING.md.
No runtime/compiler/Rust, existing CLI/parser/store, package configuration,
existing pins or frozen binaries, application/game, CI, infrastructure or deploy
changes. One implementation writer; independent SOURCE then CODE review.

## Data contract

All authored metadata uses existing strict canonical JSON with required LF
(except the existing knowledge format, whose canonical bytes have no LF).
self/bindings.json is a closed object with domain, schema_version, components.
Each component: id, node, status, decision_ids, evidence. IDs are unique bounded
names; node is its exact decl/projections/sdk.<id>; status is IMPLEMENTED.
Decision ids are unique, exactly cover the accepted catalogue decisions, and
must belong to the component's node scope. Every evidence row is closed path +
sha256, points to an existing tracked regular file under this SDK repository,
and is a safe relative path; no self/ dependency cycles or .git/build/secrets.
Each projection contains exactly one constant Text binding_sha256 equal to the
SHA256 of that component's full canonical binding row. This binds the reviewed
source evidence to the native-checked project identity.

self/current-task.json is closed domain/schema_version/id/goal/status/scope/
next_step. Explicit allowed status values: IN_PROGRESS, READY_FOR_INTEGRATION.
It describes this actual self-use task; no invented external owner or job state.
The adapter includes its exact raw SHA and rechecks it before successful output.

`node tools/self/context.mjs [COMPONENT]` is read-only. No args returns every
component. Unknown/extra arguments fail, no guessed target. For every emitted
accepted decision, all associated reviewed source pins must be current.
All catalogue bindings are checked even for a focused request, so stale accepted
knowledge is never returned as a complete current view.

The adapter resolves its SDK root from its own file, verifies actual Git root,
uses the existing sanitized Git helper (ignores inherited GIT_* redirects),
requires catalogue/task/bindings/evidence tracked, checks safe paths and symlink
components, applies bounded regular reads and canonical closed schemas, validates
bounded counts/strings/digests, calls native-backed viewProject(), validates
cross-bindings/decision coverage, then rereads all inputs/evidence before output.
Limits: metadata 256KiB each, catalogue uses existing source/view limits, <=16
components, <=16 evidence files/decision ids per component, each evidence file
<=1MiB and unique evidence aggregate<=8MiB. Reject unsupported/malformed data;
no partial successful output, silent truncation, network or filesystem writes.
Existing viewProject's owned temporary request files are allowed and removed.
Errors use stable SS_* codes. No credentials in authored metadata/output.

Success includes current Git HEAD, catalogue project/knowledge roots, native host
pin, task + task hash, source_bindings_rechecked=true and the selected component
knowledge. View completeness is scoped data only, not project-wide proof.
The tool has no automatic repin, apply, build, commit, task completion or release.

## Maintenance and adoption

AGENTS instructs native SDK contributors to read this context before proposing
changes or claiming a capability missing. Source drift is a refresh/review
requirement, not a reason to reset native work or blindly recalculate pins.
Keep native implementation, tests/review, verified language edits, and release
as separate scopes. The command does not sandbox an agent with filesystem access
or enforce every action in CI. A catalogue change is maintained as reviewed SDK
metadata; existing language/knowledge loaders still validate its own shape.

First source-linked components cover preparation, application/receipt bindings,
knowledge lifecycle, focused views, and optional shared memory/retrieval. Existing
features are explicitly marked IMPLEMENTED; unsupported architectural-policy/
Rust-verification claims are described as limitations, not implemented features.

## Verification

- Real native-backed context of this SDK catalogue, all/focused and new process.
- Fresh data preserves SDK source, Git HEAD/index and unrelated dirty work.
- Reject source drift, altered binding digest, missing/untracked source,
  symlink/path escape, unknown ids, wrong schemas, task drift and stale/forged
  input records. Never return complete=true for a failed dependency.
- Use existing frozen native host/tools; no new native build. No Rust changes.
- Focused tests then existing npm test once using pinned tools; independent CODE
  review and exact scoped commit. No application benchmark, push or deploy.
- Native Rust verification remains ordinary Rust tests and independent review.
