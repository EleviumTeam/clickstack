# Checked logical-state data evolution

Implemented source-derived declared-interface comparison, state-schema identity,
strict snapshots and an opaque ProjectEvolution stage. The two supported profiles
are same_declared_interface and exact add_private_scalar_field. CLI commands and
operator instructions are documented in docs/STATE-EVOLUTION.md.

## Verified behavior

- An old state produced by an actual command matches the independent fixture.
  Both conversion profiles preserve all old fields for five accepted states.
- All accepted rules are evaluated on both typed states. False rules, wrong or
  missing/extra fields, incompatible old values and self-consistently rehashed
  invalid snapshots cannot produce a result.
- Exact roots, schema/delta/plan/snapshot identities bind the transformation.
  Narrowing, unrelated body/policy/knowledge edits and shared public state record
  extension are rejected. Nonlocal scalar providers resolve through the existing
  graph; only required imports are added by the expected patch.
- Oversized complete interface deltas fail without partial success. Canonical,
  regular-file, raw-pin and partial-input checks remain explicit.
- Actual post-host candidate/input drift returns no result and preserves the
  external write. Data commands do not create Git/store state or edit input files.
- Source-built Native/Wasm continuations agree for both recorded converted
  fixtures. These tests initialize a test program copy from the checked values;
  they do not restore runtime queues, counters or deduplication receipts.

## Checks

- Fresh public-source setup: PASS. Existing Wasm-only dead-code warning unchanged.
- Focused Rust: 7 PASS; explicit finite Native/Wasm profile: 1 PASS.
- Full Rust library: 121 PASS, 4 explicit profiles ignored by default.
- All explicit source-built profiles: 4/4 PASS.
- Opaque-stage compile-fail documentation: 11/11 PASS.
- Actual evolution CLI groups: 5/5 PASS; full offline npm test: 53/53 PASS.
- Existing P08 native/CLI views remain unchanged: 7 Rust and 5 CLI groups PASS.
- Scoped rustfmt, Node syntax and diff checks: PASS.

Native SHA256: 9a2f5719a10ef23d9e82bd85c06af165f2d82c1768ec846beb67ecdbd2183d5a.
Wasm SHA256 unchanged: ca78c2e614424d585bcabb9bb301739b2b5def587d9b231985114efa16fcc2a2.

All result authority is STATE_DATA_MIGRATION_ONLY. Candidate qualification, source
application, application checkpoint persistence, live session restoration and
release remain separate. Existing action/request caps, wires, receipts, runtime
meaning and global source limits are unchanged; only the three explicit read-only
evolution actions allow the bounded11MiB wrapper. No network/DB/provider was used.
Independent exact-commit code/logic/security review is required before acceptance.
