# Transforms, lenses, and round-trip evidence

Neume separates two structures that were previously given the same name:

1. one-way pattern transforms such as `swing`, `humanize`, and `fade`; and
2. executable structural optics that expose focus and complement and carry
   bounded evidence for GetPut, PutGet, PutPut, and complement preservation.

The ergonomic `|>` pipeline uses the first structure. The second lives in the
typed transform IR and is the only workspace-owned abstraction that claims
the classical laws.

## Surface

```text
transform NAME = __in__ |> A |> B |> C

transform NAME : SOURCE -> TARGET where
  pattern_lhs -> pattern_rhs
  ...
  complement
    field_name
    ...
```

The short form composes transforms. The long form declares typed one-way
rewrite syntax and explicit complement names. Neither form claims to be a
bidirectional lens.

## One-way pattern transforms

The pattern-transform registry trait is:

```rust,ignore
pub trait PatternTransform {
    fn name(&self) -> &str;

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError>;
}
```

This is a typed one-way operation. It exposes neither
`get : Source -> View` nor `put : Source × View -> Source`, so GetPut,
PutGet, and PutPut are not statements that can be made about this interface.
The implementation lives at
[`crates/neume-pattern-transform/src/registry.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-pattern-transform/src/registry.rs).

Pipelines are still ordinary left-to-right composition:

```text
pattern |> swing(7, 16) |> humanize(4, 3)
```

Their useful laws depend on the individual transform. Examples include
determinism under a stable seed, span preservation, event identity
preservation, monotonicity, invertibility, or idempotence. They are declared
per transform rather than inferred from the registry.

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
lawful.

Neume's runtime representation makes complement flow explicit:

```rust,ignore
pub trait StructuralOptic<Whole, Focus, Complement> {
    fn declaration(&self) -> &FocusDeclaration;
    fn decompose(&self, whole: &Whole) -> Result<(Focus, Complement), String>;
    fn rebuild(&self, focus: Focus, complement: Complement)
        -> Result<Whole, String>;
}
```

`FocusRegistry::certify_and_register` exhaustively checks the Cartesian
product of the supplied whole-value and replacement samples. Its
`FocusLawCertificate` records the exact sample and assertion counts; it is
bounded evidence, not a universal proof. `get`, `replace`, `update`, and
`evaluate_focus` resolve the exact registered witness, and replacement always
passes the complement produced by `decompose` back to `rebuild`.

## What the long-form static checker proves

The checker in
[`crates/neume-dsl/src/transform_checks.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/transform_checks.rs)
examines rewrite syntax. It rejects:

- an identifier present on a rule's left side that appears neither on the
  right side nor in the complement;
- a complement name that also appears on a rule's right side; and
- an identifier duplicated on a rule's right side.

The diagnostics call these checks `recoverability`,
`complement_disjointness`, and `single_use_rebinding`. Passing them is not a
semantic round-trip proof. The checker does not execute `get` and `put`,
establish coverage or non-overlap of rules, or enumerate source/view values.

## Foreign-language optics

`neume-foreign` exposes Panproto `Protolens` descriptions for grammar
parse/pretty relationships. Its operational translations use parse and emit
paths, including dedicated structural decoders for some formats. Cross-view
tests establish round trips for a fixture corpus.

Those are three distinct evidence statements:

- a Panproto optic value exists;
- a grammar-backed operational path exists; and
- selected values round-trip.

Each operational bridge must identify its optic witness and publish the exact
laws and carrier or corpus checked for the pinned Panproto version.

## Migration boundary

The intended separation is:

| Structure | Correct abstraction |
| --- | --- |
| `Pattern -> Pattern` operation | typed transform |
| seeded or interactive operation | effectful transform with declared class |
| focus/update preserving a complement | lawful optic |
| two translations with an exceptional set | checked partial bidirectional translation |
| parse/pretty relationship | grammar optic plus explicit round-trip evidence |

`neume-transform` retains focus nodes in typed transform terms and resolves
them through `FocusRegistry`. A `FocusRegistration` includes its focus sort,
complement sort, model key, stable identity, and bounded certificate. Runtime
evaluation rejects unknown, stale, or structurally mismatched registrations.

## See also

- [Reference: current transform catalogue](../../reference/transforms.md)
- [Foreign bridges](../foreign-bridges.md)
- [Cross-language bridges](./09-bridges.md)
- [Theory-indexed musical structure](../generalized-musical-structure.md)
- @foster2007combinators
