# History and three-way merge

The composition history is the panproto-vcs facade. Revisions form a content-addressed DAG; three-way merge is a pushout in $\mathbf{Sch}$.

## Surface

```text
neume history log    --dir DIR
neume history diff   --dir DIR --from REV1 --to REV2
neume history blame  --dir DIR --vertex VID
neume history merge-base --dir DIR --a REV1 --b REV2
```

Plus the runtime workflow: TUI save commits a revision, branch / checkout switches the working revision, merge runs the three-way merge.

## Abstract syntax

A *revision* is a 64-character hex object id (the SHA-256 of the schema bytes). A *revision record* is

```rust
pub struct RevisionRecord {
    pub id: Revision,
    pub parents: Vec<Revision>,        // 0 (genesis), 1 (normal), 2 (merge)
    pub author: Attribution,
    pub timestamp: SystemTime,
    pub schema: Schema,
}
```

## Semantic domain

The repository is

$$
\mathsf{Repo} = (\mathsf{Revs}, \mathsf{Parents}, \mathsf{Branches}, \mathsf{Head})
$$

where:

- $\mathsf{Revs} = \mathsf{Revision} \to \mathsf{Schema}$ maps revision ids to their stored schemas.
- $\mathsf{Parents} = \mathsf{Revision} \to [\mathsf{Revision}]$ is the parent relation. The graph is a DAG (no cycles).
- $\mathsf{Branches} = \mathsf{BranchName} \to \mathsf{Revision}$ is the set of named tips.
- $\mathsf{Head}$ is the currently-checked-out revision.

Content-addressing: $\mathsf{id}(\mathsf{schema}) = \mathsf{SHA{-}256}(\mathsf{serialise}(\mathsf{schema}))$. Two revisions with identical schemas have identical ids.

## Interpretation

### Commit

$$
\mathsf{commit}(\mathsf{repo}, \mathsf{schema}, \mathsf{auth}) = (\mathsf{repo}', \mathsf{rev}_{\mathrm{new}})
$$

where $\mathsf{rev}_{\mathrm{new}} = \mathsf{id}(\mathsf{schema})$ and $\mathsf{repo}'$ extends $\mathsf{repo}$ with the new revision, parented on the current $\mathsf{Head}$ (or $[]$ on genesis).

### Diff

$$
\mathsf{diff}(\mathsf{rev}_1, \mathsf{rev}_2) = \mathsf{SchemaDiff}(\mathsf{repo}.\mathsf{schemas}(\mathsf{rev}_1), \mathsf{repo}.\mathsf{schemas}(\mathsf{rev}_2))
$$

The `SchemaDiff` value enumerates added / removed / renamed vertices, added / removed edges, and constraint differences. It is canonical: the diff between $A$ and $B$ is structurally determined by their schemas.

### Merge

The three-way merge of two branch tips $A$ and $B$ is the pushout in $\mathbf{Sch}$ of their schemas over the *merge base* $M$:

$$
\begin{aligned}
&M = \mathsf{merge\_base}(A, B) \\
&\mathsf{merge}(A, B) = \mathsf{pushout}_{\mathbf{Sch}}(M \to A,\ M \to B)
\end{aligned}
$$

The merge base $M$ is the latest common ancestor of $A$ and $B$ in the parent DAG; the pushout is the colimit of the V-shape $A \leftarrow M \to B$.

When both $A$ and $B$ modify the same vertex differently, the pushout has a *conflict* in the colimit's universal property; the implementation surfaces it as `MergeOutcome::Conflicting { vertex_ids: ... }`. The user resolves; the resolved schema is committed as the merge revision.

When the modifications are orthogonal (different vertices, or different fields of the same vertex), the pushout's universal mediating morphism is unique; the merge proceeds without manual intervention.

## Blame

The blame walk over the DAG:

$$
\mathsf{blame}(\mathsf{rev}_{\mathrm{head}}, v) = [\mathsf{rev}_i : v\,\text{differs in}\,\mathsf{rev}_i\,\text{from any parent}]
$$

The result is the sequence of revisions where the vertex $v$ was added or modified, walking backwards from $\mathsf{rev}_{\mathrm{head}}$.

## Bisect

The bisect search:

$$
\mathsf{bisect}(\mathsf{good}, \mathsf{bad}, P) = \mathsf{first}_{\mathsf{rev}}(P(\mathsf{schema}(\mathsf{rev})) = T \land P(\mathsf{schema}(\mathsf{parent}(\mathsf{rev}))) = F)
$$

where $P : \mathsf{Schema} \to \{T, F\}$ is a user-supplied predicate. The implementation uses $O(\log N)$ schema evaluations.

## Soundness

The pushout property in $\mathbf{Sch}$ is verified by `panproto_vcs` itself. The neume-history crate's tests at [`crates/neume-history/tests/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-history/tests) verify:

- Round-trip: $\mathsf{schema\_at}(\mathsf{commit}(\mathsf{repo}, s, a)) = s$.
- Diff symmetry: $\mathsf{diff}(A, B)$ inverts $\mathsf{diff}(B, A)$ (modulo direction).
- Merge identity: $\mathsf{merge}(A, A) = A$ (idempotent on the same revision).
- Bisect: bisecting between a good and a bad revision returns the first bad revision.

## What is intentionally not modelled

- **Branch policies**: which branches a user can push / merge / delete is a workflow concern; the formal semantics treats every branch identically.
- **Conflict resolution UI**: the formal merge reports conflicts as a set; the UI for resolving them (which we provide through the TUI) is not part of the semantics.
- **Submodule / cross-repository history**: a single repository carries one composition's history; cross-repository references are not modelled here.

## See also

- [Reference: CLI (`history`)](../../reference/cli.md)
- [Explanation: composition history](../composition-history.md)
- Implementation: [`crates/neume-history/src/lib.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-history/src/lib.rs).
