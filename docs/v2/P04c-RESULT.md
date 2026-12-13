# Durable project-store implementation evidence

This packet adds the local Rust project-store API. The public CLI still prepares
and qualifies projects; applying source and staging Git remains the next packet.
No database, model call, other application edit or public release is part of this result.

## Executed user scenario

An explicitly source-built Native/Wasm qualification changes a private counter
increment to two while retaining its admitted invariant. Its opaque result is
committed to a repository opened before qualification. Readback reproduces the
exact canonical candidate and unchanged knowledge. The stored audit equals the
actual qualification audit. Recreating the same preparation and retrying returns
the identical operation/receipt with replay=true.

The same integration checks a foreign task is refused; two independently
qualified candidates racing against one base have exactly one winner; simultaneous
identical calls have one commit and one replay; a missing receipt for a current
candidate refuses; and changing a test-owned runner after qualification refuses
before persistence. Configured tool files are never modified by these tests.

## Boundary correction from independent review

The first code candidate allowed an actual admitted profile of depth64 to qualify
and commit, but recorded receipt readback rejected its extra wrapper depth66.
The exact actual Native/Wasm qualification/save/read regression failed at recorded
read before the fix. Project receipts now use the same finite JSON-parser budget
for validation before persistence, classification and readback. Source/admission
depth64 and legacy bounds are unchanged. The actual depth64 admission now passes
qualification, save/readback and exact retry; unreadable audit depth is rejected
before publication. This is a fixed correctness defect, not a new proof claim.

## Storage and compatibility evidence

- V2 root/receipt golden identities agree with the independent precode model.
- All twelve reconciliation rows run through the existing shared CAS. These
  storage-only cases use synthetic audit fixtures and claim no execution proof.
- Fault-injected receipt durability cannot advance the root. Post-rename state
  sync either reconciles the exact receipt or reports COMMIT_OUTCOME_UNKNOWN;
  exact retry resolves a visible candidate without inventing a second operation.
- Project receipts have an isolated larger byte bound; legacy receipts retain
  16 KiB. Closed evidence, selected-ID order and semantic-coverage fields are
  checked on recorded reads/classification, without reconstructing a token.
- Initial admission explicitly remains data-only, including a false initial rule.
- Wrong project, foreign valid object, corrupt immutable object, legacy root,
  symlink namespaces, FIFO root/lock and renamed parent paths are exercised.
- Actual structural and v1 module writes cannot downgrade a v2 project root.
  Legacy graph/module goldens and the original source-built quickstart pass.

After the depth fix: the strengthened actual source-built integration PASS
(positive plus deeply nested negative input, save/read, retry/races); all five
focused project-storage tests PASS, including unreadable-depth rejection.

## Root verification commands before the depth followup

- `npm run setup`: PASS, source-built Native and Wasm.
- `npm test`: 18/18 PASS.
- `CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked -p click-core --features module-authoring-qualification --lib`: 106 PASS, three explicit integration profiles ignored by default.
- Same cargo flags with `--doc`: 10 compile-fail checks PASS.
- `CLICKSTACK_REAL_TOOLCHAIN="$PWD/.clickstack/toolchain.json"` and the lib command
  with `-- --ignored`: all three real toolchain profiles PASS.
- Scoped diff check: PASS.

Native SHA-256: `9042b10f4685adbbfc4f9f3fc4d960e75a6251377742f24b8c954e797a5a2456`.
Wasm SHA-256: `ca78c2e614424d585bcabb9bb301739b2b5def587d9b231985114efa16fcc2a2`.

These are finite scenario and storage/fault checks, not a proof of arbitrary
programs, large-project capacity or measured improvement in agent performance.
Independent exact-commit code review remains a separate acceptance gate.
