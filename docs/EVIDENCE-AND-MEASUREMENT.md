# Evidence and measurement

ClickStack is intended to help a coding agent continue work on a growing project
without losing accepted rules or silently changing the test it must pass. These
are separate claims. A successful demonstration of one does not prove the other.

## What the current implementation establishes

For a supported v2 task, let `S` be the pinned source and knowledge, `T` the
owner's task and allowed targets, and `O` its complete frozen scenario profile.
The operator task anchor is `A = SHA256(canonical(S, T, O))`, with the exact
domain-separated fields defined by `task-anchor-v2`. The operator must retain
the approved `A` outside the proposing agent's write authority. `prepare-v2`
and `apply-v2` recompute and compare it. Thus changing a covered task or expected
result while holding an independently controlled `A` fixed is rejected, subject
to the hash's collision resistance and the operator actually controlling `A`.
The digest alone is not an approval or a signature.

Preparation selects every applicable accepted rule for its base target within
the supported source and context limits. If the required context exceeds its
limit, the operation fails instead of silently dropping a rule. The current
source graph is conservative and bounded; declared links to surrounding Host,
UI, data and tests are partial, not a complete project call graph.

Application checks the exact admitted candidate on Native and Wasm for every
frozen scenario prefix and its linked state rules, then reads back its durable
local result before checked Git staging. This establishes the reported finite
scenario result for the pinned source, tools and oracle. It does not establish
correctness for all possible inputs, the truth of a product rule, correctness
of surrounding application code, or permission to release.

The SDK self-handoff reads source-linked accepted decisions for native SDK work.
Its source pins establish byte identity, not that a saved task is still the
owner's current task or that a prose decision is true. The latest direct task
must be reconciled with the handoff. Native Rust/JavaScript still needs its own
tests and review.

## What has been observed

At public `main` commit `ecb37c5b01c076f3ed633465466673f1cc173617`, a
fresh local source build and `npm run demo:v2` accepted the intended counter
change, rejected a wrong result and a private linked-rule violation, read back
the receipt, and accepted an exact retry. Focused SDK self-use, project handoff
and operator-anchor tests passed 16/16 on macOS. This is one reproducible
functional check, not an estimate of agent productivity or token savings.

The published `v2.0.0` archive points to an earlier commit. For the stated
`main` commit, GitHub Actions run `50043009215` completed successfully on
Ubuntu; its macOS job was cancelled before steps ran. Do not use that run as a
two-platform release verdict.

## How to measure actual benefit

Use a fixed set of real tasks and an independent acceptance oracle that the
proposing agent cannot edit. Compare the same model, task, starting revision,
tool permissions and resource budget with and without ClickStack. Record at
least these outcomes for each attempt:

- `accepted`: the independent task and regression checks pass;
- `stack_pass`: ClickStack accepted the proposed change on its frozen profile;
- `rule_miss`: an accepted rule needed by the task was omitted or violated;
- `false_block`: a correct in-scope change was rejected;
- input/output tokens, elapsed time and tool calls through final acceptance.

For `n` attempts, report `success_rate = accepted / n`. Among proposals that
passed ClickStack, report
`regression_escape_rate = stack_pass_and_independent_fail / stack_pass`; this
ratio is undefined when `stack_pass = 0`. The resource metric is
`total_cost / accepted`, defined only when at least one task is accepted.
Also report the distribution of tokens and time per accepted task, not just
their mean. Run tasks across fresh sessions and changing project revisions so
the handoff and memory claims are exercised. Keep failed attempts in the
denominator. A measured reduction in context bytes alone is not a measured
reduction in model tokens or errors.

No comparative agent experiment or million-line capacity result is claimed by
the current demo. Add a new mechanism only after a real task identifies a gap
that the existing handoff, knowledge and verifier do not cover.

## CI resource boundary

Pull requests run a lightweight committed-diff and JavaScript syntax check.
That result is `STATIC_ONLY`: it runs no Rust compilation, Native/Wasm
qualification, demo or database. The existing full Linux/macOS source-build
job remains available through the manual GitHub Actions `workflow_dispatch`
event. Run it on the exact intended commit before a release, and retain both
platform results. Local development still needs the checks appropriate to its
change. A green static check never substitutes for full qualification.

Previously, a branch push with an open pull request triggered both `push` and
`pull_request`, each with a two-OS heavy matrix: `2 events × 2 jobs = 4`
automatically started heavy jobs per update. The new pull-request event starts
`0` heavy jobs; a deliberate manual full run starts `2`. This is a count of
scheduled heavy jobs, not a measured reduction in model tokens or wall time.
