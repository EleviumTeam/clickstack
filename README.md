# ClickStack

**Structured programs. Focused AI edits. Verified changes.**

ClickStack is an experimental language and toolchain for coding agents. An
agent edits existing typed declarations instead of rewriting an entire
application. ClickStack assembles the proposed program, checks it, runs your
frozen scenarios on both Native and WebAssembly, and only then saves a verified
candidate and stages the changed source files in Git.

You bring a coding agent, such as Codex or Claude Code. ClickStack supplies the
language reference, relevant module context, an edit template, and a verifier.
It does not include an LLM or require an API key to run the example.

## Try it

Requirements: **macOS or Linux**, Git, Python 3, Node.js 22+, and Rust/rustup.
Windows users can use a Linux environment through WSL. Native Windows support
has not been validated. Setup installs the pinned Rust toolchain and WebAssembly
target, then builds the tools from this repository. It needs network access for
the Rust toolchain and packages.

```bash
git clone https://github.com/EleviumTeam/clickstack.git
cd clickstack
npm run setup
npm run demo
```

The demo creates an isolated counter project, rejects an incorrect change,
accepts a change from increment-by-one to increment-by-two after Native/Wasm
verification, stages the source changes, and safely repeats the accepted edit.
It prints the project path and verification receipt so you can inspect them.
This is a deterministic reference example, not a claim about AI success rates.

## Use your own agent

```bash
node bin/clickstack.mjs init ./my-counter
node bin/clickstack.mjs prepare ./my-counter tasks/increment-by-two.json
```

The second command prints an absolute run path, its SHA-256, and the apply
command. Give that command and the generated `context.json` and
`proposal-template.json` to your agent. Ask it to change the replacement
declarations in a separate `proposal.json` and run the printed apply command.
The starter contains an `AGENTS.md` explaining this process.

The task owner fixes the task, permitted modules, exact targets, scenarios and
expected results **before** the agent writes its proposal. The proposal cannot
change these inputs. Never weaken the expected results to make an edit pass.

After application, inspect the staged diff and run your wider application
checks before committing or releasing. See [the workflow](docs/WORKFLOW.md),
[the language guide](docs/LANGUAGE.md), and [the trust model](SECURITY.md).

## What it provides

- Typed, canonical JSON programs organized into bounded modules.
- Context containing target modules, their dependencies, the language reference,
  declaration hashes, and an exact proposal template.
- Existing-declaration edits with scope and stale-source checks.
- Type/effect validation, actual Native/Wasm agreement, and your scenario oracle.
- Durable content-addressed candidates and receipts, exact retries, and checked
  Git staging that preserves unrelated work.

## Current boundaries

**Version 0.1 is experimental and intended for local development.** It is a
bounded DSL, not a replacement for every general-purpose language. The edit
protocol changes existing declarations; creating modules, changing imports or
state layout requires a separate reviewed source change.

Passing your scenarios establishes the properties those scenarios check. It
does not prove an arbitrary natural-language task, complete application safety,
production readiness, or better AI performance. The candidate receipt explicitly
retains `release_authorized: false`. ClickStack is not an OS sandbox for an
agent that already has unrestricted access to your machine.

## Tell us what happened

This is an early public release. We especially want reports from a fresh machine:

- Could you run the quickstart without help?
- Did your agent understand the context and proposal template?
- What useful change did the language or verifier prevent you from expressing?

[Report a bug](https://github.com/EleviumTeam/clickstack/issues/new?template=bug.yml),
[share your first run](https://github.com/EleviumTeam/clickstack/issues/new?template=feedback.yml),
or [suggest a capability](https://github.com/EleviumTeam/clickstack/issues/new?template=feature.yml).
Please remove credentials and private program data from reports.

Contributions are welcome; start with [CONTRIBUTING.md](CONTRIBUTING.md).
Released under the [MIT license](LICENSE).
