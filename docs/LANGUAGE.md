# Language overview

ClickStack programs are typed canonical JSON. A module project contains a
manifest (`modules.project.json`), named modules with pinned file hashes,
explicit imports, and deterministic declaration order.

The language describes data types, state, commands, transactions, deadlines,
events, diagnostics and projections. Transactions apply bounded typed updates;
projections expose declared views. The runtime validates references, types,
effects, privacy and resource bounds before execution.

The counter starter is the smallest supported authoring example. Look at its
`operation.000` transaction module and `view` projection module, then run prepare
to obtain the exact current language schema and semantics. These machine-readable
documents are embedded in context and pinned to the language version.

Canonical source files use sorted object keys, safe integers, no insignificant
whitespace, UTF-8, and a trailing newline. Do not hand-update manifest hashes to
make an agent proposal pass. The verified edit tool repins the changed module
files after validating and materializing the proposal.

Version 2 has bounded resource profiles, including up to 128 record fields and
128 transaction steps. These are language limits, not claims about application
capacity or response latency. The generic interpreter runs the same program in
Native and WebAssembly; the development verifier compares real executions.

For exact syntax use the source in `fixtures/clickstack-language/` and the schema
and semantics included in a generated context. The starter's operator task shows
how to freeze scenario operations and expected projections/errors.
