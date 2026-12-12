# Security and trust model

ClickStack 0.1 is an experimental local development tool. Do not use its
development-only qualification receipts to authorize production deployments.

The task owner selects and freezes the source, task, permitted modules, exact
declaration targets, expected scenario results, tool hashes and run hash before
the agent proposes an edit. Treat the proposal as untrusted. Application
reconstructs the verification stages in the Rust host, executes the scenarios
on Native and WebAssembly, and reads the committed object back before Git staging.

Keep the task/run pins outside the proposing agent's authority. Giving an agent
permission to replace the task, oracle or trusted hashes defeats this boundary.
The generated files explain the workflow; they are not an OS permission system.

Verification runs the frozen scenarios and their prefixes. It is not a proof of
all possible behavior. Review the diff, test the wider application, and retain
your own release gates. The receipt grants no production release authority.

Use a private working directory and one writer per application worktree. Git's
index lock and checked patch application protect the changed files; they do not
make an entire filesystem transaction crash-atomic. A crash or I/O error during
staging may leave an unknown or partial state. Inspect source and index, retry
only the exact original inputs, and preserve unrelated work. The tool refuses
mixed states rather than resetting files automatically.

Host and tool pins assume the operator controls the files being executed. This
is not a sandbox against another privileged process swapping executables or
files between checks. Run untrusted agents in an appropriate separate sandbox.

For suspected vulnerabilities, use GitHub's private vulnerability reporting
when available. Do not publish credentials or exploit details in public issues.
