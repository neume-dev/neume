//! Operadic grafting for hierarchies with explicit input holes.
//!
//! [`FreeHierarchy`] remains the initial algebra
//! `μX. E + (String × List(X))`: each leaf is a closed event value. It
//! cannot itself implement [`Operad`] lawfully because that carrier has no
//! distinguished open input and therefore no arity-one substitution identity.
//!
//! [`HierarchyOperation`] adds exactly that missing constructor. [`Hole`](HierarchyOperation::Hole)
//! is an ordered open input, [`Event`](HierarchyOperation::Event) is a
//! nullary event constant, and labelled nodes preserve the hierarchy's
//! existing ordered branching. Closed operations convert losslessly to and
//! from [`FreeHierarchy`].

use std::marker::PhantomData;

use neume_cat::Operad;
use serde::{Deserialize, Serialize};

use crate::FreeHierarchy;

/// A hierarchy expression with explicit ordered operadic input holes.
///
/// This carrier is deliberately distinct from [`FreeHierarchy`]. An event is
/// a nullary constant, while a hole is a substitutable input. Conflating those
/// constructors would erase event values when substituting identities and
/// violate the operad right-unit law.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HierarchyOperation<E> {
    /// One open input and the operadic identity.
    Hole,
    /// A closed, nullary event constant.
    Event(E),
    /// A labelled internal node with ordered operation children.
    Node {
        /// Human-readable structural label.
        label: String,
        /// Ordered child operations.
        children: Vec<Self>,
    },
}

impl<E> HierarchyOperation<E> {
    /// Construct the arity-one substitution identity.
    #[must_use]
    pub const fn hole() -> Self {
        Self::Hole
    }

    /// Construct a nullary event constant.
    #[must_use]
    pub const fn event(event: E) -> Self {
        Self::Event(event)
    }

    /// Construct a labelled operation node.
    #[must_use]
    pub fn node(label: impl Into<String>, children: Vec<Self>) -> Self {
        Self::Node {
            label: label.into(),
            children,
        }
    }

    /// Return the number of open holes, in depth-first source order.
    #[must_use]
    pub fn arity(&self) -> usize {
        match self {
            Self::Hole => 1,
            Self::Event(_) => 0,
            Self::Node { children, .. } => children.iter().map(Self::arity).sum(),
        }
    }
}

impl<E: Clone> HierarchyOperation<E> {
    /// Embed a closed initial-algebra hierarchy as an arity-zero operation.
    #[must_use]
    pub fn from_hierarchy(hierarchy: &FreeHierarchy<E>) -> Self {
        match hierarchy {
            FreeHierarchy::Leaf(event) => Self::Event(event.clone()),
            FreeHierarchy::Node { label, children } => Self::Node {
                label: label.clone(),
                children: children.iter().map(Self::from_hierarchy).collect(),
            },
        }
    }

    /// Substitute one operation into each open hole in source order.
    ///
    /// Returns `None` exactly when `inners.len() != self.arity()`.
    #[must_use]
    pub fn substitute(&self, inners: &[Self]) -> Option<Self> {
        if inners.len() != self.arity() {
            return None;
        }
        let mut inners = inners.iter().cloned();
        let result = self.substitute_from(&mut inners);
        debug_assert!(inners.next().is_none());
        Some(result)
    }

    /// Graft one operation into a single source-ordered input.
    ///
    /// All other inputs receive the identity hole, so this is the elementary
    /// partial-composition operation induced by parallel substitution.
    /// Returns `None` when `input >= self.arity()`.
    #[must_use]
    pub fn graft(&self, input: usize, replacement: &Self) -> Option<Self> {
        if input >= self.arity() {
            return None;
        }
        let mut inners = vec![Self::Hole; self.arity()];
        inners[input] = replacement.clone();
        self.substitute(&inners)
    }

    fn substitute_from<I>(&self, inners: &mut I) -> Self
    where
        I: Iterator<Item = Self>,
    {
        match self {
            Self::Hole => inners
                .next()
                .expect("substitution arity was checked before recursion"),
            Self::Event(event) => Self::Event(event.clone()),
            Self::Node { label, children } => Self::Node {
                label: label.clone(),
                children: children
                    .iter()
                    .map(|child| child.substitute_from(inners))
                    .collect(),
            },
        }
    }
}

impl<E> From<FreeHierarchy<E>> for HierarchyOperation<E> {
    fn from(hierarchy: FreeHierarchy<E>) -> Self {
        match hierarchy {
            FreeHierarchy::Leaf(event) => Self::Event(event),
            FreeHierarchy::Node { label, children } => Self::Node {
                label,
                children: children.into_iter().map(Self::from).collect(),
            },
        }
    }
}

/// A hierarchy operation could not close because input holes remain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("hierarchy operation remains open at {arity} input hole(s)")]
pub struct OpenHierarchyError {
    /// Number of unsubstituted input holes.
    pub arity: usize,
}

impl<E> TryFrom<HierarchyOperation<E>> for FreeHierarchy<E> {
    type Error = OpenHierarchyError;

    fn try_from(operation: HierarchyOperation<E>) -> Result<Self, Self::Error> {
        let arity = operation.arity();
        if arity != 0 {
            return Err(OpenHierarchyError { arity });
        }
        Ok(close(operation))
    }
}

fn close<E>(operation: HierarchyOperation<E>) -> FreeHierarchy<E> {
    match operation {
        HierarchyOperation::Hole => {
            unreachable!("only arity-zero operations reach closed conversion")
        }
        HierarchyOperation::Event(event) => FreeHierarchy::Leaf(event),
        HierarchyOperation::Node { label, children } => FreeHierarchy::Node {
            label,
            children: children.into_iter().map(close).collect(),
        },
    }
}

/// The one-color non-symmetric operad of open hierarchy expressions.
///
/// Its operations are [`HierarchyOperation`] values, arity counts explicit
/// holes, and composition substitutes distinct inner operations into holes
/// from left to right.
#[derive(Clone, Copy, Debug, Default)]
pub struct HierarchyOperad<E>(PhantomData<fn() -> E>);

impl<E> Operad for HierarchyOperad<E>
where
    E: Clone + PartialEq + Eq + std::fmt::Debug + Send + Sync + 'static,
{
    type Op = HierarchyOperation<E>;

    fn arity(operation: &Self::Op) -> usize {
        operation.arity()
    }

    fn id() -> Self::Op {
        HierarchyOperation::Hole
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Self::Op {
        outer
            .substitute(inners)
            .expect("hierarchy-operad composition arity mismatch")
    }
}

/// The canonical [`neume_cat::ColoredOperad`] view of [`HierarchyOperad`].
///
/// The hierarchy is genuinely one-colored, so this reuses
/// [`neume_cat::operad::UncoloredOperad`] instead of duplicating colored
/// substitution logic.
pub type ColoredHierarchyOperad<E> = neume_cat::operad::UncoloredOperad<HierarchyOperad<E>>;

#[cfg(test)]
mod tests {
    use neume_cat::operad::{
        ColoredOperad, ColoredOperadLaw, SingleColor, check_bounded_operad_laws,
    };

    use super::*;

    fn binary() -> HierarchyOperation<u8> {
        HierarchyOperation::node(
            "binary",
            vec![HierarchyOperation::Hole, HierarchyOperation::Hole],
        )
    }

    #[test]
    fn closed_operations_are_exactly_free_hierarchies() {
        let hierarchy = FreeHierarchy::node(
            "phrase",
            vec![FreeHierarchy::leaf(1_u8), FreeHierarchy::leaf(2)],
        );
        let operation = HierarchyOperation::from_hierarchy(&hierarchy);
        assert_eq!(operation.arity(), 0);
        assert_eq!(FreeHierarchy::try_from(operation).unwrap(), hierarchy);
        assert_eq!(
            FreeHierarchy::try_from(HierarchyOperation::<u8>::Hole),
            Err(OpenHierarchyError { arity: 1 })
        );
    }

    #[test]
    fn substitution_and_elementary_grafting_preserve_input_order() {
        let outer = binary();
        let left = HierarchyOperation::event(1);
        let right = HierarchyOperation::node("unary", vec![HierarchyOperation::Hole]);
        assert_eq!(
            outer.substitute(&[left.clone(), right.clone()]),
            Some(HierarchyOperation::node(
                "binary",
                vec![left.clone(), right.clone()]
            ))
        );
        assert_eq!(
            outer.graft(1, &left),
            Some(HierarchyOperation::node(
                "binary",
                vec![HierarchyOperation::Hole, left]
            ))
        );
        assert_eq!(outer.graft(2, &right), None);
        assert_eq!(outer.substitute(&[right]), None);
    }

    #[test]
    fn bounded_hierarchy_operad_laws_hold_for_heterogeneous_substitution() {
        let operations = [
            HierarchyOperation::Hole,
            HierarchyOperation::event(1_u8),
            HierarchyOperation::node("nullary", vec![]),
            HierarchyOperation::node("unary", vec![HierarchyOperation::Hole]),
            binary(),
        ];
        let report = check_bounded_operad_laws::<HierarchyOperad<u8>>(&operations);
        assert!(
            report.violations.is_empty(),
            "bounded hierarchy operad law failure: {:#?}",
            report.violations
        );
    }

    #[test]
    fn canonical_colored_adapter_preserves_profile_and_partial_domain() {
        type Colored = ColoredHierarchyOperad<u8>;

        assert_eq!(
            Colored::profile(&binary()),
            neume_cat::OperationProfile::new(vec![SingleColor, SingleColor], SingleColor,)
        );
        assert_eq!(Colored::identity(&SingleColor), HierarchyOperation::Hole);
        assert_eq!(
            Colored::compose(&binary(), &[HierarchyOperation::Hole]),
            None
        );
    }

    /// Deliberate countermodel for the old claim that event leaves can double
    /// as input holes. Choosing `Leaf(0)` as identity replaces every distinct
    /// event with zero under right-unit substitution.
    struct ConflatedLeafOperad;

    impl Operad for ConflatedLeafOperad {
        type Op = FreeHierarchy<u8>;

        fn arity(operation: &Self::Op) -> usize {
            operation.fold(&|_| 1, &|_, children| children.into_iter().sum())
        }

        fn id() -> Self::Op {
            FreeHierarchy::leaf(0)
        }

        fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Self::Op {
            fn replace(
                outer: &FreeHierarchy<u8>,
                inners: &mut impl Iterator<Item = FreeHierarchy<u8>>,
            ) -> FreeHierarchy<u8> {
                match outer {
                    FreeHierarchy::Leaf(_) => inners.next().unwrap(),
                    FreeHierarchy::Node { label, children } => FreeHierarchy::node(
                        label,
                        children
                            .iter()
                            .map(|child| replace(child, inners))
                            .collect(),
                    ),
                }
            }

            assert_eq!(Self::arity(outer), inners.len());
            let mut inners = inners.iter().cloned();
            replace(outer, &mut inners)
        }
    }

    #[test]
    fn conflating_closed_event_leaves_with_holes_has_a_named_unit_violation() {
        let operations = [
            FreeHierarchy::leaf(0),
            FreeHierarchy::leaf(1),
            FreeHierarchy::node("unary", vec![FreeHierarchy::leaf(1)]),
        ];
        let report = check_bounded_operad_laws::<ConflatedLeafOperad>(&operations);
        assert!(
            report
                .violations
                .iter()
                .any(|violation| { violation.law == ColoredOperadLaw::RightIdentity })
        );
    }
}
