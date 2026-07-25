# Transforms, lenses, and round-trip evidence

The prerelease surface uses the word `lens` for two different structures:

1. one-way pattern transforms such as `swing`, `humanize`, and `fade`; and
2. long-form bidirectional rewrite declarations with complements.

Only the second kind is a candidate for the mathematical name *lens*. The
generalized architecture keeps the ergonomic `|>` pipeline while moving
one-way operations to `neume-transform` and reserving “lens” or “optic” for a
lawful focus/update abstraction.

## Surface

```text
lens NAME = __in__ |> A |> B |> C

lens NAME : SOURCE -> TARGET where
  pattern_lhs -> pattern_rhs
  ...
  complement
    field_name
    ...
```

The short form currently composes transforms. The long form declares rewrite
syntax and complement names.

## One-way pattern transforms

The legacy registry trait is:

```rust,ignore
pub trait Lens {
    fn name(&self) -> &str;

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[LensArg],
        context: &LensCtx,
    ) -> Result<(Pattern<MidiEvent>, Ticks), LensError>;
}
```

This is a typed one-way operation. It exposes neither
`get : Source -> View` nor `put : Source × View -> Source`, so GetPut,
PutGet, and PutPut are not statements that can be made about this interface.
The implementation lives at
[`crates/neume-lens/src/registry.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/registry.rs).

Pipelines are still ordinary left-to-right composition:

```text
pattern |> swing(7, 16) |> humanize(4, 3)
```

Their useful laws depend on the individual transform. Examples include
determinism under a stable seed, span preservation, event identity
preservation, monotonicity, invertibility, or idempotence. They should be
declared per transform rather than inferred from the old registry name.

## Mathematical lens reference

Following @foster2007combinators, an asymmetric state-based lens from a source
$S$ to a view $V$ has:

$$
\mathsf{get} : S \to V
$$

$$
\mathsf{put} : S \times V \to S
$$

and commonly satisfies:

- **GetPut**:
  $\mathsf{put}(s, \mathsf{get}(s)) = s$.
- **PutGet**:
  $\mathsf{get}(\mathsf{put}(s, v)) = v$.
- **PutPut**:
  $\mathsf{put}(\mathsf{put}(s, v_1), v_2)
  = \mathsf{put}(s, v_2)$.

Identity and composition preserve those laws when the component lenses are
lawful. This is the standard against which a future runtime optic registry
must be checked.

## What the long-form static checker proves

The current checker in
[`crates/neume-dsl/src/lens_laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/lens_laws.rs)
examines rewrite syntax. It rejects:

- an identifier present on a rule's left side that appears neither on the
  right side nor in the complement;
- a complement name that also appears on a rule's right side; and
- an identifier duplicated on a rule's right side.

The diagnostics call these the GetPut, PutGet, and PutPut *preconditions*.
They are useful conservative checks: a declaration that violates one cannot
satisfy the corresponding intended law. Passing them is not a semantic proof.
The checker does not execute `get` and `put`, establish coverage or
non-overlap of rules, or enumerate source/view values.

## Foreign-language optics

`neume-foreign` exposes Panproto `Protolens` descriptions for grammar
parse/pretty relationships. Its operational translations use parse and emit
paths, including dedicated structural decoders for some formats. Cross-view
tests establish round trips for a fixture corpus.

Those are three distinct evidence statements:

- a Panproto optic value exists;
- a grammar-backed operational path exists; and
- selected values round-trip.

The remaining integration work is to connect each operational bridge to its
optic witness and publish the exact laws and carrier/corpus checked for the
pinned Panproto version.

## Migration boundary

The intended separation is:

| Structure | Correct abstraction |
| --- | --- |
| `Pattern -> Pattern` operation | typed transform |
| seeded or interactive operation | effectful transform with declared class |
| focus/update preserving a complement | lawful optic |
| two translations with an exceptional set | checked partial bidirectional translation |
| parse/pretty relationship | grammar optic plus explicit round-trip evidence |

`neume-transform` already retains focus nodes in typed transform terms. The
next step is to wire those nodes to a registered optic implementation and
require law evidence; the focus abstraction should not be removed.

## See also

- [Reference: current transform catalogue](../../reference/lenses.md)
- [Foreign bridges](../foreign-bridges.md)
- [Cross-language bridges](./09-bridges.md)
- [Theory-indexed musical structure](../generalized-musical-structure.md)
- @foster2007combinators
