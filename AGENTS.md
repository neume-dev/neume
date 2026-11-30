# Working on Neume

- Follow [CONTRIBUTING.md](CONTRIBUTING.md) for changes, evidence, and GitHub issues and pull requests. Check the [crate map](book/src/reference/crate-map.md) before moving behavior between owners.
- Use scoped Conventional Commits for commit subjects and pull request titles. Write `type(scope): imperative summary`, using the affected crate without `neume-` or a stable surface such as `book`, `ci`, `github`, or `release`. Add `!` before the colon and a `BREAKING CHANGE:` footer when a caller needs to migrate.
- Use `type/scope` for work branches, for instance `feat/embedded` or `ci/workflows`.
- Follow the [release procedure](RELEASING.md) for candidate, evidence, and publication changes.
- Follow supplied project voice guidance when writing for readers and contributors. Keep private working notes, personal inputs, and local evidence in ignored locations.
