# Verified edit workflow

## The operator and the proposing agent

The operator owns the task, permitted modules, exact declaration targets,
scenario expectations and tool pins. The proposing agent owns only its proposal.
Freeze the trusted inputs before the agent starts. A coding agent with broad
filesystem access is not sandboxed by these instructions; use separate OS
permissions or a sandbox when that distinction is adversarial.

## Start a project

After `npm run setup`:

```bash
node bin/clickstack.mjs init ./my-counter
node bin/clickstack.mjs prepare ./my-counter tasks/increment-by-two.json
```

`init` creates a fresh directory, a small module project, a task, agent
instructions and a local Git repository with an initial starter commit.
It refuses an existing directory. It does not configure your global Git identity.

`prepare` snapshots the actual source and index, checks a clean tracked module
baseline, pins the local tools and task, initializes a private content-addressed
store, and derives context from the exact declared targets. Unrelated dirty
files are allowed. The command returns a run file, its SHA-256, context and
proposal-template paths, and an exact apply command.

The generated run directory contains:

| File | Purpose |
| --- | --- |
| `admission.json` | Frozen source, scope, task, oracle and toolchain |
| `run.json` | Pinned Git worktree/HEAD, declaration targets and host |
| `context.json` | Relevant source, language schema/semantics and impact |
| `proposal-template.json` | Exact untrusted request shape |
| `repository/` | Durable objects, receipts and current root |

## Give the task to your agent

Pass the returned run hash and apply command to the agent. Ask it to:

1. Read the generated project's AGENTS.md and the run's context.json.
2. Copy proposal-template.json to a new proposal.json.
3. Edit only `plan.operations[*].replacement` to express the frozen task.
4. Execute the exact apply command printed by prepare, with proposal.json.
5. Report the receipt/root, changed files, and checks performed.

The template's input intent contains only `targets`. Its plan contains
`base_root`, `context_id`, and operations with `kind`, `section`, `id`,
`expected_declaration_sha256`, and a full replacement declaration. An unchanged
template is a rejected no-op. Do not copy the resolved audit intent as the
request intent; use the provided template.

Do not let the proposing agent change trusted tasks or scenario expectations.
Do not recalculate trusted pins from model-supplied values to accept a failure.

## Application and retries

The apply command reconstructs the chain in the Rust host, checks the complete
assembled program, executes every frozen scenario prefix on Native and Wasm,
compares outcomes and the oracle, commits a durable verified candidate, reads
it back, and applies a checked patch to the source files and Git index.

The adapter checks the exact worktree, branch, HEAD, source, index, module paths,
declaration targets and host/admission pins. It ignores inherited `GIT_*`
overrides so they cannot redirect the index. Symlinks/nonregular inputs, stale
source, changed index modes, extra targets and partial application fail closed.

Successful output contains `APPLIED`, the receipt ID and candidate root. Repeat
with the **same run hash and proposal** to reconcile an unknown outcome. A fully
matching candidate and index returns `ALREADY_APPLIED`; mixed states are refused.
The durable store and Git staging are separate effects; see SECURITY.md.

Inspect the diff and run relevant application tests before your own scoped
commit. Staging is not a commit, and a development candidate is not a release.

## Supported scope

The protocol replaces 1–16 existing declarations in an admitted set of modules.
It does not create/delete modules, change imports, identities, headers or state
layout. The source bundle is bounded at 2 MiB, context at 256 KiB, and proposals
at 288 KiB. Scenario profiles allow up to 16 scenarios and 32 operations per
scenario within a 6144-byte profile. At least one successful scenario is required.

Use the language schema returned in context for exact expression/update shapes.
This protocol deliberately refuses unsupported changes instead of silently
treating them as verified edits. Native Rust/API changes to the toolchain follow
its own contribution workflow, not the application declaration-edit protocol.
