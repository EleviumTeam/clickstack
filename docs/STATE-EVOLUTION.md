# Checked logical-state evolution

An AI can inspect an interface change and convert saved logical state for two
explicit profiles. Source acceptance still uses frozen preparation and actual
Native/Wasm checks. These commands do not update a project, Git, a database or
a live session.

```bash
node bin/clickstack.mjs evolution-analyze-v2 old-project new-project
node bin/clickstack.mjs state-snapshot-v2 old-project state.json STATE_RAW_SHA256
node bin/clickstack.mjs state-migrate-v2 old-project new-project plan.json PLAN_RAW_SHA256 snapshot.json SNAPSHOT_RAW_SHA256
```

Each command prints an envelope with `result`, the actual host hash and successful
source/input rechecks. Save the **inner result**, encoded as canonical JSON plus
one newline, as the snapshot input. Hash the exact file bytes for the next command
(for example with `shasum -a 256 snapshot.json`). Ordinary `JSON.stringify` does
not guarantee canonical key order; the SDK exports `canonical` and `sha` from
`scripts/common.mjs`. Knowledge files keep their existing no-newline convention.
Examples and closed wire schemas are under `docs/v2/state-evolution*` and
`docs/v2/logical-state*`.

The operator supplies a plan with the two source roots, two state-schema hashes
and complete interface-delta hash returned by analysis. The domain is
`clickstack.logical-state-evolution-plan`, schema version 1, with the project ID
and an explicit operation:

- `{"kind":"same_declared_interface"}` preserves the logical state when all
  declared interfaces, state schema and knowledge are unchanged. Transaction
  steps can change. Behavioral compatibility is **not proven**.
- `{"kind":"add_private_scalar_field","field":"paused","type":"Bool","default":false,"visibility":"PRIVATE"}`
  adds one fresh field using an existing boolean or bounded unsigned type. The
  candidate must equal the exact state/type/initial/private-policy/import patch.
  Other edits and extension of a shared public state record are refused.

Both old and new states must satisfy real program types, byte/projection limits
and **all accepted project rules**. Removal, rename, narrowing/widening, arbitrary
scripts, implicit repair and rule changes have no supported migration profile.
Truncated, malformed, stale or self-consistently rehashed invalid snapshots fail.
Complete output is returned or the command fails; no successful truncation.

The result proves `TYPED_LOGICAL_STATE_CONVERSION_ONLY`. It explicitly reports
`source_applied=false` and `runtime_checkpoint_restored=false`. A fresh temporary
Session validates values; runtime sequence counters, deduplication receipts,
event queues, deadlines and workers are not included. Applications own durable
checkpoint transactions, rollout, rollback and live session restoration. Source
qualification/application and future-command resource tests remain required.
