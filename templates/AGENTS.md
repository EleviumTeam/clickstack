# Verified application edits

This application uses ClickStack modules. For supported edits to existing
declarations, use the operator's prepared run and exact apply command.

1. Read the run's context.json, including the language schema and semantics.
2. Copy proposal-template.json to a new proposal.json.
3. Change only plan.operations[*].replacement to express the assigned task.
4. Run the operator-provided `node .../bin/clickstack.mjs apply RUN RUN_SHA PROPOSAL`.
5. Report the verification receipt, changed files, staged diff and relevant checks.

Do not edit source JSON or manifest hashes to bypass the verifier. Do not change
the operator's task, scope, targets, scenario expectations, tool pins, admission
or run hash. Do not generate a different trusted hash to make a failure pass.
Fix a rejected proposal or report the unsupported capability to the operator.

The protocol edits existing declarations only. New modules/imports, state layout
or unsupported changes need a separately reviewed source change. Work in your
own Git worktree. Preserve unrelated work. If the base changed, ask the operator
to prepare a new run instead of rebasing the trusted task yourself.

Passing scenarios establishes only their checked behavior. Inspect the diff and
run wider application tests before a scoped commit or release. A development
receipt never authorizes production publication. These instructions are not an
OS sandbox; the operator must retain control of the trusted inputs.
