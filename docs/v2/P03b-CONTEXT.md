# P03b: checked project preparation

Status: contract candidate, refined against the accepted P03a source API.
This opens only read-only preparation. It does not open candidate application.

## Inputs and ownership

`ProjectPreparation::prepare_test` consumes an opaque ProjectSource and the
operator's task string, admitted module scope, VerifierProfile, Toolchain and
1–16 DeclarationTargets. It uses ModuleSession::admit_test, resolve, context and
proposal_template without weakening their checks. In particular admission must
check the actual tool bytes; a saved context is not admission. LanguageV1 remains
queryable via P03a but cannot enter the LanguageV2 authoring profile.

Missing, empty, duplicate, outside-scope or unresolved targets fail preparation.
Target graph IDs are derived from the resolved declaration targets, using the
P01 JSONPointer escaping, never supplied as separate untrusted knowledge scope.
The ProjectKnowledge context is recomputed against the same normalized source
and those derived targets. It includes all deterministic mandatory rules and
their required accepted decisions. No retrieval or network input is accepted.

The module session, resolved intent and module context remain opaque fields of
the preparation, available internally for P04. There is no public constructor
from context JSON, no Deserialize, no commit/approval method and no mutable
access to those fields. Public access returns cloned audit data only.

## Context wire and identity

The context has exactly these fields:

- domain=`clickstack.project-context`, schema_version=2;
- project_root (P03a authoritative root), knowledge_revision (P02 digest);
- task_sha256, profile_sha256, toolchain_sha256: SHA-256 of UTF-8 task bytes and
  canonical typed profile/toolchain JSON respectively;
- module_context: complete existing checked ModuleContext audit;
- knowledge_context: complete existing checked ProjectKnowledge context;
- proof_level=`PREPARATION_NOT_VERIFICATION`.

Both nested contexts are derived, not accepted from the caller. Their source
roots must equal the ProjectSource normalized module source root. The knowledge
revision and module context profile hash must match the outer bindings.
The existing module context binds the session (source, scope, task, profile and
actual tool pins), language schema/semantics and resolved declaration hashes.
The knowledge context binds the graph/analyzer version. Those identities remain
inside the canonical context hash even when not duplicated as outer fields.

Canonical context (no newline) is at most 524288 bytes, in addition to the
existing 262144-byte limits on each component. Refuse an oversized combined
context: no truncation, clipping or reduction of mandatory records. The
`preparation_id` is SHA-256 of the entire canonical context. It is not stored
inside the hashed context. Repeated preparation from identical admitted inputs
is byte identical. Changing source, knowledge, task, scope, targets, profile,
tool pin or language/analyzer identity changes it or refuses admission.

## Untrusted proposal template

The returned template has exactly domain=`clickstack.project-proposal`,
schema_version=2, project_root, knowledge_revision, preparation_id, intent and
plan. Intent and plan are the exact existing ModuleSession template. The agent
may later change only `plan.operations[*].replacement`. In particular source,
knowledge, task, targets, oracle, prepared ID and expected declaration hashes
are operator-owned. A template is an unverified no-op, not an accepted edit.
Canonical template is at most 294912 bytes; refuse if it cannot fit. A v1 host
rejects this v2 outer wire. P03b adds no proposal acceptance or generic caller-
supplied context parser. P04 will reconstruct and match every frozen binding.

## Boundary and executable proof

Allowed implementation: `project_authoring/preparation.rs`, focused preparation
tests, mod.rs export and narrowly read-only source accessors if needed. No CLI,
store, receipts, source edits, rule execution, model/DB calls or public release.
Existing ModuleSession methods are reused, not duplicated or made less strict.
Diagnostics retain nested module/knowledge codes under PA_MODULE_PREPARATION or
PA_KNOWLEDGE_CONTEXT; PA_CONTEXT_LIMIT, PA_TEMPLATE_LIMIT and
PA_TARGET_INVALID identify composition failures.

Before code: shape fixture and canonical identity reference with expected
rejections. These are wire examples, not trusted kernel objects or execution
proof. After code: actual admitted tools, canonical repeated context/template,
different task/profile/knowledge/scope/targets/tool bytes, missing/duplicate/
outside-scope targets, full mandatory context, too-large complete contexts,
LanguageV1 refusal, opaque compile-fail and v1-host rejection. Normal tests stay
offline and providers are never called. Fresh source-built Native/Wasm CLI tests
remain required separately. Independent source/contract and exact code review
are separate gates.
