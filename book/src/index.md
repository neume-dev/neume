# neume

neume is a domain-specific language for music composition that treats every musical object (events, patterns, voices, sections, compositions, albums, genres, lenses, effects) as a *schema* of the underlying [panproto](https://github.com/aaronstevenwhite/panproto) algebraic-data toolchain. Schemas mean composition history is versioned the way git versions source; transformations satisfy mechanically-checked lens laws; cross-language translation to Lilypond, ABC, SuperCollider, Csound, and Tidal Cycles is a real `Lens` between parsed ASTs rather than a string substitution; categorical primitives (groups, group actions, GIS, lattices, operads, monads, comonads, coalgebras, colimits) are first-class objects whose axioms are checked at registration time.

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

A composition language whose every transformation is a `panproto-lens::Lens`, whose every algebra is a `panproto-gat::Theory` with `check_model`-verified axioms, whose every cross-language translation is an AST-to-AST bridge through real grammars (Lilypond, ABC, SuperCollider, Csound, Tidal Cycles), and whose schedules, scores, and arrangements all share the same versioned `panproto-vcs` repository.

## What neume is not

A general-purpose music notation editor. The neume *language* is the canonical surface; foreign-language views are projections of the same underlying schema. There is no MusicXML editor, no MIDI piano roll, and no audio multitrack timeline; those are output formats (or future inputs), not the modelling layer.

## Conventions

Throughout the book:

- Inline code is `monospaced`.
- Mathematical notation uses KaTeX: `$\Gamma \vdash e : \tau$` for typing, `$\llbracket e \rrbracket\,\rho$` for the denotation of `e` in environment `\rho`, `$\mathsf{X}$` for syntactic categories, `$\mathbf{X}$` for categorical objects.
- Crate paths are written `neume-<crate>` (hyphenated, matching the workspace member name); module paths use Rust's `::` syntax.
- Cited external work uses pandoc citation syntax (`@author2020short`); the bibliography appears at the end of each chapter that cites.

## License and contributing

neume is released under the same dual MIT / Apache-2.0 licence as panproto. The repository lives at <https://github.com/aaronstevenwhite/neume>; see `CONTRIBUTING.md` there for the contribution workflow.
