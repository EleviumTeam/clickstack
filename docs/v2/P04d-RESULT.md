# Checked project application and Git retry evidence

Before this packet, actual `prepare-v2` returned apply_supported=false and an
actual `apply-v2` attempt exited nonzero with unknown command, leaving no staged
source diff. The new flow prepares applicable knowledge, executes Native/Wasm
qualification, durably commits/reads back its exact project, and stages the
checked module and manifest changes. Repeating the same command returns
ALREADY_APPLIED and the identical operation/receipt.

## Executed application and failure cases

The synthetic reference uses a private counter field that its product projection
cannot reveal. A valid increment to two passes the frozen scenario and linked
rule, is saved with unchanged knowledge, and stages only its changed module and
manifest. Existing dirty notes and a separately staged user file are preserved;
the Git HEAD is unchanged. The durable receipt hashes and staged bytes read back.

A hidden increment to five is rejected by the linked rule. An exported fake PASS
file cannot skip qualification. Source, accepted root and index remain unchanged.
Changed run/raw hash, wrapper store path, source, source inode, index mode,
HEAD/branch, preparation/knowledge proposal pins, host pin and symlink inputs
refuse before a new local commit. Native wrapper/version/project/tool and source
pins are separately exercised against the actual host.

Failure tests distinguish real effects:

- A test-owned Git index lock causes a real Git failure after the actual durable
  local commit. Complete readback establishes an intact base, so the result is
  LOCAL_COMMITTED_GIT_PENDING. Removing that lock and retrying the same proposal
  finishes application with its original receipt.
- An injected lost Git response follows an actual successful staged patch. The
  response remains GIT_OUTCOME_UNKNOWN; retry inspects the actual candidate and
  index and returns ALREADY_APPLIED without another source edit.
- A test-owned host wrapper injects an ambiguous I/O acknowledgement after an
  actual native commit. It stays LOCAL_OUTCOME_UNKNOWN; no Git application occurs
  until an exact verified retry reconciles the receipt. This is explicit fault
  injection, not a claim that the real filesystem failed during this run.
- A post-host knowledge change is preserved and staging is refused. A conflicting
  audit export after staging reports STAGED_AUDIT_PENDING, with its local receipt;
  it does not pretend the source change was rolled back.
- Missing/corrupt receipts for the current candidate prevent replay and preserve
  source/index. A restored test receipt permits exact replay.
- The admitted depth64 negative-input scenario passes through the depth65 wrapper,
  actual qualification and receipt readback/retry without changing source limits.

Preparation rechecks source/index/Git immediately after its read-only host call
and again after initial local admission. Schema2 run/preparation wires stay
unchanged; only the separate store wrapper introduces its explicit wire version.
Generated project agent instructions now lead through actual apply-v2 and review
of the staged diff. Saved audit files remain data, never verification tokens.

## Verification

- Fresh `npm run setup`: PASS.
- `npm test`: 29/29 PASS, including 11 actual project-application/fault groups.
- `CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked -p click-core --features module-authoring-qualification --lib`: 107 PASS, three explicit source-built integrations ignored by default.
- Same cargo flags with `--doc`: 10 compile-fail checks PASS.
- Lib tests with `CLICKSTACK_REAL_TOOLCHAIN="$PWD/.clickstack/toolchain.json"`
  and `-- --ignored`: all three actual source-built profiles PASS.
- Node syntax checks and scoped diff check: PASS.

Native SHA-256: `e95dbea853213e37e943564102004ce1b2842ae304434f6d7e0bc3733fcc927e`.
Wasm SHA-256: `ca78c2e614424d585bcabb9bb301739b2b5def587d9b231985114efa16fcc2a2`.

This is local one-writer-per-worktree application and finite-scenario evidence.
It does not establish shared-current-root team convergence, database/retrieval
integration, large-project capacity or measured agent benchmark improvement.
Independent exact-commit code review and the final public release remain separate.
