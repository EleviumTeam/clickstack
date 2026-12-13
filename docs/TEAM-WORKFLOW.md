# Multiple coding agents, one checked project

Give each executor its own Git worktree. Freeze its task and have it read the
project's generated AGENTS.md, then run prepare-v2, read the complete context,
fill the proposal template and use apply-v2. Keep the receipt and intentional
source commit. Each local result belongs to that exact source revision.

Use one integration worktree for acceptance. The integration owner supplies its
own current task, scope and expected combined behavior. Prepare there and copy
only the reviewed replacement declarations into the new template. Do not copy
an executor's old admission, trusted oracle or claimed PASS. Run apply-v2 on the
whole assembled candidate, inspect the staged diff and make the scoped commit.

If another change has already advanced the integration revision, the old run
refuses it. Prepare again against the actual current source. Even different
modules can share state, events, deadlines or mandatory rules. A locally valid
change can therefore fail when combined; resolve the intended behavior and
verify the combined candidate again. This workflow serializes acceptance; it
does not automatically merge conflicting logic or run a background coordinator.

Agent instructions explain the workflow. The actual CLI checks enforce its
source/task/oracle/rule/tool/receipt bindings when invoked. An agent with direct
filesystem access can ignore instructions; AGENTS.md is not a sandbox. Accept
only the checked result through your project's review/release path. ClickStack
does not claim to force every agent or unrelated deployment system to use it.

Run the finite reference acceptance profile after setup:

```bash
npm run test:team
```

It creates its own disposable repository and two executor worktrees, accepts two
freshly combined contributions, rejects a stale run and a hidden shared-state
rule violation, verifies exact retries and preserves unrelated staged/dirty
work. The executor lanes use explicit reference proposals; this is a functional
test of the workflow, not an AI model benchmark. It uses no model or network.
It does not edit your project or keep a service running.
