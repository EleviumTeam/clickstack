# Explicit advisory retrieval implementation evidence

The optional CLI now indexes complete accepted knowledge records from one checked
stored source revision and searches that exact revision with existing Ollama and
PostgreSQL/pgvector. Returned records retain source/content/model provenance and
ADVISORY_ONLY authority. Neither source nor mandatory task knowledge is changed.

## Real existing-server integration

The existing server was checked through its documented operator route. Its
installed Ollama0.32.15 model is bge-m3:latest, digest
7907646426070047a77226ac3e684fbbe8410524f7b4a74d02837e43f2146bab.
No model download, new runtime, public endpoint or shared infrastructure change
was performed. Synthetic public reference records/query only; no customer chats.

The actual adapter generated two1024-dimensional record embeddings, persisted
them in a dedicated disposable PostgreSQL19.0/pgvector1.0.0 database, and returned
the two source-validated accepted records through a separate read-only principal.
Canonical source SHA256 before/after was
9f43d0c5e7289dbd4deaf8d9a1d862b1d0eb1465fe1046e172d0ab52ba32b231.
Native knowledge/source validation remained in the real store/search path.

Because that host has no Node executable on its operator PATH, the accepted
proof-only one-shot SSH/Python HTTP transport returned real server status/body
to the unchanged Node protocol/vector validator. No listener, proxy or tunnel
was installed. The public generic runLiveOllamaProfile helper also passed through
that transport, including SQL persistence/read-only search. Direct Node HTTP was
independently exercised against the explicit local fixture profile. These are
transport/integration proofs, not a model-quality or large-project benchmark.

## Verification

- Ordinary offline `npm test`:39/39 PASS, including actual v2 application and
  Native/Wasm checks. No external provider/database call in ordinary tests.
- Five offline retrieval groups plus five P05 boundary groups:10/10 PASS.
- Explicit protocol model:17 lifecycle cases and216 selection cases PASS;
  these are design-model checks, not live runtime evidence.
- Explicit dedicated real SQL/local HTTP fixture profile:45 groups PASS,
  including the existing25 memory groups, v1/v2/fresh migration, rollback,
  exact cosine ordering, RLS, concurrent retry, immutable vector conflict,
  malformed/zero/wrong-dimension vectors, complete-index metadata poisoning,
  lost COMMIT acknowledgement, model namespaces and unchanged30s HTTP timeout.
- Real existing-server integration plus dedicated database profile:26 groups
  PASS, including certificate-validated SQL TLS and negative certificate cases.
- Scope/diff and Node syntax checks:PASS. Rust/native/Wasm bytes were unchanged
  by this adapter-only packet; existing actual qualification tests still pass.

Migration001 bytes/checksum are unchanged.002 appends immutable advisory vectors;
source operations accept validated v1 or v2, retrieval requires v2. A failed
upgrade rolls back v1 metadata/constraint changes. No app-role UPDATE/DELETE/DDL.

Model digest checks observe a trusted existing server before/after each batch;
they are not per-inference cryptographic attestations. Exact float32 payload
retry is idempotent; different output at the same immutable identity fails rather
than overwriting. Records over8192 input bytes fail without truncation. All
accepted records must be indexed before a bounded result can be returned.

Independent code/security review accepted exact0ef66feefd2df100cd6717138288017e3c38af57
with zero P0/P1/P2 findings after closing the transport issue. Audit ingestion,
combined-current-root convergence, evolution, compositional verification,
fresh cross-platform release and public2.0 publication remain separate packets.

The first exact implementation review rejected d826c13 for one P2 transport gap:
global fetch inherited ambient proxy and insecure TLS environment settings.
The successor uses separate native HTTP/HTTPS agents with empty proxyEnv and
explicit rejectUnauthorized=true plus bound hostname validation. Three actual
child-runtime regressions passed: proxy bypass, untrusted-certificate refusal
under NODE_TLS_REJECT_UNAUTHORIZED=0, and trusted valid-host success with
wrong-host refusal under the same ambient override. The complete45-group
SQL/HTTP profile and10 offline groups passed after this correction. The exact
successor independent review accepted the correction and independently passed
all45 real DB/HTTP groups and10 offline groups.
