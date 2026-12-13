# Reverified change-history ingestion evidence

The optional memory CLI now requalifies an owner-pinned historical run using the
actual Native/Wasm host, reconciles its durable opaque local commit, and stores
exact base/candidate source plus immutable audit in one scoped SQL transaction.
get-change returns recorded data; no JSON PASS creates native or release authority.
No source/Git application, Git commit, provider call or global-root selection is
performed by ingestion. Existing ordinary apply behavior is unchanged.

## Actual behavior and failure proof

The supported private-state reference task increments by two while retaining its
frozen limit of four. Actual qualification/commit succeeds; a hidden increment
of five that passes its local public example fails the required linked rule.
A saved applied.json/PASS flag cannot bypass this check or create shared history.

The exact same run can be reverified after the checked source is applied and an
intentional Git commit advances HEAD. Its native operation/receipt and canonical
shared payload remain identical; retry flags, Git state and run-file paths do not
enter the immutable operation payload. Ingestion itself preserves complete source,
index, HEAD and unrelated user work. The stored full native audit retains frozen
profile/tool metadata, including paths, for authorized project readers.

Database history is scoped by authenticated SESSION_USER, with FORCE RLS and only
SELECT/INSERT application grants. Read-only, outsider and foreign-project attempts
fail before a new local effect. A write permission revoked after connection
preflight still fails at SQL; the already verified local candidate remains pending.

Actual candidate-record or audit-insert trigger failures roll back every new
source/derived/audit row while preserving the durable local candidate. Two real
connections converge on one complete immutable operation. Conflicting duplicate
payload/metadata never overwrite. Native/SQL lost acknowledgements are injected
only after the actual respective commit: local UNKNOWN prevents DB ingestion;
SQL UNKNOWN closes the connection and reconciles by exact fresh fetch/retry.

Fetch rechecks canonical bounded audit data and both native-validated complete
source/derived revisions. Poisoned metadata/noncanonical payload or missing
source-derived records fail; fetched history remains RECORDED_VERIFICATION_AUDIT_ONLY,
not execution proof or the current accepted/Git/deployed root. An authorized raw
SQL writer/admin is not cryptographically attested by these recorded data.

## Compatibility and checks

- Ordinary offline `npm test`:43/43 PASS before the identity correction; the
  four affected real recording groups passed again afterward, including actual apply,
  frozen context, Native/Wasm qualification and new recording tests.
- Four real local recording boundary groups PASS: valid/historical replay,
  hidden-rule/saved-PASS rejection, actual depth64 admission/deeper audit,
  NUL/unicode, stale pins and missing/corrupt durable receipts.
- The complete new audit wire uses explicit depth128 and the same bounded parser
  before persistence/fetch. The positive deep audit really exceeds64; a separate
  over128 input is rejected. Source/preparation bounds are unchanged.
- Final standalone dedicated PostgreSQL19.0/pgvector1.0.0 profile:44 groups PASS,
  including existing25 source-memory groups and19 audit/integration/failure groups.
- Combined memory/retrieval/history profile:61 groups PASS before two additional
  audit regression groups were added; those two also passed in the final43-group
  audit profile. The production implementation was unchanged between these runs.
- Fresh schema3 and schema2->3 migration, exact retry, interrupted rollback,
  existing source storage and schema3 pgvector retrieval (fixture vectors) PASS.
- Registry106 pins, scoped diff and Node syntax checks PASS.

Only own disposable loopback/resource-bounded containers and synthetic projects
were used; they were stopped afterward.001/002 migration bytes/checksums and
Rust/native/Wasm semantics are unchanged. No shared DB, customer chat, real model
call, download, source-application repository or public release was involved.

Independent code/security review accepted exacte8877b90fc2b8862d7b316656dd98a2e45ff8b9f
with zero P0/P1/P2 findings after the identity correction. On-demand views,
evolution, combined-current-root convergence, compositional verification,
fresh cross-platform acceptance and version2.0 publication remain separate.

The first exact implementation review rejected76b4483 for one P2 recorded-data
identity gap. The correction recomputes both native operation and receipt IDs
from exact RootRefs, verification bytes and the original P04c receipt algorithm,
before SQL and on fetch. Actual qualified payloads with either substituted ID
are refused. A real low-privilege SQL insert with matching row/body/payload SHA
but substituted native IDs is also refused by checked fetch. The corrected four
local groups and complete44-group dedicated DB profile pass. This remains data
consistency checking, not qualification or attestation from serialized JSON.
The successor exact-commit independent review accepted the correction and
independently passed all44 real DB groups and four local Native/Wasm groups.
