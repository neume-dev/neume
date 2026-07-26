# neume

neume is a domain-specific language for music composition built around the
[panproto](https://github.com/aaronstevenwhite/panproto) algebraic-data
toolchain. Musical objects can be represented as schemas, composition history
can be versioned, and foreign-language views use grammar-backed structural
parsing rather than regex substitution. The workspace also provides
categorical and algebraic interfaces with finite law checkers. Each check has
an explicit carrier boundary: exhaustive checking of a complete finite carrier
is a proof for that carrier, while a bounded or sampled check is evidence only
for the assignments it enumerates.

Neume is prerelease software. Its language, APIs, schemas, project formats,
and package boundaries may change cleanly without compatibility layers.

A `.neu` file is parsed by a tree-sitter grammar, walked to a typed AST, lowered to a `panproto-schema` Schema, scheduled into a `Pattern<MidiEvent>` per voice, and either rendered offline (MIDI, MusicXML, Reaper RPP, Lilypond, audio WAV) or played live by the built-in synth or any installed CLAP / VST3 plugin. The TUI hosts a session-view live runtime with track strips, scene launching, automation lanes, undo / redo, language-view switching, and strudel-style "currently playing" highlighting that follows the transport tick into the source pane.

This documentation is organised by the [Diátaxis](https://diataxis.fr/) framework:

| Quadrant | Goal | When to read |
| --- | --- | --- |
| [Tutorials](tutorials/index.md) | Learn by building | New to neume; start here |
| [How-to guides](how-to/index.md) | Solve a specific task | You know the basics and need to do *X* |
| [Reference](reference/index.md) | Look up exact behaviour | You need a precise definition |
| [Explanation](explanation/index.md) | Understand why | You want the model, the theory, the trade-offs |

The flagship tutorial walks through the construction of [Microhouse in D Dorian](tutorials/03-microhouse/index.md), the 128-bar piece in [`examples/compositions/microhouse_d_dorian.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu). The full [denotational semantics](explanation/semantics/index.md) is published as a connected sequence of chapters, each following the panproto convention of surface syntax → abstract syntax → semantic domain → interpretation → soundness → what is intentionally not modelled.

## What neume is

A composition language with typed transformations, executable structural
optics, grammar-backed foreign-language bridges, and explicit algebraic
registrations. One-way pattern operations use the `transform` keyword and
typed pattern-transform registry. A registration may carry exhaustive or
explicitly non-exhaustive law evidence; merely implementing a trait or
constructing a `Theory` is not itself a proof.

## What neume is not

A general-purpose music notation editor. The neume *language* is the canonical surface; foreign-language views are projections of the same underlying schema. There is no MusicXML editor, no MIDI piano roll, and no audio multitrack timeline; those are output formats (or future inputs), not the modelling layer.

## Conventions

Throughout the book:

- Inline code is `monospaced`.
- Mathematical notation uses KaTeX: `$\Gamma \vdash e : \tau$` for typing, `$\llbracket e \rrbracket\,\rho$` for the denotation of `e` in environment `\rho`, `$\mathsf{X}$` for syntactic categories, `$\mathbf{X}$` for categorical objects.
- Crate paths are written `neume-<crate>` (hyphenated, matching the workspace member name); module paths use Rust's `::` syntax.
- Cited external work uses pandoc citation syntax (`@author2020short`); the bibliography appears at the end of each chapter that cites.

## License and contributing

Neume is available under the
[MIT License](https://github.com/aaronstevenwhite/neume/blob/main/LICENSE).
The repository lives at <https://github.com/aaronstevenwhite/neume>; see
`CONTRIBUTING.md` there for the contribution workflow.
