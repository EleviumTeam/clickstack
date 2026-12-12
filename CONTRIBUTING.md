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
