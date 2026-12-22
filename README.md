# ClickStack 2.0

## Programming built for AI. Project knowledge built to last.

**An AI-native language and development stack for building and maintaining
projects with coding agents.**

People define the outcome. AI is the primary programmer. ClickStack gives it typed
program structures, explicit dependencies, versioned rules and reasons, precise
edit boundaries, and executable acceptance checks.

Writing a feature is only the beginning. As a project grows, agents change,
conversations end and more people contribute. The next agent still needs to know
**what the project does, what depends on its change, and which rules must hold**.
ClickStack puts that knowledge in the project: structured, versioned, inspectable
and connected to the code's acceptance path.

**Typed modules → dependencies and accepted knowledge → focused agent context →
structured edits → real Native/Wasm checks → durable receipt → Git.**

## Why a stack for AI?

A coding agent needs a reliable way to recover project context and make a change
without silently discarding related requirements. ClickStack's program format,
semantic graph, knowledge records, edit protocol, interpreter and verifier share
explicit identities. A source change and its accepted knowledge belong to one
versioned project root.

An agent can inspect a declaration and its consumers, read the applicable rules
and their reasons, fill an exact proposal template and receive executable feedback.
Required rules participate in actual candidate verification. The checked result
and its receipt can be retained for the next contributor.

**The goal is continuity: AI can keep developing a project as its code, logic
and team grow. Version 2.0 delivers the supported foundation for that workflow.**

## Try version 2.0

The commands below describe the current `main` branch. The published
[`v2.0.0` archives](https://github.com/EleviumTeam/clickstack/releases/tag/v2.0.0)
are an earlier source snapshot: they do not include the later `handoff-v2`, SDK
self-handoff, or operator task anchor. If you download a tagged archive, follow
the README and commands inside that archive. Do not mix a tagged CLI with the
current `main` instructions.

Requirements: macOS or Linux, Git, Python 3, Node.js 22+ and Rust/rustup. Setup
installs the pinned Rust toolchain/WebAssembly target and builds from this public
source. Initial package/toolchain installation needs internet access.

```bash
git clone https://github.com/EleviumTeam/clickstack.git
cd clickstack
npm ci --ignore-scripts
npm run setup
npm run demo:v2
```

The v2 demo creates two fresh reference projects. It rejects incorrect behavior,
rejects a private-state rule violation even though the public projection looks
valid, accepts the correct changes, reads back durable receipts and repeats the
commands safely. It prints paths so you can inspect the staged source. No model,
API key or team database is needed for the demo.

## Give your agent a real task

```bash
node bin/clickstack.mjs init-v2 ./my-project my-project
node bin/clickstack.mjs prepare-v2 ./my-project tasks/increment-by-two.json OPERATOR_TASK_ANCHOR_SHA256
```

Preparation returns `context.json`, a `proposal-template.json`, an exact run hash
and the apply command. Give these to your coding agent and have it read the
starter's **AGENTS.md**. The agent fills only the replacement declarations and
runs the returned `apply-v2` command. ClickStack rechecks the full candidate on
Native and Wasm, checks the applicable frozen rules, retains the receipt and
stages the exact source changes. Review the diff and commit the checked result.

The task owner freezes scope, targets, rules, scenarios and expected behavior
before the proposal, then supplies the task anchor from outside the agent's
write authority. `init-v2` prints the starter task's anchor. For a later task,
the owner can inspect it with `task-anchor-v2 PROJECT TASK_JSON` and retain the
digest in an operator-controlled record. The agent must not recalculate its own
approval. Preparation and application require the same anchor; changed task or
source data fail before a candidate commit. Your review/release path decides
which result to ship. See [the operator task boundary](docs/OPERATOR-TASK-ANCHOR.md).
See [the workflow](docs/WORKFLOW.md) and [the trust model](SECURITY.md).
For the exact guarantees, assumptions and a way to measure agent benefit, see
[Evidence and measurement](docs/EVIDENCE-AND-MEASUREMENT.md).

## What you gain

| Advantage | What ClickStack gives your agent and your project |
| --- | --- |
| **Rules that survive agent sessions** | Typed accepted invariants are versioned with project source and included in its identity. |
| **The reasons behind the rules** | Accepted decisions, provenance and supersession stay available to the next agent. |
| **Complete mandatory context** | Applicable rules are derived deterministically; semantic search cannot remove them. |
| **Source-derived relationships** | Declaration, type, state, event, deadline and conservative interference edges are inspectable. |
| **Focused exploration** | Request interface, body, consumers, effects or knowledge views for a named node. |
| **Private-state invariant checks** | Linked rules run on real scenario transitions, including state hidden from public projections. |
| **Shared team memory** | Optional PostgreSQL/pgvector stores exact revisions, reasons and reverified change history with project-scoped access. |
| **Search your existing knowledge** | Explicit pinned Ollama embeddings provide revision-scoped advisory retrieval. |
| **Checked logical-state conversion** | Freeze an exact plan and validate old/new typed values against every accepted rule for supported profiles. |
| **Checked team integration** | Separate worktrees contribute through fresh qualification of the complete combined candidate. |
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

Bring the coding agent you use. ClickStack supplies the program structure,
project knowledge and verified editing path. Agent sessions do not need to share
old conversations to read the accepted rules and reasons stored in the project.

## Optional shared memory and Ollama

Use [PostgreSQL 19 with pgvector](docs/TEAM-MEMORY.md) to retain exact revisions,
accepted reasons and reverified change history across machines. Configure a
scoped login; the adapter enforces authenticated project access and immutable
revision identity.

Connect an [existing Ollama embedding model](docs/TEAM-MEMORY.md#search-accepted-decisions-by-meaning) for
revision-scoped semantic search. Its model digest and dimensions are explicit.
Search helps discover relevant knowledge; deterministic mandatory context still
contains every applicable accepted rule. Normal editing/verification works locally.
The SDK is a CLI you build and run; team services are optional explicit connections.

## Working as a team

[Separate executor worktrees](docs/TEAM-WORKFLOW.md) contribute through one checked
integration path. A stale proposal is refused; fresh preparation and qualification
check the actual combined project. Different modules can share state and rules.

```bash
npm run test:team
```

This reference profile demonstrates accepted combined edits, stale-run rejection,
shared-state conflict rejection, exact retries, preserved unrelated work and
[checked module composition](docs/COMPOSITION.md). It uses explicit reference
proposals and actual Native/Wasm tools. It is a functional test, not a model benchmark.

## Explore and evolve

### Keep SDK work grounded in source

Contributors maintaining ClickStack itself can run `node tools/self/handoff.mjs`
after `npm run setup`. It returns the current SDK task, source-linked decisions
and evidence for an agent handoff. A stale evidence file causes an explicit
failure. The output is knowledge data; normal SDK tests, review and the existing
verified edit workflow remain required. See [SDK self-use](docs/SDK-SELF-USE.md).

- [On-demand views](docs/PROJECT-VIEWS.md): interfaces, bodies, consumers, effects and complete applicable knowledge.
- [Project handoff](docs/PROJECT-HANDOFF.md): one source-bound view of a target's rules, impact, optional surrounding-code links and preparation freshness for coding agents.
- [Logical-state evolution](docs/STATE-EVOLUTION.md): exact plans for unchanged declared interfaces or one private scalar-field addition, with typed state and all accepted rules checked before/after.
- [Language](docs/LANGUAGE.md): supported typed source structures and execution semantics.
- [Change history and retrieval](docs/TEAM-MEMORY.md): optional revision-scoped shared memory and audit.
- [Changelog](CHANGELOG.md): what changed in 2.0.

## Supported scope

Version 2.0 verifies supported bounded module projects and frozen scenario prefixes.
Existing source limits remain 2 MiB bundles, 1 MiB executable programs and 64 modules;
views/mandatory context have explicit byte budgets and refuse overflow. Ordinary
edits replace existing declarations. Logical-state conversion is data-only; live
session checkpoints and deployment belong to applications. Module composition
retains whole-candidate checks and conservative full-root invalidation.

Large-project capacity, independently reusable behavioral proofs and comparative
AI success rates need further evidence. The foundation and exact demonstrated
scope are documented; a development receipt does not authorize production release.
Legacy `init`, `prepare`, `apply` and `demo` commands remain available.

## Help shape the next version

Tell us whether a fresh download worked, whether your agent understood the
context, and which capability you need to build or maintain your project.

[Share your first run](https://github.com/EleviumTeam/clickstack/issues/new?template=feedback.yml),
[report a bug](https://github.com/EleviumTeam/clickstack/issues/new?template=bug.yml),
or [suggest a capability](https://github.com/EleviumTeam/clickstack/issues/new?template=feature.yml).
Remove private source and credentials from reports.

Created by **EleviumTeam**. Free and open source under [MIT](LICENSE).
Contributions: [CONTRIBUTING.md](CONTRIBUTING.md).
