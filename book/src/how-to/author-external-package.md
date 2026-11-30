# Author an external musical package

A package gives Neume operations and types for some musical material.
For instance, a package can declare a chord representation, give it a
notation, and choose a voicing. We'll use the external echo crate to
see how these parts fit together before putting any musical rules in
the implementation.

## Start with an independent crate

Start by building the echo example as a downstream Cargo workspace.
It depends on the public package interface.

```bash
cargo test --manifest-path \
  crates/neume-package/tests/fixtures/external-tradition/Cargo.toml
```

When it passes, find the package definition and the request handler
in the fixture. These are the two pieces you'll supply in your crate.

## Declare the complete public contract

Give each sort and component a stable key. The registry uses these
keys when it resolves a call. Include a description and sources with
the vocabulary you're publishing.

```rust,ignore
{{#include ../../../crates/neume-book-tests/tests/snippets.rs:external_package}}
```

The echo example declares its own sort. Watch what happens to that
sort through the constructor and realizer. The implementation just
returns the value it receives so we can see the registration path
without introducing another musical model.

Use `ComponentKind` according to semantics:

- `Constructor` creates a value of a declared object sort.
- `Notation` parses or emits a representation owned by the package.
- `TypedTransform` maps declared source and target sorts.
- `Constraint` rejects inadmissible candidates.
- `Policy` ranks admissible candidates.
- `Realizer` crosses from abstract structure to a requested result sort.
- `Diagnostic` returns package vocabulary and remediation.

For instance, an instrument's playable register can be a constraint.
How close the notes are to their previous positions can be a policy.
That distinction matters if every close voicing lies outside the
register.

## Implement components through the public request/value boundary

Each implementation names a component key and handles a
`ComponentRequest`. Decode the incoming `PackageValue` into the type
your operation uses, then encode its result at the same boundary.
If the value has the wrong sort or shape, return a `ComponentError`
so the caller can distinguish a failed call from a valid result.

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

## Describe what the model represents

Name the sources and the features of the music you're representing.
If your voicing rule covers one choice of register or spelling, put
that qualification next to the rule. A reader who knows the musical
tradition should be able to tell which decisions the model makes
and which they still need to make.

## Related pages

- [Build and realize structure with a package](./use-structural-packages.md)
- [Representing traditions without flattening them](../explanation/representing-traditions.md)
- [Verification scopes and claim boundaries](../explanation/verification-limits.md)
- [Package and registry crate](../reference/crate-map.md)
