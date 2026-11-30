# Native package scaffold

If you want to add a native package to a Neume application, start by giving
it a definition that an application can choose. Here the definition lives
in `src/package.rs`. A separate application assembly in `src/lib.rs` selects
it in an `ApplicationCompositionRoot`. Keeping the definition separate
lets it use the public `neume-package` contracts with any application that
selects it. [Package definition](src/package.rs) · [Application assembly](src/lib.rs)

Copy the scaffold and replace the fixture's names, implementation, model
limits, documentation, and provenance. Record the package contract and
review metadata for the model you intend to publish.

From the checkout, run the scaffold as its own workspace.

```console
cargo test --manifest-path \
  crates/neume-package/tests/fixtures/external-tradition/Cargo.toml
```

The parent package tests also compile `src/package.rs` directly. That
checks the definition can use the public interfaces separately from the
application assembly.
