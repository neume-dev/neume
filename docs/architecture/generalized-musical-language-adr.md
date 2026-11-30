# Source, elaboration, and scheduling

A `.neu` file expresses musical relationships and the operations that
produce and present them. The tree-sitter grammar defines the accepted
source forms. The compiler gives those forms meaning under a particular
package registry and source environment. Use the
[grammar reference](../../book/src/reference/grammar.md) and the
[checked scores](../../examples/book) when adding or changing a source form.

## Follow a source value

In the Yaman study, we can follow a drum voice from its definition
to the schedule. The first line requests a built-in percussion target,
and the second asks for the named *theka* punctuation in the active
context. It applies a pattern transform that uses the score's seed.

```neume
percussion tabla = kit :default
voice theka on tabla = punctuation(:theka_teental, strength=0.84) |> humanize(2, 4)
```

The tree-sitter walker builds a `Program` with source spans. The
compiler expands module and macro declarations, resolves names, and
elaborates expressions against the package and transform registries.
The percussion declaration supplies the target and its unpitched
classification. The `punctuation` call retains the identity of the
registered pattern operation. This lets a change to the musical
relationship flow through scheduling, inspection, and export.
[Source example](../../examples/book/hindustani/04-yaman-in-teental.neu) ·
[Ergonomic syntax](../../book/src/explanation/ergonomic-surface.md)

## Match the tool to the representation

| Tool or carrier | What it exposes |
| --- | --- |
| Tree-sitter syntax and typed `Program` | Source structure and locations used in diagnostics, editor highlighting, and formatting |
| `neume fmt` | Canonical source presentation that preserves the supported authoring forms |
| `neume lint` | Source diagnostics and applicable lint fixes |
| `neume expand` | Resolved forms, lowering, and package-qualified operations |
| `ExpandedProgram` and `ElaboratedProgramCodec` | Package-resolved typed semantic values and their structural persistence |
| `neume denote` | Panproto schema projection of source for inspection, history, and olog queries |
| `neume schedule` | Concrete timing, routing, and events, with the evidence retained by traced scheduling available to callers |

A `StructuralRealizationBoundary` lets an application turn elaborated
structural values into named materialization plans. Scheduling combines
these with ordinary pattern expressions. An event in a traced plan can
still refer to the musical entities and realization decisions that
produced it. [Elaboration](../../crates/neume-dsl/src/elaborate.rs) ·
[Elaborated program codec](../../crates/neume-dsl/src/elaborated_program.rs) ·
[Scheduling boundary](../../crates/neume-dsl/src/schedule_boundary.rs)

## Source revisions and effects

Source diagnostics carry locations. The language server uses the same
grammar and compiler for navigation, formatting, completion, and
semantic diagnostics. Native imports resolve through the filesystem.
A portable caller supplies its own bounded source snapshot, which gives
the compiler the paths and text available to the current revision.

A lifecycle hook stages its declared work at the load, save, compile,
or export boundary. Operations that change a live session use the
application command surface. Prepared schedule updates cross from these
control-side operations into the runtime at an explicit activation point.
[Lifecycle hooks](../../book/src/reference/directives.md#lifecycle-hooks) ·
[Language server](../../book/src/reference/language-server.md) ·
[Application control](../../book/src/reference/application-control.md)
