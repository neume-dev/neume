# Native package scaffold

This standalone workspace is the maintained scaffold for a downstream native
Neume package. It demonstrates two boundaries:

- [`src/package.rs`](./src/package.rs) defines one package entirely through
  public `neume-package` contracts and component traits.
- [`src/lib.rs`](./src/lib.rs) selects that package in the public
  `neume-app::ApplicationCompositionRoot` used by custom applications.

Copy this directory when starting a native semantic package. Replace the
fixture identities, documentation, provenance, modeling limits, contract
records, contributor review metadata, and component implementations. Keep the package definition
independent of `neume-app`; only the application assembly module needs that
dependency.

Run the scaffold as its own downstream workspace:

```console
cargo test --manifest-path \
  crates/neume-package/tests/fixtures/external-tradition/Cargo.toml
```

The parent `neume-package` test suite also includes `src/package.rs` directly.
That second witness proves the package contract has no privileged access and
no hidden application dependency.
