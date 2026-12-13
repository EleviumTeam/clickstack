# Reproducible ClickStack2 release candidate

## User outcome

A person downloads the English standalone repository, installs its pinned
dependencies, builds the native/Wasm tools, runs the v2 reference workflow and
hands an agent a generated AGENTS.md plus exact frozen task/context/template.
Optional PostgreSQL/pgvector memory and existing Ollama are configured explicitly.
The SDK deploys no service and installs/downloads no model. Ordinary verification
and npm tests do not call a model or team database.

## Bounded implementation scope

- Update README, quickstart/workflow navigation, changelog and CLI banner to the
  supported2.0 features. Keep English copy positive and precise: AI is the primary
  programmer; explicit rules/reasons/dependencies survive sessions and team growth.
  Demonstrated features are module editing, graph/views, frozen complete knowledge,
  actual guarded Native/Wasm qualification, durable receipts/Git retry, scoped
  PostgreSQL/pgvector memory/audit, explicit pinned Ollama search, checked logical
  state conversion and serialized multi-worktree acceptance.
- Add a real v2 reference demo reusing initProject/prepareProject/applyProject and
  their pinned checks. It changes+1 to+2, rejects a bad proposal and a hidden linked
  rule violation, accepts/stages/retries the good proposal and verifies durable
  receipt/readback/unchanged rules. Use a public synthetic fixture; no model call.
  Do not relabel the old v1 demo as v2. Reuse accepted team/private-rule helpers
  only as test evidence, not as production execution or receipt authority.
- Set Node/Cargo package versions to2.0.0, update only corresponding lockfile root
  package entries, and keep dependency versions/integrities/language profiles and
  old wire formats unchanged. This is GitHub source distribution, not npm or
  crates.io registry publication. No binary service deployment.
- Extend existing pinned GitHub Actions macOS/Linux source-build jobs with actual
  explicit Rust continuation/guard profiles. Keep normal npm tests model/DB-free.
  On Linux add a separate disposable real PG19/pgvector test step using the already
  pinned official multiarch image. Run combined --retrieval --audit against that
  one dedicated test container; never call the private Ollama endpoint in CI.
  Reuse existing checkout/setup actions, runtime pins and bounds. No new runner,
  host credentials, deployment or CI write permissions.

Allowed source paths: bin/clickstack.mjs, tools/project-authoring/demo.mjs, focused
v2 demo test, package manifests/locks, existing workflow, public English docs and
release evidence. No core meaning, parser/effect rules, DB schema/provider change,
new dependency, background process, infrastructure or other application edits.

## Evidence before final tag

1. Source-contract review and exact code/logic/security review of this bounded
   packaging/demo/CI change after accepted P10/P11.
2. Clean Git source archive in a task-owned temporary folder with no SDK .git,
   target or .clickstack data. Install node dependencies from the pinned lock
   into an initially absent node_modules. Build from the exported public source,
   run full offline tests and real v2 demo. Shared compiler/package caches may be
   reused and must be disclosed; no cold-cache claim. On this disk-constrained
   workstation a task-owned target cache symlink is allowed after confirming it
   points only to this delivery worktree's generated artifacts. No unrelated
   cleanup. Remove only the new profile's own temporary output after readback.
3. Current dedicated PG19/pgvector combined retrieval/audit acceptance, preserving
   previously proven actual existing-server Ollama synthetic integration. No new
   live provider call is necessary when its adapter/model contract is unchanged.
4. macOS and Linux fresh-checkout GitHub CI for the exact release candidate source.
   Code acceptance and final cross-platform runtime evidence are distinct. After
   independent code acceptance, an exact candidate source branch may be pushed
   solely for CI validation; it is not the final2.0 tag/release. Do not publish a
   final tag or say2.0 is released until both OS jobs and DB profile pass. No
   automatic production deployment is part of this repository's CI.
5. Final public-source/diff scrub: no secrets/private endpoints/customer material,
   no other application's code/story or local absolute paths in documentation.
   Preserve licensed attribution/author identity. Archive includes the user docs,
   starter AGENTS.md, examples and supported profiles. Engineering records retain
   historical source baselines rather than pretending old commits were2.0.

## Release claim boundary

Release2.0 is an AI-first project-continuity foundation with executable bounded
acceptance. It does not establish five-million-line capacity, universal correctness,
incremental proof reuse, live checkpoint restore, automatic semantic merges or
comparative model benchmark superiority. State finite proof levels and current
source bounds in the linked technical scope; retain the MIT license. Documentation
or a green health check cannot substitute for the requested functional proof.

R20 owns final remote/branch synchronization, exact reviewed source push, CI wait,
tag/release notes/source archive checksums, public readback and final URL. Reuse
the existing EleviumTeam/clickstack repository and release path; never force-push
or silently overwrite newer main. Publication is already owner-authorized, so
complete it once its checks pass without another permission ceremony.
