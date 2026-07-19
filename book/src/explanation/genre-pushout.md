# Genre pushout composition

`neume genres compose techno dub` produces a new genre that is the *pushout* of techno and dub in the category of genres. The result has techno's beat structure and dub's effect routing; the shared bindings agree because they overlap on the same recipes. This chapter explains what the pushout means categorically and what the implementation guarantees.

## In plain terms

Two genres can be combined. The result inherits each genre's per-axis choices, with a *policy* deciding what happens when both genres bind the same axis to different recipes. The default policy is "right wins" (the second operand takes precedence); other policies pick the more specialised recipe, left-wins, or fail loudly.

The categorical name for this operation is the *pushout*. The interesting bit is that pushouts compose associatively and respect lifts, so a chain of compositions does not depend on grouping.

## The pushout in $\mathbf{Genre}$

A *pushout* is a colimit shape:

$$
\begin{aligned}
\text{given } & f: A \to B, \quad g: A \to C, \\
\text{construct } & B +_A C \quad \text{with maps } i: B \to B+_A C, \quad j: C \to B+_A C, \\
\text{satisfying } & i \circ f = j \circ g, \\
\text{and universally:} & \\
& \text{for any other }(D, i', j')\text{ with } i' \circ f = j' \circ g, \\
& \text{there is a unique } h: B+_A C \to D \text{ with } h \circ i = i' \text{ and } h \circ j = j'.
\end{aligned}
$$

In $\mathbf{Genre}$, $A$ is the *shared parent* of two genres (their common ancestor in the inheritance tree). $B$ and $C$ are the two genres being composed. The pushout $B +_A C$ is the colimit: the smallest genre containing both $B$'s specialisations and $C$'s specialisations consistent with the shared parent $A$.

When $A$ is empty (the two genres have no common parent), the pushout reduces to a *coproduct* (disjoint union of bindings). When $A$ is exactly one of $B$ or $C$, the pushout reduces to the more specialised one.

## The conflict policy

When `B` and `C` both bind axis $X$ to different recipes, the policy chooses. The conflict policies live in [`crates/neume-genres/src/conflict_policies.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/conflict_policies.rs):

| Policy | What it does on `B.X` vs `C.X` conflict |
| --- | --- |
| `right_wins` | Choose `C.X`. Default. |
| `left_wins` | Choose `B.X`. |
| `prefer_specialised` | If `C.X` refines `B.X` (or vice versa), choose the refinement. |
| `fail` | Error and refuse the composition. |

User-defined policies are registered through `register_policy(name, fn)`.

The policy is *not* part of the categorical pushout proper; the categorical pushout *requires* the two genres to agree on their shared restriction (the diagram must commute). The policy is a pragma that resolves what would otherwise be a refusal: "we'd refuse to compose, but with a policy of 'right_wins' the composition proceeds with C's binding".

## The colimit-preservation axiom

The fibration in [Recipe fibration](./recipe-fibration.md) lifts recipes through genre morphisms. The colimit-preservation axiom says: lifting through a pushout gives the same result as pushing out lifts.

Formally: if `b1` is a bundle over `B` and `b2` is a bundle over `C`, with their restrictions to `A` agreeing, then

$$
\mathsf{lift}_{B+_A C}(b_1 \cup b_2) \;=\; \mathsf{lift}_B(b_1) \cup \mathsf{lift}_C(b_2).
$$

The check-model harness in [`crates/neume-recipe/src/laws.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-recipe/src/laws.rs) verifies this on the registered fibration instances.

## Why pushouts are the right operation

A naive "union of bindings" would be commutative but not associative for refinement-respecting compositions. A pushout is associative and respects the parent relation: composing `techno` and `dub` then composing the result with `minimal` produces the same genre as `techno` composed with the pushout of `dub` and `minimal`.

This matters because the registry's user-defined genres are organised as a *tree* (each genre extends one or more parents). Composing two leaves of the tree should walk up to their common ancestor, then combine; the pushout is exactly that walk.

## CLI

```text
neume genres compose techno dub
```

Walks the genre tree, finds the common ancestor (or `null` if disjoint), constructs the pushout. Output is a `Genre` value printed as JSON.

```text
neume genres compose techno dub --policy right_wins
neume genres compose techno dub --policy left_wins
neume genres compose techno dub --policy fail
```

The `--policy` flag selects the conflict resolution.

## Why this matters for performance / composition

Real-world tracks live in the pushout of several genres. The Rominimal lineage is the pushout of `microhouse` and `dub`; an Afro-Cuban / disco fusion is the pushout of `salsa_dura` and `nu_disco`. By giving these compositions a formal name, neume can:

- Verify the composition is well-formed (the pushout is non-trivial, the policies resolve).
- Project the composition onto a specific axis (the pad's pitch recipe is the lifted pushout pitch recipe).
- Bridge between the composed genre and a sibling composed genre (e.g. *rominimal* to *afrohouse*) by composing the bridges through the pushout's universal arrow.

Without the categorical structure, the workspace would have to bake every such fusion into a separate hand-rolled genre value. With it, fusion is a one-line `compose` call.

## Implementation

The pushout function lives at [`crates/neume-genres/src/compose.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/compose.rs):

```rust
pub fn pushout(g1: &Genre, g2: &Genre, policy: ConflictPolicy) -> Result<Genre, ComposeError>;
pub fn compose_genres(g1_name: &str, g2_name: &str) -> Result<Genre, ComposeError>;
```

The implementation walks the genre tree to find the common ancestor, takes the union of bindings, applies the policy on conflicts. The result is registered as a transient `Genre` value (it does not modify the registry).

## See also

- [Reference: genres](../reference/genres.md)
- [Explanation: recipe fibration](./recipe-fibration.md)
- [Explanation: semantics — domains](./semantics/02-domains.md) for the formal $\mathbf{Genre}$ category.
- Implementation: [`crates/neume-genres/src/compose.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-genres/src/compose.rs).
