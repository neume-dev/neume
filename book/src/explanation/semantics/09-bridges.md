# Cross-language bridges

A grammar-backed bridge between neume and a foreign DSL resolves an exact
Panproto `Protolens` descriptor between parsed schemas. The runtime keeps
grammar, source-syntax, and semantic-`ProgramView` evidence separate because
success at one layer does not imply success at the others.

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

`complement` records program structure outside the selected musical view. The
full ABC, Lilypond, SuperCollider, Csound, and Tidal views serialize each
single-line complement entry into a grammar-parsed structural carrier. That
carrier preserves the entry for the inverse bridge, but it does not execute in
the foreign runtime. Multiline entries are rejected because they cannot remain
one carrier node.

This serialized complement differs from the stateful TidalMini complement.
Bare Tidal mini-notation has nowhere to store program state, so
`TidalMiniProjection` retains a typed complement outside the visible source
while one pattern is edited.

## Native music and structural carriers

Full foreign views combine two independently parsed projections:

1. Native notes, rests, durations, pitches, tempo, and pattern connections are
   the sole authority for the selected musical body.
2. Content-free voice sentinels retain Neume identity and routing metadata,
   and complement carriers retain unselected program state.

A voice sentinel has an empty body, for example
`@neume voice bass on synth = ""`. The inverse bridge never reads notes from
that body. It reconstructs notes from the native ABC tune, Lilypond block,
SuperCollider pattern, Csound score, or Tidal connection. Where a native name
or bus representation exists, it must agree with the carrier. This prevents a
stale comment from overriding a real native edit.

## Semantic domain

Let $\mathsf{Sch}_{\mathrm{neume}}$ be the carrier of neume program schemas
and $\mathsf{Sch}_X$ the carrier of schemas for language $X$. This notation
does not assert that the runtime has registered complete categories of every
such schema.

A bridge is a partial lens on a selected semantic domain:

$$
\mathsf{Bridge}_X : \mathsf{Sch}_{\mathrm{neume}} \leftrightarrow \mathsf{Sch}_X + \mathsf{Error}.
$$

Where the registered evidence reports a positive law result, the lens laws
hold over the named checked corpus and equivalence relation. The certificate
does not quantify over every possible source accepted by the grammar.

## Interpretation

For language $X$, the `parse` and `emit` functions denote $\mathsf{put}$ and $\mathsf{get}$ respectively:

$$
\mathsf{get}_X(\mathsf{ProgramView}\,(\mathit{bpm}, \mathit{voices}, c)) = \mathsf{ProgramView}\,(\mathit{bpm}, \mathit{voices}', c)
$$

where $\mathit{voices}'$ are executable foreign-language projections of the
Neume voices. The operation emits $c$ as inert structural carriers. It returns
an error when a voice body has no native representation in the target, a
carrier identity is invalid, or a complement entry cannot fit safely in one
carrier node.

Symmetrically:

$$
\mathsf{put}_X(\mathsf{ProgramView}\,(\mathit{bpm}, \mathit{voices}, c), \mathit{new\_view}) = \mathsf{ProgramView}\,(\mathit{new\_view}.\mathit{bpm}, \mathit{voices}'', c)
$$

where $\mathit{voices}''$ are the back-projection of supported native foreign
structures. The native music supplies every reconstructed body. Structural
carriers supply identity, routing metadata, and the unchanged complement.

## The round-trip laws

For each bridge $X$:

$$
\begin{aligned}
\text{(GetPut)}\quad &\mathsf{put}_X(s, \mathsf{get}_X(s)) = s \\
\text{(PutGet)}\quad &\mathsf{get}_X(\mathsf{put}_X(s, v)) = v \\
\text{(PutPut)}\quad &\mathsf{put}_X(\mathsf{put}_X(s, v_1), v_2) = \mathsf{put}_X(s, v_2)
\end{aligned}
$$

The registered evidence records three different results:

- Panproto grammar-law witnesses are positive for every registered grammar.
  ABC and full Tidal include schema-driven canonical repairs for Panproto's
  beam-boundary and Haskell-application defects.
- Operational parse/emit preserves the bytes in the named grammar corpus for
  all registered grammar languages.
- Semantic `ProgramView` round trips are positive on the named executable
  common-subset corpus. TidalMini carries metadata and additional voices in a
  separately checked typed state complement.
- Full-view tests separately check that one-line program complements survive
  grammar-parsed carriers, that voice carriers contain no music, and that
  multiline carrier payloads fail.
- Dedicated MusicXML, SMF, and Scala codecs check typed structural views
  independently of Panproto grammar optics. Each reports notation limits and
  current implementation losses in separate evidence fields.

These results are deliberately not collapsed into a blanket “all bridges are
lossless lenses” statement.

## Composing supported bridge paths

Going from language $X$ to language $Y$ composes operationally through neume:

$$
\mathsf{Bridge}_{X \to Y} = \mathsf{Bridge}_Y \circ \mathsf{Bridge}_X^{-1}.
$$

For a path whose individual capabilities all carry positive evidence under a
compatible equivalence, composition inherits the corresponding law on that
checked domain. A path containing a recorded counterexample is not promoted
to a lawful lens by routing it through neume.

## The bridge invariants (R1, R2, R3)

The implementation respects three discipline rules ([Explanation: foreign bridges](../foreign-bridges.md) lists them):

1. **Never pattern-match foreign text.** All bridge code walks the parsed Schema.
2. **Never assemble foreign text by concatenation.** All emission goes through the grammar's pretty driver.
3. **The single exception is encoding into literal-value constraints.**

These are not formal axioms; they are engineering discipline. Violating them would not break the lens laws *in principle*, but would make the implementation brittle in practice.

## Soundness

The bridges operate on `panproto-schema::Schema` values. Grammar bridges emit
through `panproto-parse::pretty_with_protocol`; dedicated structural bridges
use their format codec and then reparse the result. `Registry` rejects absent,
stale, or mismatched optic and capability evidence before exposing either
bridge. The evidence names its corpus, case count or counterexample, and exact
equivalence relation.

The cross-language test set at [`crates/neume-foreign/tests/e2e_translation.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/tests/e2e_translation.rs) runs every full-language pair on the executable common subset. It checks native pitch edits, content-free identity carriers, complement retention, multiline-carrier rejection, and explicit rejection outside the native musical subset.

## What is intentionally not modelled

- **Incremental editing as an optic claim**: the TUI retains a tree-sitter
  tree and schema-derived span projection across foreign edits. Stable local
  token edits reuse unaffected projections, while structural edits fall back
  to the complete schema walkers. This changes editor work, not the registered
  optic corpus or equivalence relation.
- **Symmetric-lens framing**: the current full views serialize one
  `ProgramView` complement into the target source. They do not model
  independent source-side and target-side complements. Symmetric lenses would
  be needed when both languages have distinct unselected state that must
  survive edits.
- **Layer-specific representation**: TidalMini source displays one pattern,
  while its state-based complement preserves additional voices and program
  metadata outside the source. Full views instead place content-free voice
  identity and one-line program complement in grammar-parsed target carriers.
  ABC's beam-boundary repair and full Tidal's Haskell-application repair are
  part of the canonical grammar section and have positive evidence.

## See also

- [Reference: foreign-language bridges](../../reference/foreign-languages.md)
- [Foreign bridges as lenses](../foreign-bridges.md)
- [Lenses and round-trip laws](./06-transforms-and-optics.md)
- Implementation: [`crates/neume-foreign/src/views/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign/src/views).
