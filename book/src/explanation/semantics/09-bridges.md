# Cross-language bridges

A bridge between neume and a foreign DSL (Lilypond, ABC, SuperCollider, Csound, Tidal, TidalMini) is a `panproto-lens::Lens` between two parsed schemas. The view layer's translation is the lens applied to a `ProgramView` value.

## Surface

In the TUI, a *language view switch* is the user pressing Alt-Shift-V and choosing a destination view from the picker. Editing in the foreign view triggers the inverse lens on save.

Programmatically, each foreign view module exposes:

```rust,ignore
pub fn parse(src: &str) -> Result<ProgramView, LanguageError>;
pub fn emit(pv: &ProgramView) -> Result<String, LanguageError>;
```

## Abstract syntax

A *foreign view* is a triple:

```rust,ignore
pub struct ProgramView {
    pub bpm: Option<u32>,
    pub voices: Vec<VoiceView>,
    pub complement: Vec<String>,
}
```

The `complement` is the lens's side-channel: information the foreign language cannot natively represent (e.g. transform chains in Lilypond, bus assignments in ABC).

## Semantic domain

Let $\mathbf{Sch}_{\mathrm{neume}}$ be the category of neume program schemas; let $\mathbf{Sch}_X$ be the category of $X$-language schemas (one for each $X \in \{\mathrm{lily}, \mathrm{abc}, \mathrm{sc}, \mathrm{csound}, \mathrm{tidal}, \mathrm{tidalmini}\}$).

A bridge is a lens with complement:

$$
\mathsf{Bridge}_X : \mathbf{Sch}_{\mathrm{neume}} \times \mathsf{Complement}_X \leftrightarrow \mathbf{Sch}_X \times \mathsf{Complement}_X.
$$

The lens laws hold over the product type: $\mathsf{get}$ and $\mathsf{put}$ preserve the complement.

## Interpretation

For language $X$, the `parse` and `emit` functions denote $\mathsf{put}$ and $\mathsf{get}$ respectively:

$$
\mathsf{get}_X(\mathsf{ProgramView}\,(\mathit{bpm}, \mathit{voices}, c)) = \mathsf{ProgramView}\,(\mathit{bpm}, \mathit{voices}', c)
$$

where $\mathit{voices}'$ are the foreign-language projections of the neume voices, and $c$ is unchanged (the complement rides through).

Symmetrically:

$$
\mathsf{put}_X(\mathsf{ProgramView}\,(\mathit{bpm}, \mathit{voices}, c), \mathit{new\_view}) = \mathsf{ProgramView}\,(\mathit{new\_view}.\mathit{bpm}, \mathit{voices}'', c)
$$

where $\mathit{voices}''$ are the back-projection of the new foreign voices.

## The round-trip laws

For each bridge $X$:

$$
\begin{aligned}
\text{(GetPut)}\quad &\mathsf{put}_X(s, \mathsf{get}_X(s)) = s \\
\text{(PutGet)}\quad &\mathsf{get}_X(\mathsf{put}_X(s, v)) = v \\
\text{(PutPut)}\quad &\mathsf{put}_X(\mathsf{put}_X(s, v_1), v_2) = \mathsf{put}_X(s, v_2)
\end{aligned}
$$

The proptest harness at [`crates/neume-foreign/src/views/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/laws.rs) verifies these on randomised `ProgramView` inputs for each $X \in \{\mathrm{lily}, \mathrm{abc}, \mathrm{sc}, \mathrm{csound}, \mathrm{tidal}\}$.

`TidalMini` is the documented lossy projection: the laws hold only for *single-voice* `ProgramView`s, since the grammar has no comment carrier to round-trip multiple voices.

## Lens composition

The category $\mathbf{Sch}_{\mathrm{lang}}$ of all language schemas has each pair of languages connected by a bridge lens. Going from language $X$ to language $Y$ composes through neume:

$$
\mathsf{Bridge}_{X \to Y} = \mathsf{Bridge}_Y \circ \mathsf{Bridge}_X^{-1}.
$$

Because lens composition is associative and lawful, the round-trip $X \to Y \to X$ is the identity on the subset of $\mathbf{Sch}_X$ that bridges through neume without information loss.

## The bridge invariants (R1, R2, R3)

The implementation respects three discipline rules ([Explanation: foreign bridges](../foreign-bridges.md) lists them):

1. **Never pattern-match foreign text.** All bridge code walks the parsed Schema.
2. **Never assemble foreign text by concatenation.** All emission goes through the grammar's pretty driver.
3. **The single exception is encoding into literal-value constraints.**

These are not formal axioms; they are engineering discipline. Violating them would not break the lens laws *in principle*, but would make the implementation brittle in practice.

## Soundness

The bridges are implemented as functions over `panproto-schema::Schema` values (built by `SchemaBuilder`); the schema is then emitted through `panproto-parse::pretty_with_protocol` against the foreign grammar. The proptest law harness uses fixture `ProgramView`s; the lens-law tests on random inputs verify the rounded-tripping property.

The cross-language test set at [`crates/neume-foreign/tests/e2e_translation.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/tests/e2e_translation.rs) runs every (lossless-pair) round-trip on the bundled example fixtures.

## What is intentionally not modelled

- **Performance discipline at the lens level**: each bridge re-parses the foreign source on each `put` call. This is wasteful when many small edits happen in sequence; a future optimisation would carry incremental parse state. The current implementation re-parses; the lens laws still hold.
- **Symmetric-lens framing**: bridges are asymmetric; the complement lives on the destination side. Symmetric lenses (where both source and destination have complements) would handle bridges where neither language can fully represent the other.
- **Lossy bridges that aren't documented as lossy**: every bridge currently claims either "fully lossless" or "documented lossy projection" (TidalMini). A bridge that is *partially* lossy (loses some information through some operations) would need richer law statements.

## See also

- [Reference: foreign-language bridges](../../reference/foreign-languages.md)
- [Foreign bridges as lenses](../foreign-bridges.md)
- [Lenses and round-trip laws](./06-transforms-and-optics.md)
- Implementation: [`crates/neume-foreign/src/views/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign/src/views).
