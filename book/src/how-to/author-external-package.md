# Author an external musical package

Use this guide to add a musical vocabulary without editing Neume's parser,
scheduler, or central match statements. A package is an ordinary downstream
Rust crate. It publishes a declarative contract and implementations behind the
public `neume-package` boundary.

## Start with an independent crate

Depend on `neume-package`; do not depend on private modules from a bundled
package. The workspace's external echo fixture is intentionally its own Cargo
workspace and is compiled separately in CI:

```bash
cargo test --manifest-path \
  crates/neume-package/tests/fixtures/external-tradition/Cargo.toml
```

That build is the extension-boundary contract. If a public type is missing,
improve the owning abstraction instead of reaching through registry internals.

## Declare the complete public contract

Create stable keys for every object sort and component. State documentation,
sources, and modeling limits alongside executable vocabulary:

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:external_package}}
```

The fixture declares a novel sort plus constructor, notation, typed
transform, realizer, and diagnostic. Its synthetic source and explicit limit
make clear that it demonstrates API openness rather than claiming to model a
tradition.

Use `ComponentKind` according to semantics:

- `Constructor` creates a value of a declared object sort.
- `Notation` parses or emits a representation owned by the package.
- `TypedTransform` maps declared source and target sorts.
- `Constraint` rejects inadmissible candidates.
- `Policy` ranks admissible candidates.
- `Realizer` crosses from abstract structure to a requested result sort.
- `Diagnostic` returns package vocabulary and remediation.

Do not label a search relation as a deterministic transform, or a preference
as a hard constraint. Those distinctions control composition and error
reporting.

## Implement components through the public request/value boundary

Each implementation identifies its stable contract key and handles one
`ComponentRequest`. The compiled example uses a pass-through implementation
to keep the guide focused on registration. A real package should decode the
request into its own typed carrier, run the domain operation, and encode the
result.

Use `PackageValue` only as the theory-neutral registry boundary. Decode it
immediately into package-owned typed carriers, run the domain operation, and
encode the result. Return a stable `ComponentError` for wrong shapes or
inapplicable operations; never silently coerce an unrelated sort.

## Certify models before registration

If the package declares an algebraic model, run its complete finite or bounded
checker before creating the `PackageDefinition`. Attach successful evidence
with `with_ready_model`; attach failures only in tests that prove registration
rejects them. Registration happens on the control thread and freezes an
immutable `RegistrySnapshot` for compilation and runtime use.

Reuse existing categorical abstractions when they fit: categories and
groupoids for typed paths, generalized interval systems for transposition-like
actions, free hierarchies for nested time, ensemble operads for roles, and the
standard realization engine for candidate search. A new package should add
musical vocabulary, not duplicate those mechanisms.

## Test the downstream workflow

At minimum, test all of these from outside the core crate:

1. register the definition through `PackageRegistry`;
2. invoke notation or a constructor;
3. apply each transform class through its public registry;
4. produce a realization with correspondence and provenance;
5. materialize and schedule through a composition-root boundary;
6. parse, elaborate, denote, unparse, and reparse representative source;
7. reject malformed values, inapplicable operations, and missing
   capabilities;
8. project the package contract into Panproto/olog inspection.

The workspace acceptance matrix also scans central scheduler sources to ensure
an external package name never becomes a special case.

## Document scope, not authenticity

List the sources used to design the model, which aspects the code represents,
and what it intentionally omits. Offer high-level vocabulary that is ergonomic
for knowledgeable users, while keeping universal carriers free of that
tradition's assumptions.

## Related pages

- [Build and realize structure with a package](./use-structural-packages.md)
- [Representing traditions without flattening them](../explanation/representing-traditions.md)
- [Verification scopes and claim boundaries](../explanation/verification-limits.md)
- [Package and registry crate](../reference/crate-map.md)
