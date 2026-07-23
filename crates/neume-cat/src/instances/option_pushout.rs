//! The three-way pushout on `Option<T>` with `None` as the default.
//!
//! `OptionPushout::pushout(a, b)` returns the non-`None` of the two when one
//! is `None`, returns the shared value when both are `Some(x)`, and reports a
//! [`PushoutConflict`] for conflicting `Some(x)` / `Some(y)` values.
//!
//! This is the simplest non-trivial pushout: every neume Genre is composed
//! pointwise from this scheme over a record schema. The mathematical content
//! is verified by [`panproto_gat::check_model`] against
//! [`crate::theories::colimit::theory`] on a small carrier `{None, Some(0)}`
//! (the smallest carrier on which all three axioms have at least one true
//! distinguishing assignment).

use crate::laws::ValueRoundTrip;

/// Two concrete values that cannot be merged by [`OptionPushout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushoutConflict {
    /// The value supplied by the left branch.
    pub left: i64,
    /// The value supplied by the right branch.
    pub right: i64,
}

impl std::fmt::Display for PushoutConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cannot push out conflicting values {} and {}",
            self.left, self.right
        )
    }
}

impl std::error::Error for PushoutConflict {}

/// A wrapper around `Option<i64>` carrying the three-way pushout operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OptionPushout(pub Option<i64>);

impl OptionPushout {
    /// The default value (`None`).
    #[must_use]
    pub const fn default_value() -> Self {
        Self(None)
    }

    /// The three-way pushout: `pushout(default, x) = x`, `pushout(x, default) = x`,
    /// and `pushout(x, x) = x`.
    ///
    /// # Errors
    ///
    /// Returns [`PushoutConflict`] when both inputs contain different values.
    pub fn pushout(a: &Self, b: &Self) -> Result<Self, PushoutConflict> {
        match (a.0, b.0) {
            (None, _) => Ok(*b),
            (_, None) => Ok(*a),
            (Some(x), Some(y)) if x == y => Ok(*a),
            (Some(left), Some(right)) => Err(PushoutConflict { left, right }),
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

impl ValueRoundTrip for OptionPushout {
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
                "OptionPushout::from_modelvalue: expected Null or Int, got {other:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cedes_to_value() {
        let n = OptionPushout(None);
        let s = OptionPushout(Some(7));
        assert_eq!(OptionPushout::pushout(&n, &s), Ok(s));
        assert_eq!(OptionPushout::pushout(&s, &n), Ok(s));
    }

    #[test]
    fn idempotent() {
        let s = OptionPushout(Some(42));
        assert_eq!(OptionPushout::pushout(&s, &s), Ok(s));
        let n = OptionPushout(None);
        assert_eq!(OptionPushout::pushout(&n, &n), Ok(n));
    }

    #[test]
    fn pushout_conflict_is_err() {
        let error = OptionPushout::pushout(&OptionPushout(Some(1)), &OptionPushout(Some(2)))
            .expect_err("different concrete values must conflict");
        assert_eq!(error, PushoutConflict { left: 1, right: 2 });
    }
}
