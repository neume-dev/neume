//! `Option<T>` as an Applicative Functor, with full mathematical
//! certification via [`panproto_gat::check_model`] against the bundled
//! [`crate::theories::applicative::theory`].
//!
//! The Applicative theory requires a richer sampled arrow set than the
//! Functor theory because it must include every `const_arr(c)` for `c` in
//! the base carrier. We therefore use the 6-element arrow set
//! `{Id, Succ, Succ2, Const0, Const1, Const2}` and the corresponding
//! 7-element FArr = `Option<Arr>` carrier.

use crate::instances::option_monad::option_carrier;
use crate::laws::ValueRoundTrip;
use crate::traits::{Applicative, Functor};

/// The applicative arrow alphabet for `A = {0, 1, 2}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppArr {
    /// `x ↦ x`.
    Id,
    /// `x ↦ (x + 1) mod 3`.
    Succ,
    /// `x ↦ (x + 2) mod 3`.
    Succ2,
    /// `x ↦ 0`.
    Const0,
    /// `x ↦ 1`.
    Const1,
    /// `x ↦ 2`.
    Const2,
}

impl AppArr {
    /// All sampled arrows in canonical order.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::Id,
            Self::Succ,
            Self::Succ2,
            Self::Const0,
            Self::Const1,
            Self::Const2,
        ]
    }

    /// The base set `A = {0, 1, 2}`.
    #[must_use]
    pub fn base() -> Vec<i64> {
        vec![0, 1, 2]
    }

    /// Apply to a base value.
    #[must_use]
    pub fn apply(&self, x: i64) -> i64 {
        match self {
            Self::Id => x,
            Self::Succ => (x + 1).rem_euclid(3),
            Self::Succ2 => (x + 2).rem_euclid(3),
            Self::Const0 => 0,
            Self::Const1 => 1,
            Self::Const2 => 2,
        }
    }

    /// Constant-function constructor: returns the unique arrow with
    /// `apply(arr, x) = c` for every `x`.
    #[must_use]
    pub fn const_of(c: i64) -> Self {
        let c = ((c % 3) + 3) % 3;
        match c {
            0 => Self::Const0,
            1 => Self::Const1,
            2 => Self::Const2,
            _ => unreachable!(),
        }
    }
}

impl ValueRoundTrip for AppArr {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Str(
            match self {
                Self::Id => "Id",
                Self::Succ => "Succ",
                Self::Succ2 => "Succ2",
                Self::Const0 => "Const0",
                Self::Const1 => "Const1",
                Self::Const2 => "Const2",
            }
            .into(),
        )
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Str(s) => match s.as_str() {
                "Id" => Ok(Self::Id),
                "Succ" => Ok(Self::Succ),
                "Succ2" => Ok(Self::Succ2),
                "Const0" => Ok(Self::Const0),
                "Const1" => Ok(Self::Const1),
                "Const2" => Ok(Self::Const2),
                other => Err(format!("AppArr: unknown tag {other}")),
            },
            other => Err(format!("AppArr: expected Str, got {other:?}")),
        }
    }
}

/// `FArr = Option<AppArr>` carrier. 7 elements (None + 6 Some variants).
#[must_use]
pub fn farr_carrier() -> Vec<Option<AppArr>> {
    let mut out = vec![None];
    for a in AppArr::all() {
        out.push(Some(a));
    }
    out
}

impl ValueRoundTrip for Option<AppArr> {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        match self {
            None => panproto_gat::ModelValue::Null,
            Some(a) => a.to_modelvalue(),
        }
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Null => Ok(None),
            other => AppArr::from_modelvalue(other).map(Some),
        }
    }
}

/// The applicative for `Option`. Implements both `Functor` and `Applicative`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OptionAp;

impl Functor for OptionAp {
    type Wrapped<T> = Option<T>;

    fn fmap<A, B, F: Fn(&A) -> B>(fa: &Self::Wrapped<A>, f: F) -> Self::Wrapped<B> {
        fa.as_ref().map(f)
    }
}

impl Applicative for OptionAp {
    fn pure<A>(a: A) -> Self::Wrapped<A> {
        Some(a)
    }

    fn ap<A, B, F: Fn(&A) -> B>(
        ff: &Self::Wrapped<F>,
        fa: &Self::Wrapped<A>,
    ) -> Self::Wrapped<B> {
        match (ff, fa) {
            (Some(f), Some(a)) => Some(f(a)),
            _ => None,
        }
    }
}

/// `ap` for the specific `FArr = Option<AppArr>` and `FA = Option<i64>` case
/// used by `check_model`. Lifts AppArr's apply into the Option applicative.
#[must_use]
pub fn ap_concrete(ff: &Option<AppArr>, fa: &Option<i64>) -> Option<i64> {
    match (ff, fa) {
        (Some(f), Some(x)) => Some(f.apply(*x)),
        _ => None,
    }
}

/// `pure_arr` for the concrete instance: just `Some(arr)`.
#[must_use]
pub fn pure_arr_concrete(arr: &AppArr) -> Option<AppArr> {
    Some(*arr)
}

/// The base/wrapped/arr carriers used by `check_applicative_model`.
#[must_use]
pub fn base_carrier() -> Vec<i64> {
    AppArr::base()
}

/// The wrapped carrier for `FA`.
#[must_use]
pub fn wrapped_carrier() -> Vec<Option<i64>> {
    option_carrier()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apparr_apply_matches_const_of() {
        for c in AppArr::base() {
            let arr = AppArr::const_of(c);
            for x in AppArr::base() {
                assert_eq!(arr.apply(x), c);
            }
        }
    }

    #[test]
    fn ap_lifts_function_application() {
        let ff = Some(AppArr::Succ);
        let fa = Some(1_i64);
        assert_eq!(ap_concrete(&ff, &fa), Some(2));
        assert_eq!(ap_concrete(&None, &fa), None);
        assert_eq!(ap_concrete(&ff, &None), None);
    }

    #[test]
    fn option_ap_obeys_basic_laws_inline() {
        // pure-identity inline check: ap(pure(id), fa) == fa
        for fa in option_carrier() {
            let lifted = pure_arr_concrete(&AppArr::Id);
            assert_eq!(ap_concrete(&lifted, &fa), fa);
        }
        // homomorphism inline check: ap(pure(f), pure(x)) == pure(apply(f, x))
        for f in AppArr::all() {
            for x in AppArr::base() {
                let lhs = ap_concrete(&pure_arr_concrete(&f), &Some(x));
                let rhs = Some(f.apply(x));
                assert_eq!(lhs, rhs);
            }
        }
    }
}
