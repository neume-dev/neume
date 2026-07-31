# Bundled package activation

This page specifies the executable application-activation matrix. It records
which public stages are required, which fixtures cross them, and which
application owns the bundled registry.

## Application owner

`neume_app::ApplicationCompositionRoot` is the single generic root type.
`neume-standard` installs the repository's bundled packages into that root,
freezes a deterministic `RegistrySnapshot`, and injects structural
realization boundaries into `neume-dsl`. The language crate does not install
musical packages by itself.

An embedding application may construct the same root type from different
public `PackageDefinition` values and realization boundaries. The matrix's
`external_echo` fixture exercises that route through `neume-app`.

## Required surfaces

Every matrix fixture executes these surfaces in this order:

| Surface | Required observation |
| --- | --- |
| `parse` | package-importing `.neu` source produces a syntax tree |
| `elaborate` | package components resolve through the frozen registry |
| `denote` | the source projects to a non-empty Panproto schema |
| `transform` | at least one claimed structural action executes |
| `realize` | abstract structure reaches a selected concrete result |
| `schedule` | retained materialization enters the generic scheduler |
| `unparse` | the program produces canonical Neume source |
| `reparse` | canonical source parses and formats idempotently |
| `render` | concrete scheduled events reach an output adapter |
| `inspect` | stable structural and provenance evidence remains queryable |

The machine-readable surface order is
`crates/neume-cli/tests/fixtures/cross_theory_acceptance.json`. The executable
owner is `crates/neume-cli/tests/cross_theory_acceptance.rs`.

## Fixture inventory

| Fixture ID | Bundled package or extension | Tutorial |
| --- | --- | --- |
| `tonal_keyboard` | `org.neume.tonal.western` | [Afterglow](../tutorials/17-tonal-jazz-keyboard/index.md) |
| `satb_counterpoint` | `org.neume.traditions.counterpoint` | [Evening Canticle](../tutorials/18-satb-counterpoint/index.md) |
| `pitch_class_serial` | `org.neume.theory.pitch_class_set_serial` | [Ordered Crossing Lines](../tutorials/13-serial/index.md) |
| `ratio_spectral` | `org.neume.ratio_spectral` | [Inharmonic Breath](../tutorials/14-spectral/index.md) |
| `directional_modal` | `org.neume.theory.directional_modal` | [Directional Yaman](../tutorials/15-directional-yaman/index.md) |
| `cyclic_interlocking` | `org.neume.structure.cyclic_interlocking` | [Bronze Flower](../tutorials/16-cyclic-interlocking/index.md) |
| `external_echo` | test-owned external package | no tradition tutorial |

Each fixture supports all ten surfaces. The current matrix therefore records
70 supported cells and 0 unsupported cells out of 70.

## Related activated surfaces

Not every musical feature needs its own matrix row. A row represents a
contrasting end-to-end package architecture, not a count of traditions.

| Surface | Public owner | Executable tutorial |
| --- | --- | --- |
| bounded Maqam Rast frame and ornaments | `neume-genres`, `neume-core`, `neume-dsl` | [Maqam Rast](../tutorials/11-maqam-rast/index.md) |
| scoped Javanese pathet context | `neume-modal`, `neume-cyclic` | [Javanese gongan](../tutorials/07-javanese-gamelan/index.md) |
| coordinated cyclic transition | `neume-cyclic`, `neume-genres`, `neume-dsl` | [Javanese structural transition](../tutorials/07-javanese-gamelan/03-tempo-density-and-irama.md) |
| continuous pitch gesture | `neume-core`, `neume-output`, `neume-synth` | [Continuous glide](../tutorials/19-continuous-pitch/index.md) |

These tutorials have focused executable tests in `neume-book-tests`. Their
features also pass through ordinary parse and schedule coverage. They do not
inflate the cross-theory matrix by relabeling one shared package architecture
as several independent fixtures.

## Status semantics

`supported` means that the checked-in fixture executed the claimed public path
and its evidence matched the matrix. It does not mean:

- every value admitted by the package has been exhaustively tested;
- every target device can realize every structural value;
- passing software invariants prove musical quality or cultural authenticity;
- the package API is stable during the prerelease.

The workspace is fully prerelease. Public shapes may change through clean
breaking revisions when a more general abstraction is needed.

## Commands

```text
cargo test -p neume-cli --test cross_theory_acceptance
cargo test -p neume-book-tests
```

For the task-oriented workflow, see
[Verify a structural package from source to inspection](../how-to/verify-package-activation.md).
