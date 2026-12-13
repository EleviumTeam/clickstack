# ClickStack v2 project instructions

This project includes typed program modules and versioned rules with the reasons
behind them. The task owner controls the task, permitted declarations, expected
results, accepted knowledge and tool pins. An implementation proposal owns only
replacement declarations.

1. Read the owner's task and run `node __CLICKSTACK_CLI__ prepare-v2 PROJECT TASK_JSON`.
2. Read the returned context.json, including mandatory_rules and decisions.
3. Copy proposal-template.json to a separate proposal.json. Change only
   plan.operations[*].replacement to implement the frozen task.
4. Run `node __CLICKSTACK_CLI__ apply-v2 RUN_JSON RUN_SHA256 PROPOSAL_JSON`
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
