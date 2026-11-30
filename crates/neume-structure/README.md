# neume-structure

Suppose five parts belong to a cycle and each enters at a named
point. We may want to refer to those parts and relationships long
before we assign notes to them. `MusicalDiagram` represents entities
and ordered relations, while `MusicalContext` gives us constraints
such as meter, tuning, and instrumental capabilities. Stable typed
identities let an analysis or a derived result refer back to the
objects it came from.

Use package-defined sorts for the domain values. A chord voicing,
a serial row, and a cyclic role can have different sorts while
using the same diagram and provenance machinery. The crate also
provides region, analysis, correspondence, and derivation carriers.
Its accepted values can cross a checked Panproto boundary through
the separate workspace crate `neume-panproto`.
[Generalized musical structure](../../book/src/explanation/generalized-musical-structure.md) ·
[Structural-system reference](../../book/src/reference/structural-system.md) ·
[Diagram API and examples](src/diagram.rs)

[MIT license](../../LICENSE)
