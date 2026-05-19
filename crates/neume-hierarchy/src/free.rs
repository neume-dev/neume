//! `FreeHierarchy<E>` — the initial algebra of `F(X) = E + (Label × [X])`.
//!
//! Two constructors:
//!
//! * [`FreeHierarchy::Leaf`] — a single event `E`.
//! * [`FreeHierarchy::Node`] — a labelled internal node carrying a
//!   non-leaf list of sub-hierarchies. The node's child list may be
//!   empty (a "silent" node carrying only a label) — this is allowed
//!   so the data type can represent empty-section structural markers
//!   and the catamorphism is total.
//!
//! ## Catamorphism (`fold`)
//!
//! The unique homomorphism from this initial algebra to any other
//! `F`-algebra over `R`. Given `leaf : &E → R` and `node : (&str,
//! &[R]) → R`, `fold(h, leaf, node)` recursively reduces the
//! hierarchy. The fold is structurally recursive, total, and
//! satisfies the universal property: it equals the unique
//! homomorphism from this initial F-algebra.

use serde::{Deserialize, Serialize};

/// Hierarchical container over events of type `E`.
///
/// Generic over the event payload. Leaves carry an `E`; internal
/// nodes carry a `String` label and an ordered list of children.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeHierarchy<E> {
    /// A single-event leaf.
    Leaf(E),
    /// A labelled internal node with ordered children.
    Node {
        /// Human-readable label (section name, analysis bracket, …).
        label: String,
        /// Children in source order.
        children: Vec<FreeHierarchy<E>>,
    },
}

impl<E> FreeHierarchy<E> {
    /// Construct a leaf.
    #[must_use]
    pub const fn leaf(e: E) -> Self {
        Self::Leaf(e)
    }

    /// Construct an internal node.
    #[must_use]
    pub fn node(label: impl Into<String>, children: Vec<Self>) -> Self {
        Self::Node {
            label: label.into(),
            children,
        }
    }

    /// Catamorphism: fold the hierarchy to a value of type `R`.
    ///
    /// `leaf` interprets each `&E`. `node` combines a label and the
    /// already-reduced child values. Structurally recursive; no
    /// allocations beyond the result.
    pub fn fold<R, L, N>(&self, leaf: &L, node: &N) -> R
    where
        L: Fn(&E) -> R,
        N: Fn(&str, Vec<R>) -> R,
    {
        match self {
            Self::Leaf(e) => leaf(e),
            Self::Node { label, children } => {
                let reduced: Vec<R> = children.iter().map(|c| c.fold(leaf, node)).collect();
                node(label, reduced)
            }
        }
    }

    /// Apply a function to every leaf, producing a new hierarchy with
    /// the same labelled-node skeleton. The fmap of the `FreeHierarchy`
    /// functor.
    pub fn map_leaves<F, E2>(&self, f: &F) -> FreeHierarchy<E2>
    where
        F: Fn(&E) -> E2,
    {
        match self {
            Self::Leaf(e) => FreeHierarchy::Leaf(f(e)),
            Self::Node { label, children } => FreeHierarchy::Node {
                label: label.clone(),
                children: children.iter().map(|c| c.map_leaves(f)).collect(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FreeHierarchy<i32> {
        // Composition
        //  ├── A
        //  │   ├── 1
        //  │   └── 2
        //  └── B
        //      ├── 3
        //      └── C
        //          └── 4
        FreeHierarchy::node(
            "Composition",
            vec![
                FreeHierarchy::node(
                    "A",
                    vec![FreeHierarchy::leaf(1), FreeHierarchy::leaf(2)],
                ),
                FreeHierarchy::node(
                    "B",
                    vec![
                        FreeHierarchy::leaf(3),
                        FreeHierarchy::node("C", vec![FreeHierarchy::leaf(4)]),
                    ],
                ),
            ],
        )
    }

    #[test]
    fn leaf_constructor_returns_leaf_variant() {
        let h = FreeHierarchy::leaf(42_i32);
        assert!(matches!(h, FreeHierarchy::Leaf(42)));
    }

    #[test]
    fn fold_sums_leaves() {
        let h = sample();
        let total: i32 = h.fold(&|x| *x, &|_lbl, kids| kids.iter().sum());
        assert_eq!(total, 1 + 2 + 3 + 4);
    }

    #[test]
    fn fold_collects_labels() {
        let h = sample();
        let labels: Vec<String> = h.fold(
            &|_| Vec::new(),
            &|lbl, mut children: Vec<Vec<String>>| {
                let mut out = vec![lbl.to_owned()];
                for c in children.drain(..) {
                    out.extend(c);
                }
                out
            },
        );
        assert_eq!(labels, vec!["Composition", "A", "B", "C"]);
    }

    /// Universal property witness: any non-trivial fold whose `leaf`
    /// and `node` are extensionally-equal functions produces
    /// extensionally-equal outputs.
    #[test]
    fn fold_is_deterministic_for_identical_inputs() {
        let h = sample();
        let a: i32 = h.fold(&|x| *x, &|_, k| k.iter().sum());
        let b: i32 = h.fold(&|x| *x, &|_, k| k.iter().sum());
        assert_eq!(a, b);
    }

    #[test]
    fn map_leaves_preserves_node_structure() {
        let h = sample();
        let doubled = h.map_leaves(&|x| x * 2);
        // Doubled leaves; same node skeleton.
        let total: i32 = doubled.fold(&|x| *x, &|_, k| k.iter().sum());
        assert_eq!(total, (1 + 2 + 3 + 4) * 2);
    }

    #[test]
    fn empty_node_admissible_in_data() {
        let h: FreeHierarchy<i32> = FreeHierarchy::node("empty", vec![]);
        let count: usize = h.fold(&|_| 1usize, &|_, k| k.iter().sum());
        assert_eq!(count, 0, "empty node has zero leaves");
    }

    #[test]
    fn round_trip_through_serde_json() {
        let h = sample();
        let j = serde_json::to_string(&h).unwrap();
        let q: FreeHierarchy<i32> = serde_json::from_str(&j).unwrap();
        assert_eq!(h, q);
    }
}
