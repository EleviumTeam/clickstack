# Operator task anchor for v2 edits

`prepare-v2` and `apply-v2` require the same operator-supplied SHA-256 anchor.
It covers a canonical, domain-separated record containing the project ID,
project root, knowledge revision, task text, scope, targets and complete scenario
profile. Changing an expected result, target or accepted source changes the
anchor. The task ID only names a private run directory and is not part of the
verification intent.

The operator can inspect the digest before handing work to an agent:

```bash
node bin/clickstack.mjs task-anchor-v2 PROJECT TASK_JSON
```

This command returns `DATA_ONLY_OPERATOR_MUST_APPROVE`. It does not approve the
task. The operator must compare the task to the intended outcome and retain the
approved digest in a record the proposing agent cannot write or replace. A fresh
`init-v2` response includes the starter task's digest for the reference example;
each later task needs its own operator approval. A writable file outside the
project is not a trusted anchor merely because its path is external.

The operator supplies that exact digest to both calls:

```bash
node bin/clickstack.mjs prepare-v2 PROJECT TASK_JSON OPERATOR_TASK_ANCHOR_SHA256
node bin/clickstack.mjs apply-v2 RUN_JSON RUN_RAW_SHA256 PROPOSAL_JSON OPERATOR_TASK_ANCHOR_SHA256
```

An absent anchor fails with `PA_OPERATOR_ANCHOR_REQUIRED`. A changed task or
supplied anchor fails with `PA_ORACLE_DRIFT`. A source change after preparation
fails the existing stale-source check. Preparation checks before
creating the private run; application checks before Native commit or Git staging.
The same anchor is required on an exact retry. Reapproval of a changed task is
an operator decision, not an automatic reprepare. An agent should report the
drift instead of generating a new digest.

New preparations use run schema 3. Existing schema-2 runs have no operator
anchor: they remain readable for historical audit. `apply-v2` permits such a
run only to reconcile a candidate already committed to its pinned local store;
it refuses to initiate a new legacy commit. Legacy reconciliation is explicitly
marked `UNANCHORED_LEGACY_RECONCILIATION` and does not imply approval.
History ingestion likewise accepts schema-2 runs only when their local candidate
was already committed. An old prepared run with no local commit needs a newly
approved task and schema-3 preparation before its first commit.

This is a separation of responsibility in the supported CLI workflow. The
operator must actually control the approved value. If an agent can edit both the
task and the purported approval, SHA-256 cannot identify which one the operator
intended. A direct Native test-only caller can still obtain a development receipt
for scenarios it supplies. `PROJECT_VERIFIED_CANDIDATE_COMMIT` means those
scenarios passed; it is not an operator signature or release authorization.
Applications must verify their own operator approval before trusting an agent's
result or publishing it. No language, receipt schema, durable retry or release
authority changes are made by this CLI guard.
