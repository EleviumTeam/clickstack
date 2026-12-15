# Working on ClickStack

This repository contains the standalone ClickStack development toolchain.
Read README.md, docs/WORKFLOW.md and SECURITY.md before changing behavior.

Keep the language/runtime, verifier, storage and CLI boundaries explicit.
Never accept a serialized receipt or saved context as new verification authority.
Preserve canonical bytes, frozen task/target/oracle/tool pins, checked source
preconditions, durable receipt/root ordering, and exact retry behavior.
Do not silently expand authority or claim proof beyond the frozen scenarios.

Use the existing architecture and focused regression tests. Run `npm test` and
the relevant Rust tests. Keep all user-facing documentation and messages in
English. Do not commit .clickstack/, target/, credentials or local absolute paths.
Do not add provider calls or network access to normal verification operations.

This file is for maintaining the toolchain. Generated application projects get
their own AGENTS.md with the verified declaration-edit workflow.

## Use ClickStack knowledge while maintaining this SDK

After the existing setup, run `node tools/self/handoff.mjs` when assigning or
resuming an SDK task. It loads the fresh source-linked context and current task
in one command. Run `node tools/self/context.mjs` for a data-only inspection.
A component name (for example
`preparation`, `application`, `knowledge`, `views`, `memory` or `self_use`) focuses
the response. Read the actual current task, source-linked accepted decisions and
limitations. Follow docs/SDK-SELF-USE.md when an evidence pin is stale; inspect
and reconcile the affected implementation before updating reviewed metadata.
Do not reset native work or blindly repin to silence a mismatch.

This is checked project knowledge, not verification of Rust/JS correctness or a
release receipt. Keep ordinary native tests, independent review and deployment
ownership. Rust changes still follow the native contribution workflow; they
cannot be submitted as ClickStack replacement declarations. Current task data
is a handoff, not permission to override a newer direct user instruction.
