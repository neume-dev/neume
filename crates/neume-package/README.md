# neume-package

`neume-package` is neume’s open package boundary. It is intentionally a
registry of contracts and implementations, not a central catalogue of musical
traditions.

## Package contract

Every package has a canonical reverse-domain-style identity and an exact
three-part version. Its contract records:

- exact package, theory, and model dependencies;
- object sorts and constructors;
- notation, typed transforms, analyses, constraints, policies, realizers, and
  diagnostics;
- categorical model-evidence requirements;
- provenance, bibliographic or archival sources, documentation entry points,
  and explicit modeling limits.

All extension categories use `ComponentImplementation`. A downstream package
therefore introduces new behavior by supplying a stable key and an
implementation, rather than by editing a core enum or match statement.

## Evidence and registration

Successful model evidence must implement `neume_cat::registration::
RegistryReadyModel`. That trait is sealed: only the value returned by
`certify_model` implements it. Package contracts pin a versioned fingerprint
of the full certificate. Registration rejects:

- a required certificate that was not supplied;
- a certificate whose complete declaration/check/codec fingerprint is stale;
- a failed certification submission;
- an undeclared or duplicate certificate;
- an unavailable model or component capability.

The mutable `PackageRegistry` is deliberately `!Send` and `!Sync`. Hosts build
it on a control thread. Successful registration returns an immutable,
`Send + Sync` `RegistrySnapshot`; lookup and invocation perform no discovery,
certification, or registry mutation.

## Deterministic composition

Composition follows fixed rules:

1. Dependencies must already be installed at their exact declared versions.
2. A package id may occur only once. A newer version never silently replaces
   an installed version.
3. Package, component, sort, model, capability, source, and projection order is
   canonical key order, independent of registration hash order.
4. A global component-key or object-sort collision rejects the submitted
   package. Existing state remains unchanged.
5. Theory/model dependencies must also appear as ordinary package
   dependencies; there are no hidden dependency edges.
6. Component requirements are checked against capabilities from the package’s
   certified models, its declared dependencies, and its own declared
   providers.
7. Publication is atomic: the revision advances only after every check passes.

The resulting `RegistryProjection` contains owned strings, integers, lists,
and records only. It carries no Rust implementation type or theory-specific
value. That makes it a stable boundary for a later Panproto schema or olog
bridge without coupling this crate to either integration.

## Downstream openness fixture

`tests/fixtures/external-tradition` is a standalone crate that depends only on
the public `neume-package` API. It contributes a novel `fixture.echo.call`
object sort, constructor, notation, typed reversal, realizer, and diagnostic.
The integration test executes those components and asserts that the fixture’s
keys never occur in `neume-package/src`.

Run the package and true downstream tests with:

```console
cargo test --manifest-path crates/neume-package/Cargo.toml
cargo test --manifest-path \
  crates/neume-package/tests/fixtures/external-tradition/Cargo.toml
```
