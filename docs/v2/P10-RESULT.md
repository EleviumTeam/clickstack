# Checked team worktree convergence

The public source-built functional profile passed using two disposable executor
Git worktrees and one integration worktree. No core, host, adapter, wire, receipt
or commit algorithm changed. Run npm run test:team after setup.

Verified outcomes:
- Two separate local candidates start at one source root and qualify on actual
  Native/Wasm. Each recognizes an exact retry with the same durable receipt.
- Integration imports replacement declarations only into owner-owned templates.
  A is actually checked, staged, exactly retried and committed source-only.
- The old integration B run refuses changed HEAD before any local effect. Its
  private store root and source/index/HEAD remain identical. Rebinding an executor
  run to integration under its old raw digest also fails.
- Fresh B preparation binds A's actual accepted source. A combined3-scenario
  profile checks advance+finish and twice-advance+finish, plus too-early failure.
  The resulting source retains both edits, exact knowledge and accepted reason.
- Unrelated dirty notes and staged sentinel work survive application and scoped
  source commits. Four positive exact retries retain their original receipts.
- A separate upfront private-value/constant-public0 fixture isolates a conflict
  between different modules: individually accepted+3 and close+2 combine to5.
  Original oracles pass; actual linked value<=4 guard rejects the combined change.
  A saved claimed PASS is ignored. No source/index/HEAD/store root is advanced.

Checks: finite precode model PASS; actual offline CLI worktree test PASS (26s);
Node syntax and diff check PASS. Existing source-built tools/fixtures were reused;
no Rust rebuild, provider, DB, server, download or background service was needed.
The independent source review rejected the first public-oracle conflict fixture;
its corrected private fixture was accepted before implementation.

These are explicit reference executor lanes, not a model benchmark. Acceptance
is serialized and requires fresh whole-candidate qualification; no autonomous
coordinator, global parallel CAS or automatic semantic conflict resolution is
claimed. Independent exact-commit code/logic review remains required.

Independent exact-commit code/logic review accepted e221a22fed8631160a276be076aa0546b7c324ca with zeroP0/P1/P2 findings, repeating the real profile in24.3s.
