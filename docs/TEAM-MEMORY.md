# Shared revision memory

Coding agents run the verified editing workflow locally. An optional PostgreSQL
connection lets a team retain and fetch exact project revisions, including their
typed rules and accepted reasons, across machines and agent sessions.

Install pinned dependencies with `npm ci --ignore-scripts` and build the native
tools with `npm run setup`. The supported database profile is PostgreSQL19 with
pgvector1.0.0, durable WAL/fsync settings, and a dedicated ClickStack database.
The adapter installs no server and makes no connection during ordinary editing
or `npm test`.

## Operator setup

Use a separate administrator connection for the explicit migration:

```bash
# Set this through your existing secret-management path; never commit it.
export CLICKSTACK_MEMORY_ADMIN_URL='postgresql://admin:PASSWORD@memory.example/clickstack'
node bin/clickstack.mjs memory migrate
```

Remote connections validate the certificate and hostname. For a private CA, set
`CLICKSTACK_MEMORY_CA_FILE` to its PEM certificate file. URL query overrides are
rejected. Local loopback development supports plaintext; specifying a CA enables
certificate-validated TLS there too. Configure a dedicated database and preserve
its existing data; incompatible migration versions are refused, never reset.

The administrator provisions an ordinary login and its explicit project scope:

```sql
CREATE ROLE clickstack_alice LOGIN PASSWORD 'PASSWORD'
  NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB NOREPLICATION;
GRANT clickstack_memory_client TO clickstack_alice;
INSERT INTO clickstack_memory.project_memberships(principal,project_id,can_write)
VALUES ('clickstack_alice','my-project',true);
```

Use a different login for another principal; `can_write=false` grants read-only
project membership. Application logins must have no privileged or owner-role
membership. Keep administrator credentials with the operator. RLS policies use
the authenticated session identity; passing another project ID or setting a
project variable grants no access. Superuser/owner/bypass connections are refused
by the ordinary adapter.

## Store and fetch

Set `CLICKSTACK_MEMORY_DATABASE_URL` through your existing secret-management path
to the scoped login's complete PostgreSQL URL, then run:

```bash
node bin/clickstack.mjs memory status my-project
node bin/clickstack.mjs memory put-revision /absolute/path/to/my-project
node bin/clickstack.mjs memory get-revision my-project PROJECT_ROOT /absolute/path/to/new-source.json
```

The project ID comes from the actual source manifest for put. Store/fetch invokes
the pinned native core to validate the complete source and knowledge. Canonical
bytes identify the immutable revision; accepted reasons containing special
characters remain exact. JSONB holds safe metadata, while complete source,
knowledge and records remain canonical byte data.

An identical store returns `ALREADY_STORED`. Conflicting immutable data fails.
A lost COMMIT acknowledgement returns `CM_OUTCOME_UNKNOWN` with the project/root
needed for reconciliation; reopen the connection and repeat the same exact
operation or fetch that exact root. Source and derived rows commit together.
The adapter checks complete source-derived records and rejects poisoned or
oversized derived data before exporting a checked snapshot.

Fetch creates a new mode0600 ProjectSource JSON file and refuses an existing
output. `SOURCE_DATA_ONLY` identifies stored data; it is not an edit-verification
receipt. Choose the trusted revision and use the normal prepared/qualified editing
workflow to accept changes. This packet does not automatically apply fetched
source, publish it, or select a mutable latest revision.

## Explicit integration profile

With Docker and OpenSSL available, `npm run test:memory` runs a disposable,
loopback-only PostgreSQL/pgvector profile using the pinned official image. It
creates its own synthetic database/accounts, tests RLS/permissions, exact retry,
poisoning, rollback, ambiguous COMMIT and TLS, then stops only that test container.
Ordinary `npm test` runs the offline config/native-boundary tests.

## Search accepted decisions by meaning

The optional semantic index uses an already installed Ollama embedding model.
Keep the endpoint and model configuration outside the repository. This supported
profile requires1024-dimensional embeddings (verified with bge-m3).

```bash
export CLICKSTACK_OLLAMA_URL='http://127.0.0.1:11434'
export CLICKSTACK_OLLAMA_MODEL='bge-m3:latest'
# Use the exact installed model's digest from your existing Ollama /api/tags.
export CLICKSTACK_OLLAMA_MODEL_DIGEST='REPLACE_WITH_64_LOWERCASE_HEX_DIGEST'
node bin/clickstack.mjs memory model-status
node bin/clickstack.mjs memory index-revision my-project PROJECT_ROOT
node bin/clickstack.mjs memory search my-project PROJECT_ROOT 'Why was this rule introduced?' 5
```

Run `memory migrate` with the administrator profile first: schema002 appends the
immutable semantic index and preserves schema001/source data. P05 source commands
remain compatible with validated v1 databases; retrieval requires v2. Both fresh
installation and upgrading are transactional and exact-checksum checked.

Each accepted record is indexed whole, with its source revision, content hash,
encoder version and exact model digest. Overlong records fail explicitly instead
of being silently shortened. No proposed/revoked record can enter a checked
result. Model management/download endpoints are never called. Changed or absent
models, bad vectors and incomplete/poisoned indices fail explicitly.

Search results include complete accepted records and their provenance. Results
are `ADVISORY_ONLY`: mandatory task rules are selected independently by the native
core. Search changes no source, rule, ordinary prepared context or Git state, and
cannot approve a code edit. A search outage therefore does not alter a task's
qualification. Every search names an exact project root; there is no implicit
latest revision or cross-project retrieval. Limits are1..20 results, default5.

Remote Ollama uses normal certificate-validated HTTPS. Literal loopback HTTP is
supported locally. A literal RFC1918 IPv4 endpoint additionally requires
`CLICKSTACK_OLLAMA_ALLOW_PRIVATE_HTTP=1` and your existing protected route; the
adapter creates no tunnel or public service. The configured server receives the
explicitly indexed records/query. Do not configure an untrusted endpoint.

Exact repeated vector payloads return `ALREADY_INDEXED`. A different payload at
the same immutable key fails instead of replacing it; model outputs are not
promised deterministic. A lost index COMMIT acknowledgement remains UNKNOWN,
with project/root identity for exact reconciliation. A new model digest selects
a separate namespace and requires a complete new index.

`npm run test:retrieval` runs the disposable SQL profile plus a local HTTP fixture
and negative cases. Fixture vectors prove protocol, SQL ordering and isolation;
they do not measure semantic model quality. With the above existing real-model
configuration, `npm run test:ollama` explicitly runs a synthetic real embedding →
dedicated PostgreSQL/pgvector → scoped search profile. It downloads no model and
sends no customer data. Ordinary `npm test` stays offline.
