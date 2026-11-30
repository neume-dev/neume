//! A partial default-mediated merge on `Option<i64>`.
//!
//! `OptionDefaultMerge::merge(a, b)` returns the non-`None` of the two when one
//! is `None`, returns the shared value when both are `Some(x)`, and reports a
//! [`MergeConflict`] for conflicting `Some(x)` / `Some(y)` values.
//!
//! This is a small pointed partial algebra, not a categorical pushout. The
//! mathematical content
//! is verified by [`panproto_gat::check_model`] against
//! [`crate::theories::default_merge::theory`] on `{None, Some(0)}`
//! (the smallest carrier on which all three axioms have at least one true
//! distinguishing assignment).

use crate::laws::ValueRoundTrip;

/// Two concrete values that cannot be merged by [`OptionDefaultMerge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeConflict {
    /// The value supplied by the left branch.
    pub left: i64,
    /// The value supplied by the right branch.
    pub right: i64,
}

impl std::fmt::Display for MergeConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cannot merge conflicting values {} and {}",
            self.left, self.right
        )
    }
}

impl std::error::Error for MergeConflict {}

/// A wrapper around `Option<i64>` carrying a default-mediated merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OptionDefaultMerge(pub Option<i64>);

impl OptionDefaultMerge {
    /// The default value (`None`).
    #[must_use]
    pub const fn default_value() -> Self {
        Self(None)
    }

    /// Merge compatible values with `None` as a two-sided default.
    ///
    /// # Errors
    ///
    /// Returns [`MergeConflict`] when both inputs contain different values.
    pub fn merge(a: &Self, b: &Self) -> Result<Self, MergeConflict> {
        match (a.0, b.0) {
            (None, _) => Ok(*b),
            (_, None) => Ok(*a),
            (Some(x), Some(y)) if x == y => Ok(*a),
            (Some(left), Some(right)) => Err(MergeConflict { left, right }),
        }
    }

    /// A finite carrier suitable for `check_model`: `{None, Some(0)}`.
    ///
    /// Both values exercise the default and idempotence branches while keeping
    /// every enumerated assignment within the compatible domain.
    #[must_use]
    pub fn small_carrier() -> Vec<Self> {
        vec![Self(None), Self(Some(0))]
    }
}

impl ValueRoundTrip for OptionDefaultMerge {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        match self.0 {
            None => panproto_gat::ModelValue::Null,
            Some(n) => panproto_gat::ModelValue::Int(n),
        }
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Null => Ok(Self(None)),
            panproto_gat::ModelValue::Int(n) => Ok(Self(Some(*n))),
            other => Err(format!(
                "OptionDefaultMerge::from_modelvalue: expected Null or Int, got {other:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cedes_to_value() {
        let n = OptionDefaultMerge(None);
        let s = OptionDefaultMerge(Some(7));
        assert_eq!(OptionDefaultMerge::merge(&n, &s), Ok(s));
        assert_eq!(OptionDefaultMerge::merge(&s, &n), Ok(s));
    }

    #[test]
    fn idempotent() {
        let s = OptionDefaultMerge(Some(42));
        assert_eq!(OptionDefaultMerge::merge(&s, &s), Ok(s));
        let n = OptionDefaultMerge(None);
        assert_eq!(OptionDefaultMerge::merge(&n, &n), Ok(n));
    }

    #[test]
    fn incompatible_values_conflict() {
        let error =
            OptionDefaultMerge::merge(&OptionDefaultMerge(Some(1)), &OptionDefaultMerge(Some(2)))
                .expect_err("different concrete values must conflict");
        assert_eq!(error, MergeConflict { left: 1, right: 2 });
    }
}
