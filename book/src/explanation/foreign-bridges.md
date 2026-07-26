# Foreign-language bridges as lenses

A *foreign-language bridge* in neume is a `panproto_lens::Lens` between two schemas: the neume program schema and a foreign-language program schema (Lilypond, ABC, SuperCollider, Csound, Tidal Cycles, Tidal mini-notation). The lens laws guarantee bidirectional information preservation. This chapter explains the design choice and the law-checking discipline.

## In plain terms

When you switch the TUI to Lilypond view and then edit a note, the engine does not translate your edit textually. It parses your edit through Lilypond's real grammar, transforms the result through the inverse lens back into the neume schema, and stores the updated schema. The next render rebuilds Lilypond text from the schema; if you switch back to neume view, the canonical `.neu` source reflects the edit.

The lens laws (GetPut, PutGet, PutPut from @foster2007combinators) make this round-trip well-defined. Without them, the foreign-view edit could silently corrupt the program; with them, the corruption is provably absent (modulo declared *complement* slots).

## The lens model

For two sorts (categories of schemas) $A$ and $B$, an *asymmetric lens* from $A$ to $B$ is a pair of functions

$$
\mathsf{get} : A \to B, \qquad \mathsf{put} : A \times B \to A
$$

satisfying:

- **GetPut**: $\forall s \in A.\ \mathsf{put}(s, \mathsf{get}(s)) = s$.
- **PutGet**: $\forall s \in A, v \in B.\ \mathsf{get}(\mathsf{put}(s, v)) = v$.
- **PutPut**: $\forall s \in A, v_1, v_2 \in B.\ \mathsf{put}(\mathsf{put}(s, v_1), v_2) = \mathsf{put}(s, v_2)$.

GetPut says re-emitting the foreign source from the projection of a neume program does not change the neume program. PutGet says projecting back after a foreign edit recovers the edit. PutPut says two foreign edits compose like one.

In neume, $A$ is `ProgramView` (the canonical hub form: bpm, voices, complement) and $B$ is each foreign language's `ProgramView`-projection. The lens is implemented per-language in [`crates/neume-foreign/src/views/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign/src/views).

## The complement

A lens cannot represent everything: some neume information has no Lilypond counterpart. The lens carries that information through as a *complement*: a side-channel attached to the lens output that the foreign-language tooling ignores but the inverse lens reads back.

For Lilypond: transform chains on a voice (e.g. `|> humanize(4, 3) |> swing(7, 16)`) become `\neumeExpression "..."` sentinels inside the music block. Lilypond renderers skip the sentinels; the inverse lens parses them back into AST transform chains.

For ABC: bus assignments and transform chains ride through as `% ...` comment lines. The complement is the set of comment lines the lens emitted; the inverse lens reads them back into the neume schema.

For Tidal: bus assignments ride through as `# bus "..."` control merges. Tidal's runtime would treat them as unknown controls and ignore them; the inverse lens reads them back.

The complement is *not* arbitrary text. Each view declares its complement schema. The view-laws test set in [`crates/neume-foreign/src/views/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/laws.rs) verifies that a complement survives a round-trip.

## R1 / R2 / R3: the bridge invariants

The bridge code respects three hard invariants stated at the top of [`crates/neume-foreign/src/views/mod.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/mod.rs):

1. **Never pattern-match on foreign source text.** Foreign source is parsed through `Registry::parse` into a `panproto_schema::Schema`; classification, navigation, and extraction all walk that schema. No `str::starts_with("setcps")`, no regex against `.ly` bytes.
2. **Never assemble foreign source by string concatenation.** Foreign emission builds a `SchemaBuilder` and runs it through `pretty_with_protocol`. The grammar's pretty driver is the only component permitted to produce foreign-language byte output.
3. **The single allowed exception is encoding into `literal-value` constraints.** Building a literal-value string (e.g. Haskell-quoting `"foo"` to `\"foo\"`) is encoding into the schema, not parsing a foreign source. Such helpers are small, named, and contained to one function each.

The rules exist because text-level emission is brittle: a missing whitespace, an unescaped quote, or a misordered token breaks the round-trip. Building through the grammar's pretty driver pins the emission to whatever the grammar's authoritative parser would accept.

## Why parse-then-emit beats text substitution

A textual substitution implementation of, say, `swing(7, 16)` in Lilypond would search for `4` (the quarter-note default) and replace with `4.` (a dotted quarter). This fails in dozens of ways:

- It matches `4` inside a chord voicing.
- It matches `4` inside a tempo marking (`\tempo 4 = 122`).
- It matches `4` inside a string literal.
- It matches `4` inside a comment.
- It does not match where Lilypond uses `\times 3/2 { ... }` for triplets.

The grammar-driven implementation walks the parsed AST and finds *every note duration* explicitly. It does not need to anchor on text patterns; it operates on typed AST nodes.

Equivalently: text substitution is a partial function that breaks on any input outside its assumptions; AST traversal is a total function over the grammar's language.

## Bidirectionality and the lens algebra

Lenses compose. If $\ell_1 : A \leftrightarrow B$ and $\ell_2 : B \leftrightarrow C$ are lenses satisfying GetPut / PutGet / PutPut, then their composition $\ell_2 \circ \ell_1 : A \leftrightarrow C$ also satisfies them. This is the *lens category* result from @foster2007combinators.

For neume: the chain *neume schema $\to$ ProgramView $\to$ Lilypond ProgramView $\to$ Lilypond text $\to$ parsed Lilypond AST $\to$ Lilypond ProgramView $\to$ ProgramView $\to$ neume schema* is a composition of lenses. The whole chain satisfies the lens laws because each link does. The view-laws property tests verify this empirically on randomised inputs.

## Tidal mini-notation as a documented lossy projection

The TidalMini view is *not* a complete lens. The grammar has no comment carrier; only one voice's mini-string survives the round-trip; bus, bpm, multi-voice information are lost.

This is documented behaviour. The view-laws test set excludes TidalMini from the `parse(emit(pv)) == pv` claim and verifies only the *single-voice* identity (a one-voice ProgramView round-trips through TidalMini exactly). For multi-voice ProgramViews, the dropped voices are reported through a `TruncationDiagnostic`.

In categorical terms: the TidalMini lens is a *partial* projection rather than a full lens. The TUI surfaces this distinction by showing a warning banner when you switch to TidalMini view on a multi-voice program.

## Implementation map

| Language | View module | Schema bridge module | Test fixture |
| --- | --- | --- | --- |
| Lilypond | [`views/lilypond_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/lilypond_view.rs) | [`bridges/lilypond.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/lilypond.rs) + [`bridges/lilypond_emit.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/lilypond_emit.rs) | `lilypond_pretty_handbuilt.rs` |
| ABC | [`views/abc_view.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/abc_view.rs) | [`bridges/abc.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/abc.rs) | (in `e2e_translation.rs`) |
| SuperCollider | `views/supercollider_view.rs` | `bridges/supercollider.rs` | (in `e2e_translation.rs`) |
| Csound | `views/csound_view.rs` | `bridges/csound.rs` | (in `e2e_translation.rs`) |
| Tidal | `views/tidal_view.rs` | [`bridges/tidal_full.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/bridges/tidal_full.rs) + `bridges/tidal_controls.rs` | `e2e_translation.rs` |
| TidalMini | `views/tidal_mini_view.rs` | `bridges/tidal_mini.rs` | `e2e_translation.rs` |

## See also

- [Reference: foreign-language bridges](../reference/foreign-languages.md) for the user surface.
- [Explanation: semantics: cross-language bridges](./semantics/09-bridges.md) for the formal treatment.
- [Tutorial: switching language views](../tutorials/04-language-views.md) for a worked example.
- @foster2007combinators for the lens-law foundation.
