# Reproducible version2 source candidate

The public packaging now has a real v2 demo, English project-continuity quickstart,
version2.0.0 Node/Cargo manifests, dependency notices and source-build CI additions.
Old commands/demo, dependency versions/integrities and language/wire meaning remain.

## Actual local acceptance

- Exported clean Git source archive of0fcb82889ba93874badb566baf8afdaf46e8b08d.
  The SDK initially had no .git, target, .clickstack or node_modules. Installed
  all14pinned Node packages into the fresh tree and built from its public source.
- Reused only this delivery's compiler target cache through an explicit symlink;
  package download caches were reused. This is not a cold-cache build claim.
  The initial offline install lacked xtend4.0.2, so the documented public npm
  install fetched missing packages. The final fresh install also passed offline.
- Full fresh npm test:55/55PASS, no skips (80.69s). Real fresh v2 demo:PASS(8.34s).
  Both actual behavior rejection and a hidden private-state rule violation are
  demonstrated, followed by checked staging, durable readback and exact retry.
- First unbounded-worker archive run:54/55; one existing outer30s CLI test timeout.
  The same isolated case passed4.16s. Bounding npm test workers to2 retained every
  test and all verifier/host limits; the complete fresh re-run passed. No actual
  acceptance check or product timeout was relaxed.
- Version2 Rust library:122PASS/4explicit profiles ignored by default; all4actual
  profiles PASS; opaque-stage compile-fail tests11/11PASS.
- Combined actual dedicated PostgreSQL19.0/pgvector1.0.0 profile:64checksPASS,
  including source, retrieval, audit, authenticated scope, concurrency, failures,
  lost acknowledgements and validated TLS. Own temporary container was stopped.
- Existing-server Ollama synthetic roundtrip remains the accepted P06 evidence;
  its unchanged adapter/model contract required no new model download/provider
  call for this packaging change. It is not invoked by ordinary tests or CI.
- YAML/action pins/read-only CI permissions, documentation links, exact version-
  only lockfile changes, Node syntax, diff and private-data scrub:PASS.

Local ARM64 runtimeSHA256:5155643e3cdd73c66a3f9214be01d48460cb71b0d1fc96b25a8117d30b61ed89.
WasmSHA256:15166e1c806cb2bea3f3d1e30329ac450add494d21d82f933d21a663c89ffbc5.
Fresh source builds reproduced these exact local hashes; all root tool pins
still match. Existing Wasm-only dead-code warning is unchanged.

## Remaining release gate

Independent exact-candidate code/security/CI review accepted
3ef973fb9878d1ec251013bbac5c80f604f0c30f with zero P0/P1/P2 findings,
independently repeating the new demo/legacy groups and verifying byte-identical
fresh archive source, durable evidence,55tests and source pins.
Both Linux/macOS exact-source GitHub CI jobs and Linux combined DB step must pass
before the final2.0 tag/release. Candidate source push is only CI validation.
No final tag, service deployment or other application mutation has happened.
R20's final remote status/artifact/CI evidence will live in the public GitHub
release and its checksum/proof assets, avoiding self-referential commit hashes.
Current source bounds/finite proof levels, data-only migration, whole-candidate
composition and deferred incremental/behavioral-proof/benchmark claims remain
explicit. The public distribution is standalone SDK source under MIT.
