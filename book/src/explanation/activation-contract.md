# Why activation is a ten-stage claim

## In plain terms

A package is not active merely because its Rust crate compiles. A composer
needs to import its vocabulary, transform its values, ask for a concrete
result, hear or export that result, and inspect why it exists. Neume therefore
uses one end-to-end activation contract with ten observable stages.

The complete gate currently covers seven contrasting fixtures. Every fixture
passes every stage, producing 70 supported cells and 0 unsupported cells out
of 70.

## Registration is necessary but insufficient

A `PackageDefinition` proves that a contract and its implementations agree.
It checks stable component keys, input and output sorts, dependencies,
capabilities, provenance, modeling limits, and categorical evidence. That is
the correct package-local boundary.

Registration alone cannot prove that an application installed the package,
that the source language can resolve its notation, or that selected material
survives scheduling and inspection. Those are composition claims spanning
several crates.

## The ten stages form one evidence chain

```mermaid
flowchart LR
    P["parse"] --> E["elaborate"]
    E --> D["denote"]
    E --> T["transform"]
    T --> R["realize"]
    R --> S["schedule"]
    P --> U["unparse"]
    U --> Q["reparse"]
    S --> O["render"]
    R --> I["inspect"]
    S --> I
```

The diagram has two branches because canonical source and concrete playback
are different observations of one program. Unparse and reparse protect
editable source. Realize and schedule protect sounding material. Denotation
protects structural views. Inspection joins selected structure with the
concrete result and its provenance.

Dropping any one stage leaves a realistic false positive:

- parse without elaborate can accept names that no registry provides;
- elaborate without transform can install a component that never executes;
- realize without schedule can select material that no playback path consumes;
- render without inspect can produce notes whose origin is unknowable;
- unparse without reparse can emit source the language cannot read.

## The application composition root is explicit

`neume-dsl` is intentionally unable to choose a default set of traditions.
The CLI application owns that choice. It installs bundled
`PackageDefinition` values, freezes one registry snapshot, and supplies
realization boundaries to the otherwise generic language pipeline.

This separation keeps the universal crates open. The parser recognizes
package forms without recognizing tonal, serial, spectral, modal, or cyclic
package names. The scheduler consumes materialization plans without deciding
which musical theory produced them.

The external fixture is the critical counterexample. It crosses the same ten
stages with an application-owned package. If a new bundled feature only works
after a package-name branch is added to a universal crate, the external row
will not prove that design general.

## Why seven rows are enough for this gate

The fixtures are architecture contrasts:

- tonal keyboard search uses symbolic harmony and global voicing;
- SATB counterpoint uses anchored multi-voice constraint search;
- serial realization preserves ordered pitch-class identity;
- spectral realization preserves exact ratios across lossy approximation;
- directional modal realization preserves movement and register;
- cyclic realization assigns complementary ensemble roles globally;
- external echo proves the extension seam is public.

Maqam, Javanese, and continuous-pitch tutorials add important musical and
target behavior, but they reuse these structural seams or focused carriers.
They receive dedicated executable documentation rather than redundant matrix
rows.

## What 70 of 70 establishes

The matrix establishes that each checked fixture can traverse the public
application pipeline and leave evidence at every stage. Its JSON file is
compared with a runtime execution ledger, so prose cannot declare a cell
supported on its own.

It does not prove universal musical expressiveness, cultural adequacy,
perceptual quality, or compatibility with every device. Those claims require
different evidence. It also does not freeze APIs. Neume is fully prerelease,
so a better general model should replace a weaker one through a clean breaking
change and an updated matrix.

## Why tutorials have another test layer

The matrix uses compact fixtures to isolate architecture. Tutorials use
complete compositions and listening targets. Their tests can therefore check
musical invariants that the matrix intentionally omits: exact row order,
spectral ratio error, modal contour, cyclic collision freedom, SATB
correspondence, scoped pathet evidence, or pitch-bend range policy.

Both layers matter:

```text
activation matrix    public path is connected
tutorial contract    documented composition uses it correctly
mdbook test          displayed code compiles independently
```

Together they make documentation part of the implementation contract instead
of a parallel description that can drift.

## Related pages

- [Bundled package activation](../reference/package-activation.md)
- [Verify a structural package from source to inspection](../how-to/verify-package-activation.md)
- [Architecture](./architecture.md)
- [Verification scopes and claim boundaries](./verification-limits.md)
