# Patterns and events

The pattern type and the mini-notation interpretation.

## Surface

Mini-notation strings (see [Reference: mini-notation](../../reference/mini-notation.md)):

$$
\mathsf{Mini} ::= \mathsf{Token}\,(\mathsf{Token})^*
$$

where

$$
\mathsf{Token} ::= \mathsf{Word} \mid \tilde{}\, \mid \mathsf{Token}*N \mid \mathsf{Token}/N \mid [\mathsf{Token}\,\ldots]
$$

`Word` is a drum alias (`bd`, `hh`, ...), an integer (a MIDI pitch), or a pitched note (`c4`, `Bb-1`).

## Abstract syntax

```rust
pub enum MiniNode {
    Event(u8),                              // pitched: bd -> 36, c4 -> 60
    Rest,                                   // ~
    Repeat(Box<MiniNode>, u32),             // a*N
    Slow(Box<MiniNode>, u32),               // a/N
    Group(Vec<MiniNode>),                   // [a b c]
    Sequence(Vec<MiniNode>),                // top-level a b c
}
```

The full AST is in [`crates/neume-dsl/src/mini.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/mini.rs).

## Semantic domain

$$
\mathsf{Pattern}\,\mathsf{MidiEvent} = ([\mathsf{MidiEvent}], \mathsf{Tick})
$$

a list of events sorted by start tick, plus a total span.

## Interpretation

The mini interpretation is parameterised by the *slot duration* (how much of a bar each top-level token consumes) and the *base channel* (channel 10 for drums, the bus's channel otherwise).

$$
\llbracket \cdot \rrbracket_{\mathsf{mini}} : \mathsf{Mini} \to \mathsf{Tick} \to \mathsf{Pattern}\,\mathsf{MidiEvent}.
$$

For a top-level sequence $[t_1, t_2, \ldots, t_n]$ over a span $S$, the slot is $S/n$:

$$
\llbracket t_1\,t_2\,\ldots\,t_n \rrbracket_{\mathsf{mini}}\,S = \bigcup_{i=1}^{n} \mathrm{shift}(\llbracket t_i \rrbracket_{\mathsf{mini}}\,(S/n),\ (i-1) \cdot S/n)
$$

where $\mathrm{shift}(p, k)$ shifts every event's start tick by $k$.

For atomic tokens:

$$
\begin{aligned}
\llbracket \mathsf{Word}(w) \rrbracket_{\mathsf{mini}}\,d &= [(0, d, \mathsf{resolve}(w), 100, \mathsf{ch})] \\
\llbracket \tilde{} \rrbracket_{\mathsf{mini}}\,d &= [] \\
\llbracket t*N \rrbracket_{\mathsf{mini}}\,d &= \bigcup_{i=0}^{N-1} \mathrm{shift}(\llbracket t \rrbracket_{\mathsf{mini}}\,(d/N),\ i \cdot d/N) \\
\llbracket t/N \rrbracket_{\mathsf{mini}}\,d &= \llbracket t \rrbracket_{\mathsf{mini}}\,(N \cdot d) \\
\llbracket [t_1, \ldots, t_k] \rrbracket_{\mathsf{mini}}\,d &= \bigcup_{i=1}^{k} \mathrm{shift}(\llbracket t_i \rrbracket_{\mathsf{mini}}\,(d/k),\ (i-1) \cdot d/k)
\end{aligned}
$$

Where $\mathsf{resolve}(w)$ resolves a word to a MIDI pitch (the drum alias table or the pitched-note formula).

The whole-bar interpretation is:

$$
\llbracket m \rrbracket_{\mathsf{mini\_bar}} = \llbracket m \rrbracket_{\mathsf{mini}}\,\mathrm{BAR}.
$$

## Sequential composition

The DSL operator `>>`:

$$
\llbracket p_1 \mathsf{>>} p_2 \rrbracket = (\mathrm{events}_1 \cup \mathrm{shift}(\mathrm{events}_2, \mathrm{span}_1),\ \mathrm{span}_1 + \mathrm{span}_2).
$$

This is associative with identity $\mathsf{empty} = ([], 0)$.
$(\mathsf{Pat}, \cdot, \mathsf{empty})$ is a monoid over the declared finite
pattern carrier.

## Parallel stack

The DSL operator `||`:

$$
\llbracket p_1 \mathsf{||} p_2 \rrbracket = (\mathrm{events}_1 \cup \mathrm{events}_2,\ \max(\mathrm{span}_1, \mathrm{span}_2)).
$$

After canonical event ordering, this operation is associative and commutative,
with $\mathsf{empty}$ as its identity.
$(\mathsf{Pat}, \otimes, \mathsf{empty})$ is therefore a commutative monoid
under that equality.

## The interchange law

For four patterns $a, b, c, d$:

$$
(a \otimes b) \cdot (c \otimes d) = (a \cdot c) \otimes (b \cdot d)
$$

This holds modulo span-padding: when $\mathrm{span}(a) = \mathrm{span}(b)$ and $\mathrm{span}(c) = \mathrm{span}(d)$. When spans differ, the schedule pass pads the shorter side with empty span; the interchange holds for the padded version.

This conditional interchange relates two monoid operations. It does not by
itself make patterns a monoidal category: the implementation has not supplied
a category whose morphism composition is one of these pattern-building
operations. Neume therefore claims two checked pattern algebras plus the
equal-span/padded interchange property, not a categorical structure.

## Soundness

The mini parser in [`crates/neume-dsl/src/mini.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/mini.rs) implements the interpretation. Equality of denotations is tested by event-by-event comparison after sorting.

The proptest harness verifies:

- $\llbracket m_1\,m_2 \rrbracket_{\mathsf{mini}}\,d = \llbracket m_1 \rrbracket_{\mathsf{mini}}\,(d/2) \cup \mathrm{shift}(\llbracket m_2 \rrbracket_{\mathsf{mini}}\,(d/2),\ d/2)$ for any pair.
- Repeat: $\llbracket t*N \rrbracket$ has $N$ events from a single-event $t$.
- Slow: $\llbracket t/N \rrbracket$ has the same events as $t$ but with $N$-times-larger span.

## What is intentionally not modelled

- **Lazy patterns**: Tidal's `Pattern a = Arc -> [Event a]` is lazy: an infinite pattern is a function whose arc is queried at evaluation time. Neume's pattern is *eager*: the whole bar is materialised at mini parse. The trade-off is simpler debugging at the cost of lazy infinite-cycle rotation.
- **Continuous-value patterns**: Tidal supports patterns of continuous values (CC streams). Neume's pattern is discrete events; continuous-value parameters go through the separate `ParamRuntime`.
- **Random-access patterns**: Tidal's `iter` and `shift` operate on lazy patterns; the eager equivalent is the `delay(N)` and `repeat(N)` transforms, which work but cost more.

## See also

- [Reference: mini-notation](../../reference/mini-notation.md)
- [Reference: composition operators](../../reference/composition-operators.md)
- Implementation: [`crates/neume-dsl/src/mini.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/mini.rs), [`crates/neume-core/src/pattern.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-core/src/pattern.rs).
