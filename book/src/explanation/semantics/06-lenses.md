# Lenses and round-trip laws

## Surface

A lens is either a built-in name (`humanize`, `swing`, ...) or a user-defined value:

```text
lens NAME = __in__ |> A |> B |> C            -- short composite
lens NAME : SOURCE -> TARGET where           -- long-form bridge
  pattern_lhs -> pattern_rhs
  ...
  complement
    line
    ...
```

## Abstract syntax

```rust
pub enum LensBody {
    Short(Expr),                            // __in__ |> A |> B
    Long {
        source: SortExpr,
        target: SortExpr,
        rules: Vec<LensRule>,
        complement: Vec<String>,
    },
}
```

## Semantic domain

Following @foster2007combinators, an asymmetric lens from $A$ to $B$ is

$$
\ell = (\mathsf{get}, \mathsf{put}), \quad \mathsf{get} : A \to B,\ \mathsf{put} : A \times B \to A
$$

satisfying:

- **GetPut**: $\mathsf{put}(s, \mathsf{get}(s)) = s$.
- **PutGet**: $\mathsf{get}(\mathsf{put}(s, v)) = v$.
- **PutPut**: $\mathsf{put}(\mathsf{put}(s, v_1), v_2) = \mathsf{put}(s, v_2)$.

The category $\mathbf{Lens}$ has lawful lenses as morphisms; identity is $(\mathsf{id}_A, \mathsf{snd})$; composition is

$$
(\ell_1; \ell_2).\mathsf{get} = \mathsf{get}_{\ell_2} \circ \mathsf{get}_{\ell_1}
$$

$$
(\ell_1; \ell_2).\mathsf{put}(s, v) = \mathsf{put}_{\ell_1}(s,\ \mathsf{put}_{\ell_2}(\mathsf{get}_{\ell_1}(s), v)).
$$

The implementation lives at `panproto_lens::Lens<A, B>`; the neume-lens registry at [`crates/neume-lens/src/registry.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/src/registry.rs) is a finite map of lawful lenses indexed by name.

## Interpretation

### Short composite

$$
\llbracket \mathsf{lens}\,n = e \rrbracket\,\rho = \llbracket e \rrbracket\,\rho
$$

evaluated with $\rho[\mathsf{\_\_in\_\_} \mapsto \mathsf{id}]$. The resulting `Value::Lens` is registered under name $n$.

The composite of two lenses is again a lens; the lens-category composition operator $;$ is what `|>` denotes when the left-hand side is `__in__` (or any pattern variable).

### Long-form bridge

A long-form lens declares rewrite rules between patterns:

```text
lens carnatic_to_western : Raga -> WesternKey where
  raga1 -> WesternKey { tonic = "C", mode = "major" }
  raga2 -> WesternKey { tonic = "D", mode = "minor" }
  ...
  complement
    ornament_alapana
    ornament_gamaka
```

Interpretation: $\mathsf{get}$ is the rule-table lookup (left-to-right). $\mathsf{put}$ is the *complement-aware* reverse: given a new target value, find the rule that fires and reconstruct the source value, restoring the original complement.

The complement is the set of "things that don't fit": ornaments that have no Western equivalent (gamaka, alapana). The reverse lens preserves them verbatim.

Formally: the lens carries an extra component, the *complement*. A lens with complement $C$ has type

$$
\ell : A \times C \leftrightarrow B \times C
$$

with $\mathsf{get}(a, c) = (b, c)$ and $\mathsf{put}((a, c), b) = (a', c)$ where $a'$ is the rule's reverse-image. The laws hold componentwise.

## Long-form law check

The walker enforces:

- **Rule coverage**: every input rule's LHS must be fresh-variable-free or bound in the LHS pattern.
- **Right-side validity**: every variable in the RHS must occur in the LHS or in the complement.
- **Rule overlap**: no two LHS patterns overlap (the rules form a disjoint partition).
- **Complement closure**: complement entries are stable under the lens.

The check is at [`crates/neume-dsl/src/lens_laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/lens_laws.rs) and runs as part of the parse-and-check pass.

## Built-in lens registry

The shipped lenses are unit-tested for GetPut / PutGet / PutPut against proptest-generated patterns in [`crates/neume-lens/tests/chained.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-lens/tests/chained.rs). The test harness for each lens:

```rust
proptest! {
    #[test]
    fn lens_obeys_get_put(s: Pattern<MidiEvent>, v: Pattern<MidiEvent>) {
        let lens = LENS_UNDER_TEST;
        prop_assert_eq!(lens.put(&s, &lens.get(&s)), s);
        prop_assert_eq!(lens.get(&lens.put(&s, &v)), v);
        prop_assert_eq!(lens.put(&lens.put(&s, &v_1), &v_2), lens.put(&s, &v_2));
    }
}
```

A lens that fails any of the three laws is a bug; the test surface guards against drift.

## Soundness

A lens chain $\ell_1; \ell_2; \ldots; \ell_n$ is lawful when each component is. The categorical composition operator preserves the laws @foster2007combinators.

In neume the chains are first-class user-authored values; the law check fires both on the components (built-in lenses are pre-certified) and on the composite (composition is closed under the laws, so no additional check is needed).

## What is intentionally not modelled

- **Symmetric lenses**: Hofmann, Pierce, and Wagner's symmetric lenses (2011) carry complements on both sides. Neume's bridges are asymmetric in the Foster sense; the complement lives only on the destination side. For genuinely symmetric bridges (where both languages have non-overlapping concepts), a symmetric-lens model is future work.
- **Profunctor optics**: Pickering, Gibbons, and Wu's profunctor restatement (2017) is more uniform but the laws are equivalent. Neume's implementation uses Foster's asymmetric formulation directly.
- **Quotient lenses**: lenses up to observational equivalence, where two `put` results that differ only by re-ordering are identified. Neume's `put` is deterministic; we do not need the quotient.

## See also

- [Reference: lens catalogue](../../reference/lenses.md)
- [Foreign bridges as lenses](../foreign-bridges.md)
- [Cross-language bridges](./09-bridges.md)
- @foster2007combinators
- Implementation: [`crates/neume-lens/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-lens), [`crates/neume-dsl/src/lens_laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/lens_laws.rs).
