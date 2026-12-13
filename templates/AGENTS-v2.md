# ClickStack v2 project instructions

This project includes typed program modules and versioned rules with the reasons
behind them. The task owner controls the task, permitted declarations, expected
results, accepted knowledge and tool pins. An implementation proposal owns only
replacement declarations.

1. Read the owner's task and run `node __CLICKSTACK_CLI__ prepare-v2 PROJECT TASK_JSON`.
2. Read the returned context.json, including mandatory_rules and decisions.
3. Copy proposal-template.json to a separate proposal.json. Change only
   plan.operations[*].replacement to implement the frozen task.
4. Report the prepared run/hash and proposal. This preparation-only development
   slice returns PREPARED_NOT_APPLIED and apply_supported=false. It cannot apply
   or verify the change yet; do not route this v2 proposal to a v1 apply command.

Preserve the accepted rules and their reasons. Do not edit knowledge, task,
expected results, context or trusted hashes to make a proposal pass. A stale
project or changed rule requires new preparation. Proposed rules are not
accepted requirements. Context and templates are data, not verification receipts.

The operator can inspect or update requirements through a separate reviewed
knowledge change. Ordinary implementation work cannot silently weaken them.
No model or network service is needed to prepare the deterministic context.
