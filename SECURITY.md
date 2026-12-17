# Security and trust model

ClickStack 2.0 checks development candidates. Its qualification receipts retain
their explicit development-only authority; production deployment belongs to the
application's release process.

The task owner selects and freezes the source, task, permitted modules, exact
declaration targets, expected scenario results, tool hashes and run hash before
the agent proposes an edit. Treat the proposal as untrusted. Application
reconstructs the verification stages in the Rust host, executes the scenarios
on Native and WebAssembly, and reads the committed object back before Git staging.

V2 project identity includes exact source and versioned knowledge. Required rules
are selected deterministically from the base/candidate dependencies and checked
through actual guarded scenario execution. Proposals cannot weaken the accepted
knowledge. Graphs, on-demand views and semantic search are data; none can replace
the opaque verification stages or silently remove mandatory obligations.

Keep the task/run pins outside the proposing agent's authority. Giving an agent
permission to replace the task, oracle or trusted hashes defeats this boundary.
The generated files explain the workflow; they are not an OS permission system.
The v2 CLI now requires an operator task anchor at both preparation and application.
Its SHA-256 binds the complete task and exact source, but a digest supplied or
recomputed by the proposing agent is not operator approval. A direct Native
`--test-only` store caller can still qualify its own submitted scenarios and
produce a development receipt. Treat that receipt as scenario evidence only;
operator approval and release require a separately controlled boundary.

Verification runs the frozen scenarios and their prefixes. It is not a proof of
all possible behavior. Review the diff, test the wider application, and retain
your own release gates. The receipt grants no production release authority.

Use a private working directory and one writer per application worktree. Git's
index lock and checked patch application protect the changed files; they do not
make an entire filesystem transaction crash-atomic. A crash or I/O error during
staging may leave an unknown or partial state. Inspect source and index, retry
only the exact original inputs, and preserve unrelated work. The tool refuses
mixed states rather than resetting files automatically.

Optional PostgreSQL/pgvector memory requires authenticated project membership and
explicit configuration. Stored revisions/search results are scoped data, not
new edit authority; history ingestion requalifies actual local evidence. Local
commit, Git staging and database commit retain separate failure/UNKNOWN outcomes.
Ollama retrieval is explicit, model-pinned and advisory. Normal verification has
no model/database call. See [team memory](docs/TEAM-MEMORY.md).

Logical-state evolution validates exact typed values and accepted rules for its
supported plans. It does not restore runtime queues, counters or dedup receipts,
apply source or authorize release. See [state evolution](docs/STATE-EVOLUTION.md).

Host and tool pins assume the operator controls the files being executed. This
is not a sandbox against another privileged process swapping executables or
files between checks. Run untrusted agents in an appropriate separate sandbox.

For suspected vulnerabilities, use GitHub's private vulnerability reporting
when available. Do not publish credentials or exploit details in public issues.
