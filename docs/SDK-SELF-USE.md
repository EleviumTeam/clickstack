# Use ClickStack to maintain ClickStack

This SDK uses its own native-backed project-knowledge views to recover accepted
implementation decisions before native work. The catalogue is a real read-only
ClickStack language2 project under self/project. It has no commands, transactions
or fake counter behavior. Projections identify components and bind reviewed
source-evidence records by digest. Knowledge contains accepted node-scoped
reasons. Zero state invariants are claimed for this read-only catalogue.

After the ordinary setup, run from the SDK checkout:

```bash
node tools/self/context.mjs
node tools/self/context.mjs preparation
node tools/self/handoff.mjs
```

The command returns existing capabilities, exact source paths/hashes, accepted
reasons, a current-task handoff and native catalogue/view identities. It checks
all source bindings, including those outside a focused view, and rereads inputs
before successful output. It does not write SDK files, apply code, launch tests,
connect to a database/model/provider, commit or deploy. Existing view tools use
owned temporary request files and clean them up.

Use `handoff.mjs [COMPONENT]` at the SDK task assignment/resumption boundary.
It loads the same freshly checked data in the same process, then emits a bounded
agent handoff with the task, accepted decisions, source evidence and explicit
work instructions. It refuses stale source or malformed task data before output.
The agent should receive this result as its initial task context; a saved handoff
is never an edit or release receipt. This repository provides no Codex-wide
automatic chat injection, so a caller that bypasses this command is not forced
to read it. Existing `prepare`/`apply` still own supported language edits.

Use the output before proposing a missing capability, modifying the linked
implementation, or resuming this work in another chat. Read the actual source
when the task needs it; a decision summary is not the implementation. A direct
newer user instruction takes precedence over the stored task handoff.

## Authority and boundaries

`authority=SDK_KNOWLEDGE_DATA_ONLY`, `native_code_verified=false` and
`release_authorized=false` are unconditional. Source pins establish that the
reviewed evidence bytes are still current. They do not prove Rust/JS behavior,
the truth of arbitrary prose, task completion, release readiness or self-hosting.
The catalogue's project root identifies the catalogue, not the native SDK tree.
The native SDK is still compiled/tested with Rust and reviewed normally.

The adapter reuses viewProject and the configured pinned native authoring host.
No alternate language parser, model-generated approval, saved PASS authority,
background service or new shared database is introduced. This workflow assists
contributors through AGENTS/CONTRIBUTING; it does not sandbox filesystem access
or enforce every action in CI. The current task is handoff data, not a new job
scheduler, owner lease or authorization system.

## Stale source

`SS_STALE_EVIDENCE` means the linked source changed. Preserve the change. Inspect
the changed component and determine which accepted statements remain accurate.
Do not overwrite native work or update pins merely to make the command pass.

For an intentional reviewed SDK change:

1. Update affected knowledge reasons/statuses as reviewed metadata. Retain the
   existing knowledge lifecycle rules; this package does not change them.
2. Update the affected source-evidence SHA values in self/bindings.json.
3. Set that component projection's binding_sha256 to SHA256(canonical component
   binding row). Object keys use the SDK canonical encoder, without a final LF.
4. Recalculate changed module pins (canonical module + LF), then the knowledge
   pin (canonical knowledge without LF), in self/project/modules.project.json.
5. Load the context, inspect the metadata diff and retain normal native checks
   and independent review. Commit only the intentional change.

The source binding excludes self/project and self/bindings.json to avoid hash
cycles. The native-checked projections bind the complete source-binding rows;
current-task bytes are independently included/rechecked by their raw SHA. There
is no automatic repin or acceptance command. Adding a new knowledge kind or
native verification mechanism requires a separately reviewed SDK change.

Supported source-binding limits are 16 components, 16 evidence files/decision ids
per component, 1MiB per evidence file and 8MiB unique evidence total. Metadata is
strict canonical JSON+LF, <=256KiB per file. Missing/untracked inputs, unsafe
paths/symlinks, schema errors, digest/scope/decision mismatches and source drift
return failed SS_* responses, never a partial successful context.

## Checks

```bash
node --test tests/sdk-self-use.test.mjs
npm test
```

These check the data adapter and existing knowledge path. They do not replace
native tests for an actual Rust change. This additive package changes no runtime,
existing tool pins, application source, game SDK pin, CI or deployment.
