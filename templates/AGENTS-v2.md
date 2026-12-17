# ClickStack v2 project instructions

This project includes typed program modules and versioned rules with the reasons
behind them. The task owner controls the task, permitted declarations, expected
results, accepted knowledge and tool pins. An implementation proposal owns only
replacement declarations.

1. Read the owner's task and run `node __CLICKSTACK_CLI__ prepare-v2 PROJECT TASK_JSON OPERATOR_TASK_ANCHOR_SHA256` using the anchor supplied by the owner from outside this worktree. Never derive or replace that value yourself.
2. Read the returned context.json, including mandatory_rules and decisions.
   For a compact fresh view of one target, run `node __CLICKSTACK_CLI__ handoff-v2 PROJECT NODE_ID RUN_JSON RUN_RAW_SHA256`. It reports source/Git matching for supplied run data and any declared surrounding-code links; it does not verify the task, toolchain or tests.
3. Copy proposal-template.json to a separate proposal.json. Change only
   plan.operations[*].replacement to implement the frozen task.
4. Run `node __CLICKSTACK_CLI__ apply-v2 RUN_JSON RUN_SHA256 PROPOSAL_JSON OPERATOR_TASK_ANCHOR_SHA256`
   with the exact returned run and raw hash. Every call reconstructs and actually
   checks the candidate on Native/Wasm, including all applicable frozen rules.
5. Inspect the returned result and staged diff. APPLIED or ALREADY_APPLIED with
   staging_status=STAGED means the checked source is staged in Git. Review it and
   make the task's intentional Git commit. Push/release require their own scope.

A stopped Git step can follow a durable local commit. Retry the identical command;
never reset mixed source, rewrite accepted knowledge or trust an exported PASS
file to skip verification. Changed HEAD/branch, source, index, rules or tool pins
require new preparation or explicit recovery. Use the v2 apply command for this
project; a v1 receipt does not verify its rules.

Preserve the accepted rules and their reasons. Do not edit knowledge, task,
expected results, context or trusted hashes to make a proposal pass. A stale
project or changed rule requires new preparation. Proposed rules are not
accepted requirements. Context and templates are data, not verification receipts.

The operator can inspect or update requirements through a separate reviewed
knowledge change. Ordinary implementation work cannot silently weaken them.
No model or network service is needed to prepare the deterministic context.

For focused exploration, use `node __CLICKSTACK_CLI__ view-v2 PROJECT NODE_ID VIEW_KIND EXPECTED_PROJECT_ROOT`.
View kinds are interface, body, consumers, effects and knowledge. Take the expected
root from the prepared run when inspecting that task. The interface view explicitly
omits transaction steps; the knowledge view preserves all applicable base-target
rules and reasons. Views are freshly derived data. They do not replace the frozen
prepared context, candidate rule checks or actual apply-v2 verification, and a
saved view must never be treated as current edit authority.

When a task changes declared interfaces or saved state, inspect both revisions
with `evolution-analyze-v2`. The separate snapshot/migration commands support only
unchanged declared interfaces or one exact private scalar-field addition. Read
the SDK's docs/STATE-EVOLUTION.md. Unsupported changes need an explicit application
migration design; do not relabel them compatible. A logical-state conversion is
data only and never replaces apply-v2 checks or restores a running session.
