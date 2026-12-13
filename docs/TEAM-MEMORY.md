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
