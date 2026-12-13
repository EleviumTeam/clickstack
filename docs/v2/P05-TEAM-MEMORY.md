# P05: isolated immutable project revisions in PostgreSQL

Status: contract candidate. Upstream local application is independently accepted
at 961edf49a28d3b0f70b20e6b914a5fcc658dc041. PostgreSQL is optional team memory;
the Rust project source remains the owner of program meaning and admissibility.

## User result and scope

An explicitly authenticated team member stores a complete canonical project and
its rules/reasons at an exact immutable revision. A different authorized session
can fetch that revision, have the native core revalidate it, and obtain the same
bytes without an earlier chat. Another project's member cannot read/write it.
Ordinary preparation, qualification, application and tests remain offline.

Add explicit `memory status PROJECT_ID`, `memory put-revision PROJECT`,
`memory get-revision PROJECT_ID PROJECT_ROOT NEW_OUTPUT_JSON`, and operator-only
`memory migrate` commands. A fetched file is a ProjectSource data snapshot, not
an applied working tree, an owner approval or a reconstructed qualification token.
No automatic upload, current-root acceptance, receipt ingestion, provider or
embedding call belongs to this packet. P06 adds actual configured embeddings;
P07 adds verified-audit ingestion; P10 owns shared acceptance/convergence.

The supported live profile is PostgreSQL19 and pgvector1.0.0, using the official
pgvector/pgvector:1.0.0-pg19 image for a dedicated disposable development DB. Record
its resolved platform/digest and actual server/extension versions. This work
creates no shared/production database, server, tunnel or standing service.

## Dependencies and connection contract

Use existing Node ESM for the optional network adapter, the pinned pg8.23.1
driver plus lockfile, and Rust for source validation. Do not introduce a separate
backend runtime or put SQL/network access into the semantic verifier. Import the
network adapter/driver only for explicit memory operations. New dependency setup
is explicit `npm ci --ignore-scripts`; CI may install it before building tools.

The CLI reads a complete PostgreSQL URL only from CLICKSTACK_MEMORY_DATABASE_URL;
migration uses a separately named CLICKSTACK_MEMORY_ADMIN_URL. Never accept a
proposal's DSN, print a URL/password, or inherit absent connection fields from
PGHOST/PGUSER/PGDATABASE/PGOPTIONS. Parse/validate the URL and construct a complete
client config. Require explicit user/password/database/host, no fragment, and no
unrecognized query/options override. Remote connections require certificate-
validated TLS, including hostname validation; local loopback development may use
plaintext. An optional CA file uses a bounded regular no-follow read. Reject URL
SSL overrides rather than letting them replace the verified TLS config. Bound
connection, statement/query, lock and idle-transaction waits; close clients on
all paths. Sanitize database failures to stable codes, never raw DSNs or SQL data.

Use a dedicated client for the whole transaction and parameterized data values.
Schema/table/function identifiers are fixed code, not interpolated project data.

## Authenticated capability and server-enforced isolation

A project ID is a namespace, not a credential. A separately authenticated DB
login receives administrator-managed (principal,project_id,can_write) membership.
Policies use SESSION_USER, never an arbitrary caller-set project GUC or a caller-
provided principal. SET ROLE must not grant another project's membership. An
operator may deliberately authorize one principal for multiple projects.

Create a private fixed clickstack_memory schema and an unprivileged NOLOGIN
client group. Membership rows and schema/migration metadata are administrator-
owned; application logins cannot select the complete membership table, grant
memberships, alter policy/functions/tables, or inherit/set an owner/superuser/
BYPASSRLS role. The adapter rejects privileged session/effective/settable roles,
including owner-role membership. Client accounts must not be table/schema owners.

Source/derived-record tables use ENABLE and FORCE ROW LEVEL SECURITY. SELECT
requires membership; INSERT also requires can_write. App roles receive only
SELECT/INSERT, not UPDATE/DELETE/TRUNCATE/REFERENCES/DDL or schema CREATE. Use
closed, fixed-search_path security-definer membership functions exposing only
whether the authenticated session can access/write the requested project; revoke
PUBLIC execute and grant only the client group. Fully qualify table/function
references. Migration does not weaken existing unrelated permissions or move an
existing extension. Refuse incompatible existing schema/version/role settings.
The administrator remains trusted; this does not protect data from its DB owner.

## Immutable authoritative bytes and derived rows

Schema v1 contains administrator metadata/memberships, revision snapshots and
knowledge-record search rows. It contains no mutable accepted/current root.

A revision key is (project_id,project_root). Save exact canonical ProjectSource
bytes (<=4194304B), exact canonical knowledge bytes (<=1048576B), their existing
roots, and the nine-field native source-summary as ASCII-safe JSONB metadata.
SQL byte-count/SHA-256 checks bind the byte columns to their roots, and fixed
metadata domain/version/authority/project/root fields to the row columns. Use
PostgreSQL's built-in sha256(bytea), not hashing JSONB's reformatting.

Do NOT cast full source, knowledge or record content to JSONB. The accepted local
wire permits strings containing U+0000; JSONB cannot represent that character.
Canonical JSON BYTEA preserves every accepted value. A canonical-record JSON TEXT
search view may contain its literal escaped sequence \u0000, never an actual NUL;
it is not parsed as JSONB. Metadata contains only fixed ASCII names, validated
ASCII project identifiers/hashes and fixed scalar values, not raw reasons/data.
This preserves the existing source contract instead of imposing a DB-only subset.

Native validation before put and after fetch binds embedded project IDs and the
actual source/knowledge relationship. SQL does not claim to validate program
meaning or embedded source fields by parsing arbitrary data. RLS authenticates
the row namespace; it is enforced even for direct SQL writers. A writer may store
ill-typed/mismatched bytes in its own authorized namespace, but cannot create a
foreign row namespace or have poisoned data exported as checked source. Fetch
rejects such data through the native expected-project/root check and complete
knowledge/record comparison. Canonical and language meaning remain native;
JSONB metadata is a recomputable view, never another program authority.

Derived knowledge rows are keyed by (project_id,project_root,kind,record_id),
kind=rule|decision; carry status, exact canonical record bytes and content SHA.
They reference the same scoped revision and have bound IDs/status/byte counts/
SHA checks. Source-derived membership is validated by the adapter against the
complete checked knowledge document. At most512 records and <=1MiB combined
knowledge are admitted; do not impose a new smaller per-record limit. SQL search
rows are advisory data, never mandatory-obligation authority.

Source+all derived records are stored in one transaction. INSERT ON CONFLICT DO
NOTHING followed by complete byte/data comparison gives exact retry, without an
upsert that overwrites immutable data. Different bytes under a claimed existing
identity fail with a conflict. Any new source/derived row means STORED; only an
entire byte-identical complete retry is ALREADY_STORED. Fill missing derived rows
only from the same validated source; reject corrupt/conflicting extra records.
App roles cannot modify/delete existing source or knowledge rows.

A commit/connection timeout is OUTCOME_UNKNOWN if the transaction might have
committed. Do not invent rollback success or automatically retry an unknown write.
Return only project/root identifiers needed to reconcile. A later exact fetch/
put revalidates the bytes and full record set. A known server rejection rolled
back before COMMIT is a failed attempt, not accepted data. Snapshot storage grants
SOURCE_DATA_ONLY, not VERIFIED_CHANGE or deployment authority.

## Native data boundary and CLI

Add a read-only `inspect-source` action to the existing project host with its
pinned file/raw SHA/--test-only interface. Its new closed canonical request has
domain=clickstack.project-source-inspection, schema_version=1, project_id, source.
Max5242880B, fixed wrapper overhead depth65; the existing ProjectSource parser
independently enforces its original source depth64 and full types/knowledge.
No existing admission wire changes, tools execution or store writes occur.
Return exact source-summary data: domain=clickstack.project-source-summary,
schema_version=1, project_id, project_root, module_root, module_source_root,
knowledge_revision, authority=DATA_SNAPSHOT_ONLY, release_authorized=false.
The adapter pins the actual host bytes and matches the project ID, project root
and knowledge revision to its exact input; normalized module identities are
computed by that pinned native core, not a second Node language implementation.
Data inspection cannot create a ProjectVerification.

put-revision snapshots the actual source with the existing descriptor-safe v2
reader, validates it natively, rechecks source/root/file identities and then
stores its exact bytes. It does not stage/change Git or promise a mutable latest
revision. get-revision bounds the scoped DB read, revalidates the complete source
natively against the separately expected project/root and compares all derived
records before exporting a new mode0600 file with exclusive creation. Never
overwrite an existing output or a working source. A poisoned DB response is
rejected before it becomes exported checked data. Noncanonical, wrong-project,
wrong-root/knowledge or mismatching records fail closed. Preserve the authoritative
source bytes exactly: do not regenerate fetched source with JavaScript numeric
JSON parsing/stringifying. The native inspection wrapper carries the original
canonical source bytes; only metadata/knowledge views are derived. No automatic
import/apply.

status reports only the authorized project's availability, read/write capability,
schema and actual server/extension versions, never other project IDs or secrets.
migrate is a separate explicit administrator action against the dedicated DB.
It runs fixed reviewed SQL transactionally, validates v1/checksum on retry and
never resets/repairs an incompatible existing schema. Role/project membership
provisioning is an explicit operator SQL step, not a privilege granted by a
project proposal. Version/type support checks refuse unsupported profiles.

## Precode and actual acceptance

Before implementation: versioned data-inspection request/summary fixtures and
identities, a positive embedded-NUL byte/text/metadata compatibility golden,
membership/permission reference cases, immutable store/retry/unknown
state cases and wrong-project/root/pin negatives. A model PASS is not DB proof.
Independent source-contract acceptance is required before SQL or adapter code.

After code: dedicated actual PostgreSQL19/pgvector1.0.0 migration+retry; at least
two scoped writers, a reader and an outsider through separate real authenticated
connections; SQL RLS read/insert denial for foreign projects; read-only-write
refusal; SET project GUC/SET ROLE/row_security=off/UPDATE/DELETE/TRUNCATE/DDL and
self-grant negatives; privileged connection refusal; wrong-scope/provenance/
byte/hash/JSONB-metadata/derived-record poison; complete source/rules/reasons
roundtrip including an actual native-admitted embedded-NUL reason;
exact/concurrent retry, conflicting data, transactional rollback, simulated lost
COMMIT acknowledgement and exact reconciliation. Exercise actual vector type/
distance readiness without pretending synthetic vectors are model embeddings.
Add ordinary offline config/wire tests; keep the explicit DB profile outside
npm test. Inspect scoped diff/secret exposure, run existing quickstarts and
require an independent exact-commit security/code review.

Allowed: new tools/team-memory modules/migration, optional pg dependency/lock,
explicit CLI dispatch, narrow read-only project-authoring host/export seams,
focused docs/tests and dependency-install CI step. No source-root/language/runtime/
Wasm semantics, local acceptance changes, server/shared-DB/provider mutations,
application edits or public release. The temporary DB has its own synthetic data,
loopback-only port and bounded resources; tear down only that test fixture.

## Primary technical sources

Verified 2026-12-13. These support platform/API behavior; they do not prove this
implementation's isolation or successful integration.

- [PostgreSQL19 row security](https://www.postgresql.org/docs/19/ddl-rowsecurity.html)
- [PostgreSQL19 session identities](https://www.postgresql.org/docs/19/functions-info.html)
- [PostgreSQL19 binary SHA functions](https://www.postgresql.org/docs/19/functions-binarystring.html)
- [pgvector1.0.0 and supported Docker tags](https://github.com/pgvector/pgvector)
- [node-postgres parameterized queries](https://node-postgres.com/features/queries)
- [node-postgres transactions](https://node-postgres.com/features/transactions)
- [node-postgres TLS/config caveats](https://node-postgres.com/features/ssl)

The full-JSONB-view predecessor 61bb17ff was rejected before implementation. Its
Native witness admitted a U+0000 decision reason. This successor changes only
derived DB representation; local wire limits and meaning are unchanged.
