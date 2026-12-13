# Checked composition of modules

A v2 task can target declarations in several modules. List every permitted module
in scope and each exact declaration in targets, then freeze scenarios for their
combined behavior. The generated proposal has one replacement per target. A
single apply-v2 assembles all replacements, resolves imports/types/effects and
checks the complete candidate with the actual Native/Wasm tools and applicable
base/candidate rules before staging the source.

Use view-v2 to inspect declared interfaces, bodies, consumers, effects and rules.
Every view binds the full source revision. Even when a transaction interface is
unchanged, its body can change behavior and invalidate the view's identity. An
old expected root is refused. Reprepare after source, type, imports, policy or
accepted knowledge changes; retain the complete mandatory context.

Current composition uses whole-candidate qualification and conservative full-root
invalidation. An individual module PASS or a stable interface does not establish
behavioral independence. No independently reusable behavioral proofs, incremental
verification cache or selective scenario skipping is implemented in 2.0. All pinned
checks still run. The profile remains bounded by the documented source/context
limits; no large-project performance claim follows from modular structure alone.

`npm run test:team` includes a real two-module edit, exact retry, a rejected wrong
combination, full native/guard receipt readback and interface/body invalidation.
See [team integration](TEAM-WORKFLOW.md), [views](PROJECT-VIEWS.md) and
[logical-state evolution](STATE-EVOLUTION.md).
