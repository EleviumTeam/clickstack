# Contributing

Thank you for trying ClickStack. Useful early contributions include fresh-machine
installation reports, small reproducible verifier failures, clearer examples,
and language capability proposals tied to a concrete task.

1. Run the quickstart from README.md.
2. Open an issue describing the expected and actual behavior.
3. Keep changes focused and preserve the trust boundaries in SECURITY.md.
4. Run `npm test` and `cargo test -p click-core --features module-authoring-qualification --lib`.
5. Include the commands and results in your pull request.

Do not include credentials, private applications, local build outputs, or
provider logs. Development tests must not require a paid model or an API key.
Contributions are offered under the repository's MIT license.

Before assigning or resuming native SDK work, load `node tools/self/handoff.mjs`
after setup. It uses ClickStack's actual native knowledge views, checks linked
source bytes and includes the current task. `node tools/self/context.mjs` remains
available for focused data-only inspection.
See [SDK self-use](docs/SDK-SELF-USE.md) for stale-data maintenance and the limits
of this knowledge-only workflow. Native compilation/tests/review remain required.
