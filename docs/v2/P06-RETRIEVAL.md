# Explicit advisory retrieval with existing Ollama

## Outcome and authority

An agent can explicitly index the accepted decisions/rules of one checked stored
project revision and search that exact revision by meaning. Source/knowledge
bytes and mandatory deterministic preparation remain authoritative. Retrieval
returns ADVISORY_ONLY, release_authorized=false, mandatory_context_modified=false.
It cannot qualify/apply changes, replace preparation, remove obligations, accept
proposed decisions, select an implicit latest root, or silently truncate input.
No ordinary preparation/test/qualification/apply command contacts a provider.

Code baseline: accepted P05 2db66f9bd0d1c1986d8a41931c0bf600d4cc721d.
Existing server metadata was checked separately: Ollama0.32.15, installed
bge-m3:latest, digest7907646426070047a77226ac3e684fbbe8410524f7b4a74d02837e43f2146bab.
This metadata observation is not an embedding integration proof. The public
package contains no private address, SSH identity or credentials.

## Explicit provider configuration

Require CLICKSTACK_OLLAMA_URL, CLICKSTACK_OLLAMA_MODEL and
CLICKSTACK_OLLAMA_MODEL_DIGEST; no implicit defaults, cloud fallback or pull.
Digest is64 lowercase hexadecimal; model ASCII [A-Za-z0-9._:/-],1..192B.
The supported vector profile is exactly1024 dimensions and encoder version1.
URL is an origin (optional final slash), no credentials/query/fragment/path;
HTTPS uses the platform's normal certificate validation. HTTP is allowed for
literal loopback (127/8, ::1) or localhost. HTTP to a literal RFC1918 IPv4
requires CLICKSTACK_OLLAMA_ALLOW_PRIVATE_HTTP=1 and an existing protected route.
Reject other plaintext hosts. No redirects, ambient proxy configuration, shell
execution, model management, credential logging or caller-supplied request paths.
The configured endpoint is trusted to receive the explicitly indexed source
records and query. This feature is not an untrusted-endpoint fetch service.

Only GET /api/version, GET /api/tags and POST /api/embed are permitted. Metadata
is checked before and after each embedding batch: exact installed name and
digest, no duplicate match. A changed/missing model fails; never download it.
Use truncate:false, keep_alive:"0s", at most16 inputs/request, at most8192 UTF8
bytes/input and131072 input bytes/batch. Request timeout30seconds, response cap
2MiB before JSON parsing; metadata cap1MiB. Reject non-200, malformed JSON,
redirect, wrong model, wrong vector count/dimension, nonfinite/out-of-float32
values or zero norm. Convert vectors to finite float32 before persistence;
require norm>0, each magnitude<=1000. No automatic provider retry. Ordinary
provider failure has no SQL effects. Metadata checks are observations of a
trusted server, not cryptographic per-inference attestation or protection against
a server swapping a model between checks. No quality/performance claim follows.

## Deterministic source chunks

Fetch through P05 exact-root checked getRevision first; do not trust DB-derived
record text without native validation. Select only status=accepted records.
Encode one canonical JSON object per complete record with fields:
{domain:"clickstack.retrieval-chunk",schema_version:1,project_id,project_root,
kind,record_id,record_sha256,record:<complete canonical knowledge record>}.
The chunk hash is SHA256 of those exact canonical UTF8 bytes. No summarization,
source reencoding, token heuristic or content omission. Oversize complete records
fail the indexing operation before provider requests or SQL writes. At most512
records (existing source bound). A record ID alone is never a cache identity.

## Database migration and immutable index

Add explicit schema migration002, preserving001 bytes/checksum. The administrator
runs the same serialized transactional migration; existing v1 schema upgrades
to v2, fresh databases run both. Schema version table permits1 and2, requires
both exact checksums in v2, and rejects holes/future/drift. No reset. P05 source
operations continue to work on validated v1 or v2. Retrieval requires v2. Apply
existing role, TLS, membership, RLS, durability and UNKNOWN policies unchanged.

New retrieval_embeddings table references the exact knowledge-record key and
inherits project_id-scoped ENABLE/FORCE RLS SELECT/INSERT policies using existing
SESSION_USER authorization. App grants only SELECT/INSERT; no UPDATE/DELETE/DDL.
Columns: project_id,project_root,kind,record_id,record_sha256,chunk_sha256,
encoder_version=1,model_name,model_digest,dimensions=1024,embedding vector(1024).
PK: project_id,project_root,kind,record_id,encoder_version,model_digest. Fixed
schema-qualified vector type/operators/functions; no new HNSW/approximate index
or extension move. Bound ASCII hashes/IDs and model string, accepted record
provenance checked by adapter, vector finite/nonzero enforced by SQL type/check.
The SQL FK has no semantic authority: privileged/raw writers can poison their
own advisory ranking; exact source/chunk/hash checks reject inconsistent rows.

Indexing first obtains checked source/chunks and all embeddings outside SQL,
then one transaction inserts only missing immutable rows. Exact duplicate data
(including float32 vector and model identity) returns ALREADY_INDEXED; any
conflicting row fails with rollback and no overwrite. At most512 rows, one
project/root/profile. A model change creates a distinct digest namespace, never
changes old rows. Failed COMMIT acknowledgement is CM_OUTCOME_UNKNOWN with
project/root scope; close connection, no blind retry. Exact retry compares full
rows and reconciles. Successful local embedding never means DB indexing success.

## Bounded exact-revision search

Explicit CLI: memory index-revision PROJECT_ID PROJECT_ROOT;
memory search PROJECT_ID PROJECT_ROOT QUERY [LIMIT]. Limit integer1..20, default5;
query1..8192 UTF8B. Model status may be inspected explicitly without a DB call.
No mutation of local source, Git, knowledge, ordinary context or repository root.

Search fetches and native-validates the exact stored source/derived records,
then embeds the query with the configured pinned model and performs cosine
ordering using pgvector on the same project/root/digest/encoder/dimension. SQL
membership/RLS remain mandatory. Return at most LIMIT rows, deterministic tie
break by kind/record_id, scores finite, no row from another root/model/project.
Validate every returned record/chunk against the checked accepted records and
recompute its hashes; malformed/poisoned selected rows fail, never silently skip.
Response contains stable provenance and complete accepted records, cap262144B;
fail rather than truncate. A source may be present but not indexed: explicit
CM_INDEX_INCOMPLETE unless every expected accepted record is present in the
requested profile; zero accepted records is a valid explicit empty result.
This completeness check and selection use one read-only REPEATABLE READ
transaction (no provider call inside SQL), avoiding split query snapshots.
An absent/unavailable model fails retrieval but cannot change a qualified task.

## Scope and proof

Allowed production paths: tools/team-memory/ollama.mjs, retrieval.mjs,
postgres.mjs, migrate.mjs, migrations/002-embeddings.sql, cli.mjs; small public
help/docs updates. No Rust/runtime/source/wire changes or provider dependency.
Proof paths: offline provider fixture server and deterministic vectors, actual
existing Ollama synthetic profile, disposable dedicated PG19/pgvector profile,
package script and result docs. Native/Wasm qualification unchanged.

Before coding run the reference contract cases for all lifecycle/error branches.
Implementation acceptance requires independent exact-commit code/security review,
actual same-byte source and mandatory context unchanged, real1024 embedding from
existing server (synthetic only, no customer projects/chats, no model pull), real
PG vector ranking, namespace isolation, model/input/response failures, immutable
retry/conflict/rollback/COMMIT UNKNOWN, v1->v2 migration and source compatibility.
Offline fixture vectors test protocol/failures only, not model quality. DB profile
vectors prove SQL behavior only. Separately label the real server integration.
Remaining audit/convergence/evolution/release packets are not claimed here.

Primary references: https://docs.ollama.com/api/embed,
https://docs.ollama.com/api/tags, https://github.com/pgvector/pgvector,
https://www.postgresql.org/docs/19/ddl-rowsecurity.html.

## Compatibility inspection

At the exact P05 checkout, Serena resolves Rust inspect_project_source_test in
project_authoring/inspection.rs, the existing DATA_SNAPSHOT_ONLY boundary; no
native signature/semantics change is needed. The installed Serena project has
only a Rust language server and ignores .mjs, so targeted rg/source reads traced
Memory.getRevision/putRevision and private connection/busy state, verifySchema,
migrateMemory, inspectSource and runMemory. Those are the only adapter seams.
Keep getRevision's full byte/record validation reusable internally without a
nested busy-state entry. Both P05 v1 compatibility and P06 v2 verification must
check complete forbidden-role MEMBER closure. Each new table joins that guard's
owner/privilege checks. No contradiction with the native data-only boundary was
found; database-derived vectors cannot construct any opaque native token.

The existing model host has no Node executable on its operator PATH. For live
synthetic proof only, a bounded one-shot transport can reuse its documented SSH
operator path to run Python standard-library HTTP requests on that same host,
returning the real status/body to the unchanged Node protocol validator. No
new listener/tunnel/proxy/runtime is installed. This is separate transport proof
from the default direct HTTP client (tested against a local fixture server).
Pass only synthetic records/query; preserve request/response caps and no retries.
The core provider factory may accept a test-only request adapter to exercise
real responses; that adapter supplies data only and cannot create native tokens.
