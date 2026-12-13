# Freshly derived on-demand project views

Agents can now request interface, body, consumers, effects or complete applicable
knowledge for one supported graph node with view-v2. Each actual native result
binds full source/knowledge/graph/analyzer/viewer identity; Node additionally
returns the exact host hash after rechecking the real source snapshot.

## Demonstrated behavior

- Exact supported declarations/state/policy bodies are returned. Transaction
  interface steps are explicitly omitted; other declared interfaces are complete.
- Direct static relationships and conservative consumer impact retain graph
  semantics. State cycles terminate. Event producers, deadline handlers and
  source-looking literal payloads remain correctly distinguished. Deadline
  dispatch uses its actual deadline edge, excluding reverse interference edges.
- Knowledge preserves all applicable project/predicate/linked-rule obligations
  and accepted reasons. A successful response never silently drops them.
- Changes to body, type, imports, policy or knowledge invalidate full-root view
  identity even when the displayed interface data looks the same. No cache is
  installed; every call recomputes from the verified complete supported source.
- Actual source changes after the native response, wrong expected roots/host pins,
  unknown target/kind and symlink source members refuse successful output.
  The external source change is preserved; no project/index/HEAD/store is written.
- A valid source with2000 additional types produces an explicit consumer-view
  budget error. A valid large mandatory knowledge set also fails explicitly.
  Neither case returns a partial/truncated successful view.

## Verification

- Fresh source build/setup after the dispatch fix:PASS.
- Focused Rust view tests:7/7PASS, including all graph node families and budgets.
- Real native/API/CLI view groups:5/5PASS, including actual post-host source drift.
- Full offline `npm test`:48/48PASS, including existing application, recording,
  frozen-context, actual Native/Wasm qualification and new view checks.
- Rust lib:114PASS/3explicit profiles ignored by default.
- Explicit source-built real profiles:3/3PASS with CLICKSTACK_REAL_TOOLCHAIN
  pointing to the setup-generated project toolchain config.
- Opaque-stage compile-fail docs:10/10PASS.
- Reference design model5views/8negatives/7identity inputs and registry111pinsPASS.
- Node syntax, scoped formatting and diff checks:PASS.

Native SHA256:15a65b5aca0fde59d4accdfff4d2163effba3c4b8ba833007cd407efeba129c6.
Wasm SHA256 remains ca78c2e614424d585bcabb9bb301739b2b5def587d9b231985114efa16fcc2a2.
The existing Wasm-only dead-code warning is unchanged. No runtime/Wasm meaning,
source limits, mandatory selection, DB/model settings or acceptance wires changed.

The five views are DATA_VIEW_ONLY; BASE_SOURCE_TARGET_ONLY knowledge is not the
candidate obligation union. Actual edits still use frozen preparation and actual
verification/application. RECOMPUTE is coarse invalidation, not incremental
semantic reuse or lazy loading. No million-line or performance benchmark claim.

Independent code/logic review accepted exact2a47ed565316b2f65f4c1e4e64a2e8e470d4470e
with zero P0/P1/P2 findings, repeating all seven Rust and five actual CLI groups. Evolution,
combined-current-root convergence, supported compositional verification,
fresh cross-platform acceptance and public2.0 release remain separate packets.
