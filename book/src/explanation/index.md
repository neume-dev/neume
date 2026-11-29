# Explanation

What happens between a line of source and the note you hear? The
[architecture](./architecture.md) follows that path. Read the chapters
below to see how Neume represents structure, decides what to play,
and records the choice. The formal semantics give the evaluation
rules when you need their exact meaning.

## Map

| Chapter | What you will understand |
| --- | --- |
| [Architecture](./architecture.md) | The path from source through structural compilation and materialization to sound. |
| [How the book groups concepts](./documentation-graph.md) | How prerequisites and shared workflows determine which concepts belong on one reference page. |
| [Theory-indexed musical structure](./generalized-musical-structure.md) | Why diagrams, regions, typed transforms, correspondences, and realization form a tradition-neutral kernel with tradition-rich packages. |
| [Theory-indexed diagrams and explicit context](./theory-indexed-diagrams.md) | How implemented theory/model/context scope, typed hypergraphs, regions, stable identity, and construction invariants prevent accidental semantic mixing. |
| [Analysis is not material](./analysis-and-material.md) | Why zero or more provenance-bearing interpretations can coexist without owning or mutating their subject. |
| [Transform classes and free typed terms](./typed-transform-terms.md) | How qualified sorts, conservative evaluation profiles, generic term syntax, focus laws, and traces describe transformations before evaluation. |
| [Correspondence and changing cardinality](./correspondences-and-cardinality.md) | Why identity continuity is a labelled relation that supports continuation, split, merge, entry, and exit. |
| [Realization: feasibility, preference, and materialization](./realization-boundary.md) | How hard feasibility, soft policy, global choice, evidence, and event materialization remain separate boundaries. |
| [Verification scopes and claim boundaries](./verification-limits.md) | What types, constructors, property tests, finite law checks, round trips, and cultural review can and cannot establish. |
| [Why Panproto?](./why-panproto.md) | Why native Rust carriers cross an explicit structural interchange boundary for schemas, views, history, and checking. |
| [Arrangement vs session](./arrangement-vs-session.md) | The two ways a `.neu` file can describe a piece, and when to choose each. |
| [Ergonomic syntax and explicit core](./ergonomic-surface.md) | Why concise authoring forms lower to explicit routing and transform operations without discarding registry-backed abstractions. |
| [Why activation is a ten-stage claim](./activation-contract.md) | Why registration alone is insufficient and how the 70-cell executable gate protects the complete application path. |
| [Scheduling and real-time safety](./scheduling-and-rt-safety.md) | How the engine pumps audio blocks at 48 kHz without allocating on the audio thread. |
| [Audio clock domains](./audio-clock-domains.md) | How the output callback advances transport and how input stays aligned across device clocks. |
| [Foreign-language bridges as lenses](./foreign-bridges.md) | Why translation between neume and Lilypond / ABC / SuperCollider / Csound / Tidal is bidirectional with information preservation. |
| [Playback highlighting](./playback-highlighting.md) | The strudel-style per-token highlight system: how it tracks source locations through every language view. |
| [Recipe sections, projections, and realization lifts](./recipe-section-merge.md) | The section/merge laws and the distinct stronger morphism-level lift abstraction. |
| [Genre merge algebra](./genre-merge.md) | The default-mediated merge laws, fixed-carrier monoid evidence, conflict policies, and the reason this is not a categorical pushout. |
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
