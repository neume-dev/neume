# Explanation

The reference tells you what a feature does; the explanation chapters tell you *why*, *how it fits the whole*, and *what model it implements*. Read these when you want to understand the design, when you want the categorical / algebraic justification, or when you want to know what the trade-offs were.

Each chapter follows the panproto convention of opening with an *In plain terms* section that any reader can follow, then moving into the formal treatment for readers who want the rigor.

## Map

| Chapter | What you will understand |
| --- | --- |
| [Architecture](./architecture.md) | The current source-to-sound dataflow and the structural compilation boundary being introduced before materialization. |
| [Theory-indexed musical structure](./generalized-musical-structure.md) | Why diagrams, regions, typed transforms, correspondences, and realization form a tradition-neutral kernel with tradition-rich packages. |
| [Why panproto?](./why-panproto.md) | What changes when every musical object is a panproto Schema rather than a hand-rolled data type. |
| [Arrangement vs session](./arrangement-vs-session.md) | The two ways a `.neu` file can describe a piece, and when to choose each. |
| [Ergonomic syntax and explicit core](./ergonomic-surface.md) | Why concise authoring forms lower to explicit routing and lens operations without discarding registry-backed abstractions. |
| [Scheduling and real-time safety](./scheduling-and-rt-safety.md) | How the engine pumps audio blocks at 48 kHz without allocating on the audio thread. |
| [Foreign-language bridges as lenses](./foreign-bridges.md) | Why translation between neume and Lilypond / ABC / SuperCollider / Csound / Tidal is bidirectional with information preservation. |
| [Playback highlighting](./playback-highlighting.md) | The strudel-style per-token highlight system: how it tracks source locations through every language view. |
| [Recipe sections, projections, and realization lifts](./recipe-fibration.md) | The legacy section/merge laws and the stronger morphism-level lift abstraction. |
| [Genre merge algebra](./genre-pushout.md) | The certified default-identity merge laws, conflict policies, and their limits. |
| [Composition history and merge](./composition-history.md) | The panproto-vcs facade: versioning music as schemas, three-way merge, blame. |
| [Olog projection](./olog-projection.md) | Spivak ologs as the categorical knowledge graph of the workspace registry. |
| [Free hierarchy and reductions](./free-hierarchy.md) | The free-algebra `FreeHierarchy<E>` and the GTTM / Schenkerian / Narmour reductions that consume it. |
| [Effect monad and handlers](./effect-monad.md) | The algebraic-effects monad that underlies the unified DSL evaluator. |
| [Representing musical traditions](./representing-traditions.md) | Why registry-backed models share lawful abstractions while keeping provenance, cultural distinctions, and limitations explicit. |
| [Denotational semantics](./semantics/index.md) | The formal denotational story, organised across eleven chapters. |

## Conventions

- Math notation uses KaTeX. `$\Gamma \vdash e : \tau$` is the typing judgement, `$\llbracket e \rrbracket\,\rho$` is the denotation of `e` in environment `$\rho$`, `$\mathsf{X}$` is the syntactic category `X`, `$\mathbf{X}$` is the categorical object `X` (`$\mathbf{Sch}$` for the category of schemas, `$\mathbf{CwF}$` for categories with families, etc.).
- Citations follow pandoc syntax: `@author2020short` becomes a parenthetical reference rendered by the `mdbook-bib` preprocessor.
- *In plain terms* sections are opt-in: they let a reader without category-theoretic background follow the chapter; the formal section after gives the rigor.

## See also

- [Tutorials](../tutorials/index.md) for worked examples.
- [Reference](../reference/index.md) for exact specifications.
- [How-to guides](../how-to/index.md) for task recipes.
