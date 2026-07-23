# Semantic domains

This chapter defines the targets of the interpretation function. Every other semantics chapter will land in one of these.

## In plain terms

A semantic domain is the *space* a denotation lives in. A pattern's denotation is a list of events; a lens's denotation is a pair of functions; an environment's denotation is a finite map. We use a small set of categorical objects (Set, Sch, Lens, Pat, Genre, Bundle) and a few primitive scalar types (Tick, Pitch, Velocity, Channel).

## Primitive types

$$
\begin{aligned}
\mathsf{Tick}     &= \mathbb{Z} \\
\mathsf{Pitch}    &= \{0, 1, \ldots, 127\} \\
\mathsf{Vel}      &= \{0, 1, \ldots, 127\} \\
\mathsf{Channel}  &= \{0, 1, \ldots, 15\} \\
\mathsf{Bpm}      &= \mathbb{R}_{>0} \\
\mathsf{Bar}      &= \mathbb{Z}_{\ge 0} \\
\end{aligned}
$$

A `MidiEvent` is a tuple:

$$
\mathsf{MidiEvent} = \mathsf{Tick} \times \mathsf{Tick} \times \mathsf{Pitch} \times \mathsf{Vel} \times \mathsf{Channel}.
$$

Read as $(\mathrm{start\_tick}, \mathrm{duration}, \mathrm{pitch}, \mathrm{velocity}, \mathrm{channel})$.

## Patterns

$$
\mathsf{Pattern}\,E = \{\, (\mathrm{events}, \mathrm{span}) \mid \mathrm{events} \in [E],\ \mathrm{span} \in \mathsf{Tick}_{\ge 0},\ \text{events sorted by } \mathrm{start\_tick} \,\}.
$$

A `Pattern<MidiEvent>` is a list of events sorted by start tick, plus an overall span. The span is *not* necessarily $\max_e \mathrm{end\_tick}(e)$: a pattern with $N$ events fitting into one bar has $\mathrm{span} = \mathrm{BAR}$, even when no event lands on the last beat.

The implementation is at [`crates/neume-core/src/pattern.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-core/src/pattern.rs).

## The category $\mathbf{Pat}$

Objects are `Pattern<MidiEvent>` values. Morphisms are pattern-to-pattern functions: lenses ([`crates/neume-lens/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-lens)) plus the structural combinators (`>>`, `||`, `repeat`, `rest`, `strip`).

$\mathbf{Pat}$ has:

- A monoidal structure $(\mathbf{Pat}, \cdot, \mathsf{empty})$ where $\cdot$ is concatenation (`>>`) and $\mathsf{empty}$ is `rest(0)`.
- A parallel composition $(\mathbf{Pat}, \otimes, \mathsf{empty})$ where $\otimes$ is `||` (stack).
- Lenses as the morphism class for transformations.

The associativity, identity, and exchange laws ($(a \otimes b) \cdot (c \otimes d) = (a \cdot c) \otimes (b \cdot d)$) are verified in [`crates/neume-core/tests/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-core/tests) for finite patterns.

## The category $\mathbf{Lens}$

Following @foster2007combinators, a *lens* from $A$ to $B$ is a pair

$$
\ell = (\mathsf{get}, \mathsf{put}), \quad \mathsf{get} : A \to B,\ \mathsf{put} : A \times B \to A
$$

satisfying:

- **GetPut**: $\forall s.\ \mathsf{put}(s, \mathsf{get}(s)) = s$.
- **PutGet**: $\forall s, v.\ \mathsf{get}(\mathsf{put}(s, v)) = v$.
- **PutPut**: $\forall s, v_1, v_2.\ \mathsf{put}(\mathsf{put}(s, v_1), v_2) = \mathsf{put}(s, v_2)$.

$\mathbf{Lens}$ has lenses as morphisms and identity / composition defined componentwise.

In neume, $A$ is typically a pattern (in the lens registry) or a schema (in the foreign-bridge case); $B$ is the same type (registry lenses are endomorphisms) or a foreign schema. See [Lenses and round-trip laws](./06-lenses.md).

## The category $\mathbf{Sch}$

Objects are `panproto_schema::Schema` values: finite categories of typed vertices and edges. Morphisms are `panproto_mig::Migration`s: functorial maps that preserve vertex / edge typing.

$\mathbf{Sch}$ is small (every Schema is finite), so colimits and limits exist. The `panproto-mig` framework provides the colimit / pushout construction directly; `neume_history::merge` uses this for three-way merge (see [History](./10-history.md)).

## The category $\mathbf{Genre}$

Objects are `Genre` values (records over an axis-set). Morphisms are *refinement arrows*: a morphism $g_1 \to g_2$ exists when $g_2$'s axis bindings refine $g_1$'s. The category's terminal object is the *generic* genre (no axis bindings); initial object does not exist (no genre is below all others).

The runtime `Genre` record composition is a default-mediated, right-biased monoid on fixed-shape feature values. It is deliberately scoped more narrowly than a categorical pushout; see [Genre pushout algebra](../genre-pushout.md). The recipe fibration carries a separate abstract `Pushout3` model.

## The category $\mathbf{Bundle}$

Objects are bundles (axis → recipe maps) over their underlying genre. Morphisms respect the underlying genre morphism (functorial).

$\mathbf{Bundle}$ fibres over $\mathbf{Genre}$ through the projection functor $p : \mathbf{Bundle} \to \mathbf{Genre}$. The fibration is *Grothendieck* (every base morphism lifts uniquely); the lift, project, pushout operations are the fibration structure.

## Environments

A *value environment* is a finite map:

$$
\mathsf{Env} = \mathsf{Ident} \rightharpoonup \mathsf{Value}.
$$

A *typing context* is

$$
\mathsf{Ctx} = \mathsf{Ident} \rightharpoonup \mathsf{Type}.
$$

A *theory context* is

$$
\mathsf{Theta} = \mathsf{Axis} \rightharpoonup \mathsf{RecipeName}.
$$

Where $\rightharpoonup$ is "partial function" (i.e. a finite map with no constraint to be total).

## Values

The runtime value type is a tagged union:

$$
\begin{aligned}
\mathsf{Value} ::=\ & \mathsf{Int}(\mathbb{Z}) \mid \mathsf{Float}(\mathbb{R}) \mid \mathsf{Bool}(\{T, F\}) \mid \mathsf{String}(\mathsf{Str}) \\
& \mid \mathsf{Pattern}(\mathsf{Pattern\,MidiEvent}) \\
& \mid \mathsf{Lens}(\mathsf{Lens\,Pattern\,Pattern}) \\
& \mid \mathsf{Bus}(\mathsf{BusValue}) \\
& \mid \mathsf{Schema}(\mathsf{Schema}) \\
& \mid \mathsf{List}([\mathsf{Value}]) \mid \mathsf{Tuple}([\mathsf{Value}]) \\
& \mid \mathsf{Record}(\mathsf{Map\,Ident\,Value}) \\
& \mid \mathsf{Closure}(\mathsf{Env},\ \mathsf{Expr}) \\
& \mid \bot.
\end{aligned}
$$

The implementation is in [`crates/neume-dsl/src/eval.rs::Value`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/eval.rs).

## Limits and colimits

We work in finitely complete and cocomplete categories where possible:

- The categorical models for $\mathbf{Set}$, $\mathbf{Pat}$, $\mathbf{Lens}$, $\mathbf{Sch}$, and $\mathbf{Bundle}$ provide the finite constructions used by their implementations.
- Certified categorical pushouts are used for three-way schema merge ($\mathbf{Sch}$) and recipe-bundle composition ($\mathbf{Bundle}$). Concrete `Genre` feature records use the separately certified default-mediated monoid described above.
- Coproducts (disjoint sums) are used for: handler chains ($\mathbf{Set}$ of `Handler`s), olog union ($\mathbf{Olog}$).

Where a categorical pushout is claimed, the model is checked against its declared colimit equations. The concrete genre merge instead checks identity and associativity with `check_monoid_model`; it makes no universal-property claim.

## Partiality

Every interpretation function is total up to lifting by $\bot$. Concretely:

$$
\llbracket \cdot \rrbracket : \mathsf{Expr} \times \mathsf{Env} \to \mathsf{Value}_\bot
$$

returns $\bot$ when the expression refers to a name not bound in the environment, when a type-error condition surfaces dynamically, or when an underlying operation fails. The Rust implementation propagates these as `EvalError` variants.

## Tick arithmetic

Define $\mathrm{BAR}$ as in [Shared notation](./00-shared-notation.md):

$$
\mathrm{BAR} = \mathrm{PPQ} \cdot \frac{4 \cdot \mathrm{meter\_numerator}}{\mathrm{meter\_denominator}}.
$$

At the default $\mathrm{PPQ} = 480$ and meter $4/4$, $\mathrm{BAR} = 1920$.

Convert seconds to ticks at BPM $b$:

$$
\mathrm{ticks}(t \text{ seconds}) = t \cdot b \cdot \frac{\mathrm{PPQ}}{60}.
$$

This conversion is the audio thread's ticks-to-frames bridge, used by the scheduler.

## See also

- The remaining semantics chapters each instantiate one of these domains.
- [Reference: composition operators](../../reference/composition-operators.md) for the user-facing surface of $\mathbf{Pat}$.
- Next: [Expressions](./03-expressions.md).
