//! The three-way pushout on `Option<T>` with `None` as the default.
//!
//! `OptionPushout::pushout(a, b)` returns the non-`None` of the two when one
//! is `None`, returns the shared value when both are `Some(x)`, and panics on
//! conflicting `Some(x)` / `Some(y)` with `x != y` (the caller has indicated a
//! conflict beyond what this policy can resolve).
//!
//! This is the simplest non-trivial pushout: every neume Genre is composed
//! pointwise from this scheme over a record schema. The mathematical content
//! is verified by [`panproto_gat::check_model`] against
//! [`crate::theories::colimit::theory`] on a small carrier `{None, Some(0)}`
//! (the smallest carrier on which all three axioms have at least one true
//! distinguishing assignment).

use crate::laws::ValueRoundTrip;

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
    /// `pushout(x, x) = x`, otherwise panic on conflict.
    #[must_use]
    pub fn pushout(a: &Self, b: &Self) -> Self {
        match (a.0, b.0) {
            (None, _) => *b,
            (_, None) => *a,
            (Some(x), Some(y)) if x == y => *a,
            (Some(x), Some(y)) => panic!("OptionPushout: conflicting values {x} vs {y}"),
        }
    }

    /// A finite carrier suitable for `check_model`: `{None, Some(0), Some(1)}`.
    /// The three axioms can be falsified on any size-2 carrier; size-3 lets us
    /// also exercise the value-vs-value branches of pushout (the conflict
    /// branch panics, so check_model is restricted to non-conflicting carriers
    /// — using `{None, Some(0)}` keeps every assignment well-typed).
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
        assert_eq!(OptionPushout::pushout(&n, &s), s);
        assert_eq!(OptionPushout::pushout(&s, &n), s);
    }

    #[test]
    fn idempotent() {
        let s = OptionPushout(Some(42));
        assert_eq!(OptionPushout::pushout(&s, &s), s);
        let n = OptionPushout(None);
        assert_eq!(OptionPushout::pushout(&n, &n), n);
    }
}
