# Isolated immutable team-memory implementation evidence

The optional memory CLI now stores and fetches exact typed project revisions,
including knowledge and reasons, using authenticated PostgreSQL project scopes.
It preserves the local editing workflow and performs no network work during
ordinary preparation, qualification, application or offline tests.

## Real database profile

The explicit disposable profile ran PostgreSQL19.0 (190000), pgvector1.0.0,
linux/arm64. The loaded image matches the pinned official platform manifest
sha256:7bf7f2ab25798b54990a32f6cce30b1327cad7b7eade4bc7354bbcbab19999cd.
The parent multi-platform reference is recorded in P05-DEPENDENCIES.json.
Its own loopback-only, resource-bounded container was stopped after testing.
No shared database, infrastructure or model was changed.

The initial20 profile groups passed; the reviewed correction adds five real
privilege-regression groups, for25 passing groups:

- Transactional migration and exact checksum retry; complete source/knowledge
  roundtrip and exact immutable retry.
- Separate authenticated scoped writers, read-only member and outsider; actual
  SQL foreign-project read/insert denial and read-only write denial.
- GUC/SET ROLE/row_security=off, mutation/DDL/self-grant negatives; privileged
  superuser, REPLICATION and all forbidden role memberships refused by the
  adapter, including inherited non-settable, indirect ADMIN-only and owner
  memberships. Fresh migration and existing-group drift use the same policy.
- SQL byte/hash/metadata authority and NULL constraints; own-namespace poison
  refused by native project validation before checked data export.
- Actual embedded-NUL/unicode source/reason roundtrip. JSONB contains metadata
  only; complete canonical source, knowledge and records remain BYTEA.
- Existing safe-integer source bounds preserved, with unsupported wide numbers
  rejected before SQL; original source bytes are never regenerated on fetch.
- Derived-row poison rejection, filling only missing source-derived rows, and
  a single-statement count/byte guard bounding poisoned data before transfer.
- Concurrent exact retry over two actual connections; actual trigger-injected
  transaction failure leaves no source or derived rows committed.
- An explicitly injected lost acknowledgement after actual COMMIT remains
  OUTCOME_UNKNOWN; a fresh exact read/retry reconciles the complete data.
- RLS/function definition drift detection; exclusive mode0600 CLI data export.
- Actual pgvector type/distance readiness using synthetic vectors. This is not
  evidence of an embedding-model integration.
- Actual certificate-validated TLS read; untrusted certificate and trusted
  certificate with wrong hostname both refused.

The adapter requests synchronous commits and checks server fsync/full-page-write
settings. Native meaning/project/root checks happen before store and after fetch;
serialized metadata grants SOURCE_DATA_ONLY, never qualification or release.

## Verification

- Fresh `npm run setup`: PASS.
- `npm test`: 34/34 PASS, including five offline memory/native-boundary groups.
- An initial combined local check saw one existing fixture's30-second outer
  timeout; its focused repeat and the complete unmodified suite subsequently
  passed. No timeout or resource limits were loosened.
- Native lib tests: 107 PASS; three source-built profiles ignored by default.
- Opaque-stage compile-fail tests: 10 PASS.
- Explicit actual source-built profiles: all three PASS.
- `npm run test:memory` with the cached pinned image: all25 groups PASS after the privileged-membership correction.
- Node syntax, dependency version/integrity and scoped diff checks: PASS.

Native SHA-256: `89f83f7601c801fc16b33db0ce26531c20a54a47b730ddb80ac3523cab9ef556`.
Wasm SHA-256: `ca78c2e614424d585bcabb9bb301739b2b5def587d9b231985114efa16fcc2a2`.

Independent exact-commit security/code review accepted the corrected
2db66f9bd0d1c1986d8a41931c0bf600d4cc721d with zero P0/P1/P2 findings. Ollama/retrieval,
verified-audit ingestion, global accepted-root convergence, Linux profile execution
and final public release remain separate. No large-project or agent-performance
benchmark claim follows from these functional checks.

The first exact implementation review rejected cc81aae for one P2 privilege
guard gap (REPLICATION and INHERIT=true/SET=false predefined membership). The
correction checks complete MEMBER reachability and replication attributes in
both application and migration guards. Its actual DB regression tests include
pre-migration rejection without a partial schema and post-migration drift.
The successor exact-commit review accepted the correction and independently
repeated all25 actual DB groups and five offline groups.
