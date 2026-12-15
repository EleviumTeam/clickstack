# Project handoff for coding agents

`handoff-v2` gives an agent a fresh, read-only view of one ClickStack project
target. It joins the existing Native-backed knowledge, conservative impact and
direct effects views. It also reports whether an optional prepared run still
matches the current project and Git ref. It never runs tests or applies a change.

```bash
node bin/clickstack.mjs handoff-v2 PROJECT NODE_ID
node bin/clickstack.mjs handoff-v2 PROJECT NODE_ID RUN_JSON RUN_RAW_SHA256
```

The result names the exact project root, accepted base-target rules and reasons,
affected ClickStack nodes, direct source relationships and source/Git matching.
`SOURCE_AND_GIT_MATCH_ONLY` means only that the supplied run data matches source
and Git. Task, oracle and toolchain validity remain `UNKNOWN`; this does **not**
prove that the run was genuinely prepared, applied or tested.
`SOURCE_OR_GIT_CHANGED` reports which identity changed. The raw run hash must be the
one returned by `prepare-v2`; the run must belong to this project's private
`.clickstack/runs` directory. No run gives `NOT_SUPPLIED`.
`obligation_scope=BASE_SOURCE_TARGET_ONLY` means new candidate dependencies may
introduce more obligations during normal `apply-v2` qualification.

## Optional links to surrounding project files

ClickStack's built-in graph covers its own declared modules. To expose known
links to Host code, interfaces, data definitions and tests in the same Git
repository, commit a canonical `clickstack.links.json` in the project root:

```json
{"domain":"clickstack.external-links","links":[{"kind":"host","node_id":"decl/transactions/counter.advance","path":"src/host.ts","sha256":"REPLACE_WITH_EXACT_FILE_SHA256"}],"project_id":"my-project","schema_version":1}
```

Write canonical JSON with sorted object keys and one final newline. Each link
names an existing ClickStack node, a tracked regular file below the project
root, its SHA-256 and one kind: `host`, `interface`, `data`, `test` or `other`.
The tool checks **all** declared file hashes, including links not selected by
the current target. Missing, stale, untracked, aliased or unsafe paths fail
instead of yielding partial successful context. At most 64 links and 16 distinct
nodes are supported. Individual linked files are limited to 1 MiB and the
bounded read to 16 MiB. No external file body is sent in the handoff.

Links can be written by an agent and reviewed with the source change. They are
declarations of known relationships, not an automatically complete call graph
or evidence that external behavior passed. `external_coverage` is always
`DECLARED_PARTIAL` when the file exists, or `UNKNOWN` without it. An omitted or
dynamic relationship remains unknown. Review linked source and run the actual
application checks before accepting a change.

## Authority

The output is `DATA_VIEW_ONLY`, `release_authorized=false`, and its preparation
always has `verification_status=NOT_ESTABLISHED_BY_HANDOFF`. The source and
linked files are reread before a successful response. A saved response is not
authority for a later edit. Ordinary `prepare-v2` and `apply-v2` still perform
the frozen task and real Native/Wasm qualification. The application owns Host,
UI, database, CI and release verification. This command neither caches nor
skips any required check.
