# ClickStack

## The AI-native programming stack for vibe coding

**Programming, built for AI agents.**

ClickStack is a new programming stack designed around **AI as the primary
programmer**. People define the outcome. Agents work with typed program
structures, focused context, explicit edit contracts, and executable checks.

The idea is simple: give AI its own programming model and a complete path from
understanding a program to making a verified change.

**Programs are structured data. Agents get an editing protocol for that
structure.** The same program representation drives execution, dependency
context, typed edits, and verification.

**AI-native source → focused context → structured edits → Native/Wasm checks → Git.**

## Why a stack built for AI?

To make a useful change, an agent needs the program's structure, types,
dependencies, edit boundaries, and expected behavior. Reconstructing that context
is part of the work every time the agent approaches an unfamiliar project.

ClickStack makes those inputs explicit. Application logic lives in typed,
machine-readable modules. Context is derived from the program structure. Edits
target named declarations. The runtime checks the candidate against the frozen
task scenarios before the tool updates the source files.

**The problem we solve: how to turn an AI-generated edit into a focused,
inspectable program change with an executable acceptance check.**

This goes beyond prompting an agent to be careful: the source format, context
builder, edit protocol, interpreter, verifier, and Git workflow work together.

## What you gain

| Advantage | What ClickStack gives your agent and your project |
| --- | --- |
| **A programming model built for agents** | Typed, machine-readable modules with explicit identities, imports, and declarations. |
| **Context from the program itself** | Target modules, transitive dependencies, language schema, semantics, and impact information. |
| **A precise place to make the change** | Named declaration targets with their current content hashes. |
| **An exact edit template** | A complete proposal shape the agent can fill in with replacement declarations. |
| **Explicit task ownership** | The task owner fixes scope, targets, scenarios, and expected outcomes before the proposal. |
| **Type and effect checking** | The assembled program is validated before a candidate can be accepted. |
| **Privacy-aware program validation** | Declared data visibility participates in language checks. |
| **Real execution checks** | The verifier actually runs the program on Native and WebAssembly. |
| **Two execution targets** | Native and Wasm traces are compared for the same frozen scenario prefixes. |
| **Behavior-based acceptance** | Expected projections and error outcomes are part of the task's executable oracle. |
| **Checks throughout each scenario** | Every frozen scenario prefix is executed and checked. |
| **Coordinated module edits** | Multiple existing declarations can be changed and verified as one candidate. |
| **Protection against stale edits** | Source, declaration hashes, worktree, branch, HEAD, and index preconditions are checked. |
| **Content-addressed results** | Candidate roots identify the exact stored program bundle. |
| **Durable verification receipts** | Accepted edits leave a record you can inspect and verify. |
| **Safe exact retries** | Repeating the same accepted edit preserves its receipt and recognizes the applied source. |
| **Git-ready changes** | Changed modules and the updated manifest are staged for review and your own commit. |
| **Unrelated work preserved** | Checked application leaves unrelated staged, unstaged, and untracked files in place. |
| **Automatic module repinning** | The tool updates the manifest hashes for the verified source changes. |
| **Your choice of coding agent** | Use an agent that can read the context, produce JSON, and run the CLI. |
| **Local verification** | Once the tools are installed, verification runs locally without a model-provider call. |
| **A ready-to-edit starter** | Create a counter project with modules, a task, Git, and agent instructions. |
| **Agent instructions included** | Generated projects contain AGENTS.md with the verified editing workflow. |
| **A source-built toolchain** | Native and Wasm artifacts are built from the same public repository. |
| **A free reference demo** | Try the complete edit/check/save/retry cycle without a paid model or an API key. |
| **Open source under MIT** | Read the implementation, adapt it, build on it, and contribute. |

You bring a coding agent, such as Codex or Claude Code. ClickStack gives it the
programming structure and tools to work through this workflow.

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

## A complete development loop

1. **Define the outcome.** Freeze the task, permitted declarations, and expected behavior.
2. **Give the agent the context.** ClickStack derives the relevant modules and exact edit template.
3. **Let the agent propose the change.** The proposal expresses replacements in the language's typed structure.
4. **Execute the checks.** ClickStack validates the candidate and runs the frozen scenarios on Native and Wasm.
5. **Keep the verified result.** Inspect the receipt and staged diff, run wider application checks, and commit.

**Public preview:** version 0.1 is experimental and intended for local
development. Verification establishes the behavior checked by your frozen
scenarios. For the supported edit scope and trust model, see
[the workflow](docs/WORKFLOW.md) and [SECURITY.md](SECURITY.md).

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
