# P03: source-bound knowledge preparation

Status: contract candidate. P02 accepted code is
`c0754e3a16b06072a2b30c49a1b7b747652466b9`.

## Split and critical path

P03a constructs one immutable source identity for modules plus admitted knowledge.
P03b constructs a versioned prepared context/proposal template bound to that
identity, the task, targets, oracle and tools. P03c exposes guarded CLI preparation
from an actual Git worktree. P04 adds execution and durable acceptance. These are
sequential bounded packets; source identity alone cannot authorize an edit.

## P03a wire and identity

A ProjectSource has exactly domain=`clickstack.project-source`, schema_version=2,
manifest, modules and knowledge. It contains no self-declared root or proof.
The serialized source is strict canonical JSON without trailing newline, at most
4 MiB, depth 64. `project_root = SHA256(the canonical source bytes)`.

The manifest has the six existing module-manifest fields (domain, schema_version,
language_version, entry, modules, link_order), plus project_id and knowledge.
Its domain remains `clickstack.module-project`; schema_version is 2. Project ID
uses the P02 identifier grammar and must equal the separately expected project ID.
`knowledge` has exactly path and sha256. Its path is a safe relative source path;
its digest is lowercase SHA-256 of the canonical knowledge document, with no
newline. Knowledge belongs to the same project and is parsed/type checked by P02
against the normalized verified module bundle. Snapshot status is not approval.

Module files retain their existing canonical trailing-newline format and pins.
Module paths, the fixed manifest filename `modules.project.json`, and knowledge
path cannot collide under ASCII case folding, including ancestor/descendant
file-versus-directory collisions. Paths contain only ASCII alphanumeric/period/underscore/
hyphen components separated by `/`; no empty, `.` or `..` component, backslash,
absolute path, `.git` or `.clickstack` component (case insensitive) is allowed.
The original canonical v2 manifest plus its file newline must fit 262144 bytes
before normalization; the existing normalized v1 limit also remains. The new
metadata cannot disappear before resource accounting. No file is opened by
P03a; later filesystem adapters must use the existing bounded FD-safe snapshots.

Normalization removes project_id and knowledge from a COPY of the manifest and
sets schema_version=1. The existing ModuleBundle::from_source validates all other
source data and reassembles the program. No header/import/type check is bypassed.
Both supported language versions remain queryable; authoring profile restrictions
are checked separately by the existing module session.

`module_root` and `module_source_root` identify only that normalized module view.
`knowledge_revision` identifies the P02 document. They must not be presented as a
v2 acceptance root. The authoritative v2 source identity is project_root, covering
the complete original v2 manifest, actual module values and knowledge values.
Embedding/index changes do not change this source identity. Tool/language/analyzer
identities additionally bind preparation and verification in later packets.

Changing a rule, reason, status, project ID, module, pin or manifest changes the
project root. An inconsistent knowledge pin/project, invalid module hash, unsupported
version or extra field is rejected, not normalized away. Raw v2 manifests are
rejected by v1 source loaders and ModuleBundle; only this explicit typed projection
can construct a normalized view. Audit JSON grants no source/preparation capability.

## P03a implementation boundary

- Allowed: `crates/click-core/src/project_authoring/{mod,source,tests}.rs`, its cfg
  export in lib.rs, focused fixtures/tests and read-only knowledge getters if
  required. Existing data constructors are reused without semantic changes.
- Forbidden: Node CLI/file writes, existing authoring wires, store/CAS/receipts,
  runtime behavior, execution checks, DB/model/network, publication.
- Public data API: parse canonical bytes with expected project ID, derive from
  component values through the same parser, inspect IDs/audit/canonical bytes.
- Initial output is a checked data snapshot only. No commit/approval method and
  no deserialization into an opaque source instance.
- Diagnostics: PA_WIRE_INVALID, PA_UNKNOWN_SCHEMA, PA_RESOURCE_LIMIT,
  PA_PROJECT_MISMATCH, PA_KNOWLEDGE_PIN, PA_PATH_INVALID, PA_PATH_COLLISION;
  module/knowledge validation errors retain an explicit nested error code.
- Proof: cross-language golden source/module/knowledge roots; module/rule/reason
  changes; cross-project and tampered knowledge; missing/extra/version fields;
  path alias/traversal/reserved paths; source/resource and canonical boundaries;
  actual v1 loader rejection; compile-fail construction. Existing checks remain.
- Exact base: accepted P02 plus the reviewed P03a source/contract gate. One writer.
- Independent contract review precedes implementation; exact code review follows.

## P03b/P03c contract direction (not open for code yet)

Preparation reconstructs the existing opaque module session, resolved targets and
module context from operator-pinned source/task/scope/profile/toolchain inputs.
It adds the complete deterministic P02 context, then binds the resulting context
and template to project_root and knowledge_revision. A proposal owns replacement
declarations only. Trusted task/oracle/knowledge/source/target/tool inputs cannot
come from the proposal. Different source or knowledge revisions require reprepare.

The Node adapter freezes actual tracked source, knowledge, worktree/HEAD/index
and tool pins. An explicit v2 project command keeps legacy commands operational.
P03 alone does not accept a rule-verified change; missing P04 support fails closed.
The P03b/P03c exact wire/size/template contracts are refined and reviewed against
the accepted P03a API before their implementations begin.
