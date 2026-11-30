//! Universal music-theory primitives.
//!
//! A music theory, factored to its algebraic essence, is a
//! category-with-action on a domain. Stripped to the minimum, this
//! consists of five orthogonal primitives:
//!
//! - [`Cardinality`]: the size and quotient structure of the domain.
//! - [`Algebra`]: the structure of the transformation set.
//! - [`Action`]: how the algebra acts on the domain.
//! - [`Metric`]: optional similarity structure.
//! - [`Order`]: how musical events are temporally arranged.
//!
//! Each per-axis Features struct embeds the relevant subset of these
//! primitives in addition to its own axis-specific feature
//! dimensions.

use serde::{Deserialize, Serialize};

/// Whether the domain is finite, countably infinite, continuous, or
/// unconstrained at the theory level.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardinalityKind {
    /// Finite domain.
    Finite,
    /// Countably infinite domain.
    Countable,
    /// Continuous (real-valued) domain.
    Continuous,
    /// Unconstrained at the theory level (the default sentinel).
    #[default]
    Free,
}

/// If the domain is a quotient, which kind.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuotientKind {
    /// Toric quotient, e.g. Z/12 from Z under octave equivalence.
    Torus,
    /// Orbifold, e.g. Tymoczko's S^n / S_n voice-leading spaces.
    Orbifold,
    /// Tree quotient, e.g. prolongational reduction.
    Tree,
    /// Graph quotient.
    Graph,
    /// The domain is known to be a quotient, but its kind is unspecified.
    #[default]
    Free,
}

/// The size and quotient structure of a domain.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cardinality {
    /// Whether the domain is finite, countable, continuous, or free.
    pub kind: CardinalityKind,
    /// The cardinality when `kind == Finite`.
    pub n: Option<i64>,
    /// Quotient kind. `None` means the domain is not represented as a
    /// quotient; `Some(Free)` means it is a quotient of unspecified kind.
    pub quotient_kind: Option<QuotientKind>,
}

impl Cardinality {
    /// Whether the domain is represented as a quotient of a covering space.
    #[must_use]
    pub const fn is_quotient(&self) -> bool {
        self.quotient_kind.is_some()
    }
}

/// Algebraic structure of the transformation set.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlgebraKind {
    /// Group: invertible composition.
    Group,
    /// Monoid: associative composition with identity.
    Monoid,
    /// Groupoid: invertible morphisms but partial composition.
    Groupoid,
    /// General category: associative composition with identities.
    Category,
    /// Unconstrained (default sentinel).
    #[default]
    Free,
}

/// The structure of the transformation set.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Algebra {
    /// Algebraic kind of the transformation set.
    pub kind: AlgebraKind,
    /// Whether transformations commute.
    pub is_abelian: bool,
    /// Whether the algebra is finitely generated.
    pub is_finitely_generated: bool,
    /// Named generators (e.g. `["T1"]`, `["P","L","R"]`).
    pub generators: Vec<String>,
}

impl Algebra {
    /// Create an algebra; matches the Python default of
    /// `is_finitely_generated = true`.
    pub fn new() -> Self {
        Self {
            is_finitely_generated: true,
            ..Self::default()
        }
    }
}

/// How an algebra acts on a domain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Action {
    /// Every pair of points connected by some transformation.
    pub is_transitive: bool,
    /// No nontrivial fixed points.
    pub is_free: bool,
    /// Whether a canonical fundamental domain exists.
    pub has_fundamental_domain: bool,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            is_transitive: false,
            is_free: false,
            has_fundamental_domain: true,
        }
    }
}

impl Action {
    /// Whether the action is regular, meaning both transitive and free.
    #[must_use]
    pub const fn is_regular(&self) -> bool {
        self.is_transitive && self.is_free
    }
}

/// Distance / similarity structure on a domain.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MetricKind {
    /// No metric structure.
    #[serde(rename = "none")]
    None,
    /// L1 (Manhattan) distance.
    #[serde(rename = "L1")]
    L1,
    /// L2 (Euclidean) distance.
    #[serde(rename = "L2")]
    L2,
    /// L-infinity (Chebyshev) distance.
    #[serde(rename = "Linfty")]
    LInfty,
    /// Edit / Levenshtein distance.
    #[serde(rename = "edit")]
    Edit,
    /// Discrete (0-1) metric.
    #[serde(rename = "discrete")]
    Discrete,
    /// Common-tone distance for set classes.
    #[serde(rename = "common_tone")]
    CommonTone,
    /// User-supplied metric.
    #[serde(rename = "user")]
    User,
    /// Free / unspecified (default sentinel).
    #[serde(rename = "free")]
    #[default]
    Free,
}

/// Optional similarity structure on a domain.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Metric {
    /// Which metric (or none).
    pub kind: MetricKind,
    /// Whether the metric may be zero on distinct points.
    pub is_pseudometric: bool,
}

/// Order structure on temporally arranged events.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderKind {
    /// Total linear order.
    Linear,
    /// Cyclic order.
    Cyclic,
    /// Tree order.
    Tree,
    /// Directed graph order.
    Graph,
    /// Partial order.
    Poset,
    /// Free / unconstrained (default sentinel).
    #[default]
    Free,
}

/// Temporal / structural ordering of events.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Order {
    /// Kind of order.
    pub kind: OrderKind,
    /// Whether events repeat with a fixed period. This is independent of
    /// [`OrderKind`]: a cyclic ordering need not specify a numeric period.
    pub is_periodic: bool,
    /// Period length (in `period_unit` units).
    pub period: Option<f64>,
    /// Anchor unit string for `period` (e.g. `"bar"`, `"beat"`).
    pub period_unit: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardinality_default_is_free() {
        let c = Cardinality::default();
        assert_eq!(c.kind, CardinalityKind::Free);
        assert!(c.n.is_none());
        assert!(!c.is_quotient());
    }

    #[test]
    fn algebra_new_sets_finitely_generated() {
        let a = Algebra::new();
        assert!(a.is_finitely_generated);
        assert_eq!(a.kind, AlgebraKind::Free);
    }

    #[test]
    fn action_default_has_fundamental_domain() {
        let a = Action::default();
        assert!(a.has_fundamental_domain);
        assert!(!a.is_regular());
    }

    #[test]
    fn metric_kind_round_trips_through_serde() {
        let m = Metric {
            kind: MetricKind::LInfty,
            is_pseudometric: true,
        };
        let s = serde_json::to_string(&m).unwrap();
        assert!(s.contains("Linfty"));
        let back: Metric = serde_json::from_str(&s).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn order_kind_serialises_as_snake_case() {
        let o = Order {
            kind: OrderKind::Cyclic,
            is_periodic: true,
            period: Some(4.0),
            period_unit: Some("bar".into()),
        };
        let s = serde_json::to_string(&o).unwrap();
        assert!(s.contains("\"cyclic\""));
    }
}
