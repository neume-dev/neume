# Denotational semantics

The neume DSL is given a denotational semantics organised as eleven interconnected chapters. The semantics is in the panproto tradition: each chapter follows the same six-step skeleton, and every layer connects through compositions of semantic functions.

## In plain terms

A *denotational semantics* assigns to every piece of a program a *mathematical value*. The program's meaning is then the value its outermost piece denotes. The chapters that follow give the assignment.

A reader without prior denotational-semantics exposure can think of the chapters as: "what mathematical object does each kind of source-text fragment turn into?".

## Skeleton

Every chapter follows the same six sections:

1. **Surface syntax**: the textual form the user writes, paraphrased into a BNF-style grammar.
2. **Abstract syntax**: the typed AST the walker produces.
3. **Semantic domain**: the mathematical object the semantics maps into.
4. **Interpretation**: the semantic function `$\llbracket \cdot \rrbracket$` and its inductive definition.
5. **Soundness**: the theorems the implementation establishes (typing preservation, semantic invariants, observable equivalences) and the property-test harness that witnesses them.
6. **What is intentionally not modelled**: the corners of the surface that the semantics does not yet cover or deliberately leaves to the implementation.

## Chapter map

| Chapter | Covers |
| --- | --- |
| [Shared notation](./00-shared-notation.md) | Symbols, conventions, judgement forms used across every chapter. |
| [Surface syntax and grammar](./01-syntax.md) | The lexical structure and grammar of `.neu` source. |
| [Semantic domains](./02-domains.md) | The categories and types every interpretation lands in: $\mathbf{Sch}$, $\mathbf{Pat}$, $\mathbf{Lens}$, $\mathbf{Tick}$, $\mathbf{Vel}$. |
| [Expressions](./03-expressions.md) | $\llbracket e \rrbracket\,\rho : \mathsf{Value}$ for every expression form. |
| [Statements](./04-statements.md) | $\llbracket s \rrbracket : \mathsf{Env} \to \mathsf{Env}$ for top-level declarations. |
| [Patterns and events](./05-patterns.md) | The pattern type and the mini-notation semantics. |
| [Transforms, lenses, and round-trip evidence](./06-transforms-and-optics.md) | One-way pattern transforms, certified structural optics, and the GetPut / PutGet / PutPut laws for genuine lenses. |
| [Effect terms and handlers](./07-effects.md) | The nine-family effect signature, free-monad-shaped term, handlers, and current law-evidence boundary. |
| [Schedule and transport](./08-schedule.md) | The semantics of `>>`, `||`, `repeat`, `rest`, `strip`, `fade_in/out`. |
| [Cross-language bridges](./09-bridges.md) | The bridge lens $\mathsf{Bridge} : \mathbf{Sch}_{\mathrm{neume}} \leftrightarrow \mathbf{Sch}_{\mathrm{foreign}}$ for each foreign language. |
| [History and three-way merge](./10-history.md) | Delegated three-way schema merge and the evidence still required for a categorical pushout claim. |

## Conventions

KaTeX is enabled. Mathematical conventions:

- `$\mathsf{X}$` for syntactic categories (`$\mathsf{Expr}$`, `$\mathsf{Stmt}$`, `$\mathsf{Pattern}$`).
- `$\mathbf{X}$` for categorical objects (`$\mathbf{Sch}$`, `$\mathbf{Lens}$`, `$\mathbf{CwF}$`).
- `$\llbracket e \rrbracket\,\rho$` for the denotation of `$e$` in environment `$\rho$`.
- `$\Gamma \vdash e : \tau$` for the typing judgement.
- $\dfrac{\text{premises}}{\text{conclusion}} \quad (\text{rule-name})$ for inference rules.
- $\bot$ for bottom (undefined denotation).
- Greek for environments and contexts: $\rho$ for value environments, $\Gamma$ for typing contexts, $\Theta$ for theory contexts.

Pandoc citation syntax (rendered by `mdbook-bib`): `@author2020short` parenthesizes as `(Author 2020)`.

## Where this connects to the rest of the book

- The [Tutorials](../../tutorials/index.md) walk through the surface in worked examples; the semantics here makes the surface formal.
- The [How-to guides](../../how-to/index.md) are recipes; the semantics tells you what is necessarily true regardless of the recipe.
- The [Reference](../../reference/index.md) enumerates the surface; the semantics gives the meaning.
- The [Explanation prose chapters](../index.md) gloss the design decisions; the semantics gives the mathematics they implement.

## Status

Every chapter below corresponds to code that exists at workspace HEAD. Where the implementation is incomplete relative to the semantics, the gap is called out in that chapter's "What is intentionally not modelled" section. Pull requests that close such gaps should update the chapter alongside the code.
