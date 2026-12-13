# Focused source views for coding agents

Use a read-only view to inspect one supported declaration or related state/policy
node. No model, database or source edit is involved:

```bash
node bin/clickstack.mjs view-v2 /absolute/path/to/project decl/transactions/counter.advance interface
node bin/clickstack.mjs view-v2 /absolute/path/to/project decl/transactions/counter.advance body
node bin/clickstack.mjs view-v2 /absolute/path/to/project decl/transactions/counter.advance consumers
node bin/clickstack.mjs view-v2 /absolute/path/to/project decl/transactions/counter.advance effects
node bin/clickstack.mjs view-v2 /absolute/path/to/project decl/transactions/counter.advance knowledge
```

Each result names its full project root, knowledge revision, graph/analyzer/viewer
identity and actual pinned native host hash. An optional final EXPECTED_PROJECT_ROOT
argument refuses a different current revision. The CLI rechecks actual source
file identities and bytes after the native call; changed source is not returned
as a successful old snapshot.

The body is the exact source declaration. Interface omits only transaction steps
and reports that omission; other interfaces retain their declared bodies rather
than inventing return types. Consumers show direct typed incoming relationships
and conservative static impact. Effects preserve direct graph edges and separately
identify declared transaction dispatch; interference is not mistaken for a call.
Knowledge includes the complete applicable base-target rules and accepted reasons.
Candidate verification can add obligations introduced by new dependencies.

`complete_for_view` describes the selected view. It is not complete project
context or a proof that a future change is correct. The entire result must fit
256KiB; overflow fails instead of silently removing required information. All
views require ordinary prepared/qualified application before source acceptance.

The initial policy is RECOMPUTE: no persistent cache, additional index or Salsa
service is installed. A changed body/type/import/policy/rule/reason changes full
root-bound view identity, even when the displayed interface looks the same.
External display caches must also compare current root and exact native host pin.
No cached view can skip normal qualification or authorize a code edit.

This adds bounded on-demand output to the supported source profile. It does not
increase global source limits or establish million-line capacity/performance.
