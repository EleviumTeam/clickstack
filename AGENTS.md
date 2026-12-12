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
