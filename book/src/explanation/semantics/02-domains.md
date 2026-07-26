# Semantic domains

This chapter defines the targets of the interpretation function. Every other semantics chapter will land in one of these.

## In plain terms

A semantic domain is the *space* a denotation lives in. A pattern's denotation
is a list of events, a one-way transform's denotation is an operation on that
space, a lawful lens has `get` and `put`, and an environment's denotation is a
finite map. Names such as $\mathbf{Pat}$, $\mathbf{Sch}$, and
$\mathbf{Bundle}$ below are categorical only where objects, morphisms, laws,
and evidence are explicitly supplied.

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

## Pattern operations

`Pattern<MidiEvent>` values support one-way transforms and structural
combinators such as `>>`, `||`, `repeat`, `rest`, and `strip`.
`neume-pattern-transform` exposes those operations through
`PatternTransform::apply`.

The operations provide candidate structure:

- sequential concatenation;
- parallel stacking; and
- typed pattern transforms.

Individual tests do not automatically make all pattern functions a category
or establish a sequential/parallel exchange law. A categorical registration
must name its morphism carrier and exact checked equations.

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

This is the mathematical reference structure. The pattern-transform registry
does not implement it; long-form declarations receive conservative
structural checks. Executable lawful focus/update lives in
`neume_transform::StructuralOptic` and `FocusRegistry`. See
[Transforms, lenses, and round-trip evidence](./06-transforms-and-optics.md).

## Schema structures

`panproto_schema::Schema` values are finite typed graphs with additional
constraints. `panproto_mig::Migration` supplies structural mappings.

Finiteness of each object does not imply that a category of all such objects is
small or that all limits and colimits exist. `neume-history` delegates to
Panproto's three-way merge; this workspace does not independently check a
pushout universal property. See [History](./10-history.md).

## Genre merge algebra

`Genre` values are records over an axis set. The runtime composition is a
default-mediated, right-biased monoid on a checked fixed-shape carrier.

Refinement arrows and their category laws are part of the intended generalized
model, not the legacy recipe check. See
[Genre merge algebra](../genre-merge.md).

## Recipe bundles

Bundles map axes to resolved recipes. The legacy checker proves
`project(lift(g)) = g` and preservation of a declared merge on supplied
carriers.

It does not represent base/total morphisms or cartesian arrows. The stronger
projection and cocartesian-lift interfaces live in `neume-cat`; see
[Recipe sections, projections, and realization lifts](../recipe-section-merge.md).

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
& \mid \mathsf{Opaque}(\mathsf{Expr}) \\
& \mid \mathsf{Bus}(\mathsf{BusValue}) \\
& \mid \mathsf{Schema}(\mathsf{Schema}) \\
& \mid \mathsf{List}([\mathsf{Value}]) \mid \mathsf{Tuple}([\mathsf{Value}]) \\
& \mid \mathsf{Record}(\mathsf{Map\,Ident\,Value}) \\
& \mid \mathsf{Closure}(\mathsf{Env},\ \mathsf{Expr}) \\
& \mid \bot.
\end{aligned}
$$

The implementation is in [`crates/neume-dsl/src/eval.rs::Value`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/eval.rs).
Transform applications whose semantics require the scheduler are represented
by `Value::Opaque` in this pure evaluator, not by a bidirectional lens value.

## Limits and colimits

Finite constructions in the implementation include default-mediated merges,
schema three-way merge, handler fallback chains, and olog union. These
operations have useful algebraic tests, but a categorical limit, colimit, or
coproduct claim additionally requires the relevant diagrams, cocones, and
universal mediating maps. The concrete genre merge checks identity and
associativity with `check_monoid_model`; it makes no universal-property claim.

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
