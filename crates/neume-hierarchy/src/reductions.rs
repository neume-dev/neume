//! Reductions on [`FreeHierarchy<E>`] — folds plus structural
//! transforms that preserve the algebraic shape.
//!
//! Every reduction in this module is either:
//!
//! * A **catamorphic projection** — a fold into a smaller value type
//!   (`Vec<E>`, `usize`, ...). These satisfy: same input always
//!   yields the same output, and the output is determined by the
//!   `(leaf, node)` semantic algebra alone.
//! * A **structural transform** — a `FreeHierarchy<E> →
//!   FreeHierarchy<E>` rewrite that satisfies an explicit law
//!   relating the input and output shapes. Stated per-function.

use crate::free::FreeHierarchy;
use thiserror::Error;

/// Errors raised by structural reductions.
#[derive(Debug, Error, PartialEq)]
pub enum ReductionError {
    /// A reduction parameter is out of admissible range.
    #[error("reduction parameter `{name}` out of range: {detail}")]
    BadParam {
        /// Parameter name.
        name: &'static str,
        /// Human-readable reason.
        detail: String,
    },
}

/// Project a hierarchy to its leaf event sequence in source (left-to-right)
/// order.
///
/// Law: `events ∘ map_leaves(f) ≡ events ∘ self . map(f)` (the
/// projection commutes with leaf mapping). Witnessed by
/// `events_commutes_with_map_leaves`.
#[must_use]
pub fn events<E: Clone>(h: &FreeHierarchy<E>) -> Vec<E> {
    h.fold(
        &|e: &E| vec![e.clone()],
        &|_lbl, kids: Vec<Vec<E>>| kids.into_iter().flatten().collect(),
    )
}

/// Count the leaves of a hierarchy.
///
/// Law: `leaf_count(h) ≡ events(h).len()`. Witnessed by
/// `leaf_count_matches_events_len`.
#[must_use]
pub fn leaf_count<E>(h: &FreeHierarchy<E>) -> usize {
    h.fold(&|_| 1usize, &|_, k: Vec<usize>| k.iter().sum())
}

/// Depth of the hierarchy: 0 for a single leaf, 1 + the deepest
/// child for an internal node, and 0 for an empty internal node
/// (so `depth` is total).
#[must_use]
pub fn depth<E>(h: &FreeHierarchy<E>) -> usize {
    h.fold(&|_| 0usize, &|_, k: Vec<usize>| {
        k.iter().copied().max().map(|d| d + 1).unwrap_or(0)
    })
}

/// Prune the hierarchy to a maximum depth, replacing each
/// over-depth sub-tree with a leaf carrying its leftmost event (if
/// any). Sub-trees with no events become empty nodes carrying their
/// label.
///
/// Law: `depth(prune_to_depth(h, d)) ≤ d` for any `h` and `d`.
/// Witnessed by `prune_caps_depth_at_d`.
///
/// # Errors
///
/// [`ReductionError::BadParam`] if `d == 0` for a non-leaf input;
/// pruning to depth 0 of a non-leaf would discard every event,
/// which is rarely the user's intent — prefer `events(h)[0]`
/// explicitly. Pruning a leaf at any depth is allowed and returns
/// the leaf unchanged.
pub fn prune_to_depth<E: Clone>(
    h: &FreeHierarchy<E>,
    d: usize,
) -> Result<FreeHierarchy<E>, ReductionError> {
    if d == 0 && !matches!(h, FreeHierarchy::Leaf(_)) {
        return Err(ReductionError::BadParam {
            name: "d",
            detail: "pruning a non-leaf to depth 0 discards all events; \
                     pass d >= 1 or call `events(h)` directly"
                .into(),
        });
    }
    Ok(prune_inner(h, d))
}

fn prune_inner<E: Clone>(h: &FreeHierarchy<E>, d: usize) -> FreeHierarchy<E> {
    match h {
        FreeHierarchy::Leaf(_) => h.clone(),
        FreeHierarchy::Node { label, children } if d == 0 => {
            // Replace the whole sub-tree with a representative leaf
            // carrying its leftmost event, OR an empty node carrying
            // the label when the sub-tree has no events.
            match leftmost_event(h) {
                Some(e) => FreeHierarchy::Leaf(e),
                None => FreeHierarchy::Node {
                    label: label.clone(),
                    children: Vec::new(),
                },
            }
        }
        FreeHierarchy::Node { label, children } => FreeHierarchy::Node {
            label: label.clone(),
            children: children.iter().map(|c| prune_inner(c, d - 1)).collect(),
        },
    }
}

fn leftmost_event<E: Clone>(h: &FreeHierarchy<E>) -> Option<E> {
    match h {
        FreeHierarchy::Leaf(e) => Some(e.clone()),
        FreeHierarchy::Node { children, .. } => {
            for c in children {
                if let Some(e) = leftmost_event(c) {
                    return Some(e);
                }
            }
            None
        }
    }
}

/// Collapse any node whose child list has exactly one element by
/// concatenating its label with the sole child's label (joined by
/// `"/"`) and lifting the grandchild list. Repeated to a fixed
/// point: the result has no unary internal nodes.
///
/// Laws:
/// 1. **Event-preserving**: `events(collapse_unary_chains(h)) ≡
///    events(h)`. Witnessed by `collapse_preserves_events`.
/// 2. **Leaf-preserving on leaves**: `collapse_unary_chains(Leaf(e))
///    ≡ Leaf(e)`. Witnessed by `collapse_leaf_is_identity`.
/// 3. **Idempotent**: `collapse_unary_chains(collapse_unary_chains(h))
///    ≡ collapse_unary_chains(h)`. Witnessed by `collapse_is_idempotent`.
#[must_use]
pub fn collapse_unary_chains<E: Clone>(h: &FreeHierarchy<E>) -> FreeHierarchy<E> {
    match h {
        FreeHierarchy::Leaf(_) => h.clone(),
        FreeHierarchy::Node { label, children } => {
            // First collapse children recursively.
            let collapsed: Vec<FreeHierarchy<E>> =
                children.iter().map(collapse_unary_chains).collect();
            // Then fuse a single child into ourselves.
            if collapsed.len() == 1 {
                match &collapsed[0] {
                    FreeHierarchy::Node {
                        label: inner_label,
                        children: inner_children,
                    } => FreeHierarchy::Node {
                        label: format!("{label}/{inner_label}"),
                        children: inner_children.clone(),
                    },
                    leaf @ FreeHierarchy::Leaf(_) => {
                        // Don't fuse a leaf upward — leaves keep their
                        // identity and the parent's label is dropped
                        // when its only child is a leaf. (Alternative
                        // contracts are possible; this one preserves
                        // events without inventing labels.)
                        leaf.clone()
                    }
                }
            } else {
                FreeHierarchy::Node {
                    label: label.clone(),
                    children: collapsed,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deep() -> FreeHierarchy<i32> {
        // Composition
        //  └── A
        //      ├── 1
        //      └── B
        //          └── C
        //              ├── 2
        //              └── 3
        FreeHierarchy::node(
            "Composition",
            vec![FreeHierarchy::node(
                "A",
                vec![
                    FreeHierarchy::leaf(1),
                    FreeHierarchy::node(
                        "B",
                        vec![FreeHierarchy::node(
                            "C",
                            vec![FreeHierarchy::leaf(2), FreeHierarchy::leaf(3)],
                        )],
                    ),
                ],
            )],
        )
    }

    #[test]
    fn events_left_to_right_in_source_order() {
        let evs = events(&deep());
        assert_eq!(evs, vec![1, 2, 3]);
    }

    #[test]
    fn leaf_count_matches_events_len() {
        let h = deep();
        assert_eq!(leaf_count(&h), events(&h).len());
    }

    #[test]
    fn depth_of_single_leaf_is_zero() {
        let h: FreeHierarchy<i32> = FreeHierarchy::leaf(7);
        assert_eq!(depth(&h), 0);
    }

    #[test]
    fn depth_increases_by_one_per_nesting_level() {
        // Composition → A → 1, leaf is at depth 2; deep example's
        // deepest leaf 2 is at depth 4 (Composition → A → B → C → 2).
        let h = deep();
        assert_eq!(depth(&h), 4);
    }

    #[test]
    fn prune_rejects_zero_depth_on_non_leaf() {
        let h = deep();
        let r = prune_to_depth(&h, 0);
        assert!(matches!(r, Err(ReductionError::BadParam { name: "d", .. })));
    }

    #[test]
    fn prune_at_leaf_is_identity() {
        let h: FreeHierarchy<i32> = FreeHierarchy::leaf(42);
        let pruned = prune_to_depth(&h, 0).unwrap();
        assert_eq!(pruned, h);
        // Also identity at any larger depth.
        let pruned2 = prune_to_depth(&h, 10).unwrap();
        assert_eq!(pruned2, h);
    }

    #[test]
    fn prune_caps_depth_at_d() {
        let h = deep();
        for d in 1..=4 {
            let pruned = prune_to_depth(&h, d).unwrap();
            assert!(
                depth(&pruned) <= d,
                "depth {} exceeded cap {d}",
                depth(&pruned)
            );
        }
    }

    #[test]
    fn prune_at_d_one_collapses_to_root_with_representative_leaves() {
        let h = deep();
        let p = prune_to_depth(&h, 1).unwrap();
        // Root replaced its child A with the leftmost event (1).
        // So depth becomes 1.
        assert_eq!(depth(&p), 1);
        assert_eq!(events(&p), vec![1]);
    }

    /// Event-preservation law for `collapse_unary_chains`.
    #[test]
    fn collapse_preserves_events() {
        let h = deep();
        let collapsed = collapse_unary_chains(&h);
        assert_eq!(events(&collapsed), events(&h));
    }

    /// `collapse_unary_chains` is idempotent.
    #[test]
    fn collapse_is_idempotent() {
        let h = deep();
        let once = collapse_unary_chains(&h);
        let twice = collapse_unary_chains(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn collapse_leaf_is_identity() {
        let h: FreeHierarchy<i32> = FreeHierarchy::leaf(11);
        assert_eq!(collapse_unary_chains(&h), h);
    }

    /// `collapse_unary_chains` actually fuses unary chains: a single
    /// `Composition → A → B → C → ...` chain becomes one node whose
    /// label is `"Composition/A/B/C"` (when each is unary) or its
    /// remaining branching shape.
    #[test]
    fn collapse_fuses_unary_chain_into_single_label() {
        // Composition (1 child) → A (1 child) → 1
        // collapses fully because every node along the chain has
        // exactly one child.
        let chain = FreeHierarchy::node(
            "Composition",
            vec![FreeHierarchy::node("A", vec![FreeHierarchy::leaf(1_i32)])],
        );
        let c = collapse_unary_chains(&chain);
        // The leaf is lifted upward (per the per-leaf contract);
        // the chain collapses to the leaf itself.
        assert_eq!(c, FreeHierarchy::Leaf(1));
    }

    /// Universal-property witness: `events` commutes with
    /// `map_leaves` for any function.
    #[test]
    fn events_commutes_with_map_leaves() {
        let h = deep();
        let f = |x: &i32| x * 10;
        let lhs = events(&h.map_leaves(&f));
        let rhs: Vec<i32> = events(&h).iter().map(&f).collect();
        assert_eq!(lhs, rhs);
    }

    #[test]
    fn empty_node_has_zero_leaves_and_depth_zero() {
        let h: FreeHierarchy<i32> = FreeHierarchy::node("nothing", vec![]);
        assert_eq!(leaf_count(&h), 0);
        // depth(empty node) = 0 by our convention.
        assert_eq!(depth(&h), 0);
    }
}
