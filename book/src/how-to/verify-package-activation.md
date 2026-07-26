# Verify a structural package from source to inspection

Use this guide when you need to prove that a structural package is available
through the complete Neume application, not merely registered in a Rust unit
test.

## Check one authored composition

Choose a package-backed example and ask the CLI to compile it. This command
uses the bundled application composition root, including its frozen package
registry and structural realization boundaries:

```text
cargo run -p neume-cli -- parse \
  examples/book/cyclic-interlocking/cycle-flower.neu
```

A successful parse command establishes more than grammar acceptance. The CLI
parses the source, resolves package imports and components, elaborates typed
values, invokes the selected realization boundary, and schedules the resulting
materialization plan.

Use a tutorial-specific executable contract when you need detailed assertions:

```text
cargo test -p neume-book-tests --test cyclic_interlocking_dsl_tutorial
```

The corresponding tests for the other bundled structural studies are:

| Study | Command suffix |
| --- | --- |
| tonal keyboard | `--test tonal_jazz_tutorial` |
| SATB counterpoint | `--test satb_counterpoint_tutorial` |
| ordered serial | `--test serial_dsl_tutorial` |
| ratio spectral | `--test spectral_dsl_tutorial` |
| directional modal | `--test directional_modal_dsl_tutorial` |
| cyclic interlocking | `--test cyclic_interlocking_dsl_tutorial` |

Run the full command as `cargo test -p neume-book-tests COMMAND_SUFFIX`.

## Run the complete activation gate

From the workspace root:

```text
cargo test -p neume-cli --test cross_theory_acceptance
```

This test executes seven contrasting fixtures across ten public surfaces:
parse, elaborate, denote, transform, realize, schedule, unparse, reparse,
render, and inspect. It compares the runtime execution ledger with
`crates/neume-cli/tests/fixtures/cross_theory_acceptance.json`.

The gate fails when a fixture:

- omits one of the ten surfaces;
- claims a surface without executing its public path;
- executes a surface that its checked-in row does not claim;
- reports any status other than `supported`;
- changes its evidence without updating the machine-readable matrix.

The current result is 70 supported cells and 0 unsupported cells out of 70.

## Verify that application composition remains open

The `external_echo` fixture is intentionally not a bundled musical tradition.
It constructs an application-owned package and realization boundary through
the same public extension contracts. Its ten passing cells protect the claim
that adding a package does not require package-name dispatch in the parser,
elaborator, scheduler, renderer, or inspector.

If you are developing an external package, run both gates:

```text
cargo test -p neume-cli --test cross_theory_acceptance
cargo test -p neume-package
```

The first protects the application boundary. The second protects package
registration, dependency, component, and invocation invariants.

## Verify the documentation layer

Package activation examples are executable documentation. Check both the
included Rust snippets and the Markdown code blocks:

```text
cargo test -p neume-book-tests
mdbook test book
mdbook build book
```

Listening artifacts remain opt-in. A documentation test may write MIDI or WAV
to a temporary directory, but it must not play audio or write a persistent
artifact into the workspace.

## Interpret a failure

Use the first failing surface to choose the owning layer:

| Surface | Inspect first |
| --- | --- |
| parse, unparse, reparse | `neume-grammar`, `neume-dsl` |
| elaborate, transform | package contract, implementation, registry snapshot |
| denote | `neume-dsl` Panproto projection |
| realize | package realizer and `neume-realize` registries |
| schedule | structural materialization boundary and generic scheduler |
| render | `neume-output` or the selected target adapter |
| inspect | retained identities, correspondence, derivation, and provenance |

Do not repair a package failure by adding package-name logic to a universal
crate. Wire the existing contract or add a general extension point.

## Related pages

- [Bundled package activation](../reference/package-activation.md)
- [Build and realize structure with a package](./use-structural-packages.md)
- [Why activation is a ten-stage claim](../explanation/activation-contract.md)
