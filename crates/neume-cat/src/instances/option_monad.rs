//! `Option<T>` as a Functor and Monad, with full mathematical certification
//! via [`panproto_gat::check_model`] against the bundled
//! [`crate::theories::functor::theory`] and [`crate::theories::monad::theory`].
//!
//! The `Option` monad is the prototypical "failure" or "partiality" monad:
//! `pure(x) = Some(x)`, `bind(Some(x), k) = k(x)`, `bind(None, _) = None`.
//! Functor `fmap` is the standard `Option::map`. Both satisfy the relevant
//! laws on the nose; the panproto-gat certification enumerates a finite
//! base set and a finite set of sampled (Kleisli) arrows to verify
//! identity / associativity laws via `check_model`.
//!
//! # Sampled arrow set
//!
//! For the Functor certification on `A = {0, 1, 2}` we sample three
//! endomorphisms of `A`:
//!
//! - `id_a`: `x ↦ x`
//! - `succ`: `x ↦ (x + 1) mod 3`
//! - `succ2`: `x ↦ (x + 2) mod 3`
//!
//! These three arrows form the cyclic group `Z/3Z` under composition (Succ
//! generates, and `Succ ∘ Succ = Succ2`, `Succ ∘ Succ2 = Id`); this sub-monoid
//! is closed under `compose_arr`, making the `arr_assoc` associativity law
//! non-vacuous and the `map_compose` functoriality law non-trivial.
//!
//! For the Monad certification we sample four Kleisli arrows
//! `A → Option(A)`:
//!
//! - `pure_k`: `x ↦ Some(x)` (the Kleisli identity)
//! - `succ_k`: `x ↦ Some((x + 1) mod 3)`
//! - `succ2_k`: `x ↦ Some((x + 2) mod 3)` = `succ_k ∘k succ_k`
//! - `fail_k`: `x ↦ None`
//!
//! These four are closed under `compose_k`: the three non-failing arrows
//! form the cyclic group `Z/3Z`, and `fail_k` is an absorbing element
//! (any composition involving `fail_k` returns `fail_k`).

use crate::laws::ValueRoundTrip;
use crate::traits::{Functor, Monad};
use std::sync::Arc;

/// The Option functor / monad as a unit struct.
#[derive(Debug, Default, Clone, Copy)]
pub struct OptionFm;

impl Functor for OptionFm {
    type Wrapped<T> = Option<T>;

    fn fmap<A, B, F: Fn(&A) -> B>(fa: &Self::Wrapped<A>, f: F) -> Self::Wrapped<B> {
        fa.as_ref().map(f)
    }
}

impl Monad for OptionFm {
    fn pure<A>(a: A) -> Self::Wrapped<A> {
        Some(a)
    }

    fn bind<A, B, K: Fn(&A) -> Self::Wrapped<B>>(
        m: &Self::Wrapped<A>,
        k: K,
    ) -> Self::Wrapped<B> {
        m.as_ref().and_then(k)
    }
}

// ---------------------------------------------------------------------------
// Concrete sample arrows used by check_model. Each sampled arrow is reified
// as a string tag plus a Rust closure; the carrier of the `Arr` sort is the
// list of tags, and the model's `apply` / `compose_arr` interpretation runs
// the closures.
// ---------------------------------------------------------------------------

/// Encoded endomorphism of `A = {0, 1, 2}`. The three values form the cyclic
/// group `Z/3Z` under composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndoArr {
    /// `x ↦ x` (identity).
    Id,
    /// `x ↦ (x + 1) mod 3`.
    Succ,
    /// `x ↦ (x + 2) mod 3` = `Succ ∘ Succ`.
    Succ2,
}

impl EndoArr {
    /// All sampled arrows in canonical order.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![Self::Id, Self::Succ, Self::Succ2]
    }

    /// The base set `A`.
    #[must_use]
    pub fn base() -> Vec<i64> {
        vec![0, 1, 2]
    }

    /// Apply the arrow to a base value.
    #[must_use]
    pub fn apply(&self, x: i64) -> i64 {
        match self {
            Self::Id => x,
            Self::Succ => (x + 1).rem_euclid(3),
            Self::Succ2 => (x + 2).rem_euclid(3),
        }
    }

    /// Compose two arrows: `(g ∘ f)(x) = g(f(x))`. Returns the closed-set
    /// element representing the resulting endomorphism. The sub-monoid
    /// `{Id, Succ, Swap01}` is *not* closed under composition in general
    /// (e.g. `Swap01 ∘ Succ` is not one of the three), so we synthesise the
    /// composition by walking the orbit and looking up the unique matching
    /// arrow if any; if none matches we panic. The carrier-closure invariant
    /// is asserted on construction by [`Self::assert_closed`].
    #[must_use]
    pub fn compose(g: Self, f: Self) -> Self {
        // Recognise by behaviour on the base set.
        let base = Self::base();
        let composed: Vec<i64> = base.iter().map(|x| g.apply(f.apply(*x))).collect();
        for candidate in Self::all() {
            let table: Vec<i64> = base.iter().map(|x| candidate.apply(*x)).collect();
            if table == composed {
                return candidate;
            }
        }
        panic!(
            "EndoArr::compose({g:?}, {f:?}): composition not in sampled carrier; \
             extend the carrier to include all closure elements"
        );
    }

    /// Verify that the sampled carrier is closed under composition. Used by
    /// tests as a setup invariant.
    pub fn assert_closed() {
        for g in Self::all() {
            for f in Self::all() {
                let _ = Self::compose(g, f); // panics if not closed
            }
        }
    }
}

/// Encoded Kleisli arrow `A → Option(A)` for `A = {0, 1, 2}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KArr {
    /// `x ↦ Some(x)` (Kleisli identity).
    Pure,
    /// `x ↦ Some((x + 1) mod 3)`.
    Succ,
    /// `x ↦ Some((x + 2) mod 3)`.
    Succ2,
    /// `x ↦ None` (absorbing element for Kleisli composition).
    Fail,
}

impl KArr {
    /// All sampled Kleisli arrows in canonical order.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![Self::Pure, Self::Succ, Self::Succ2, Self::Fail]
    }

    /// Apply the Kleisli arrow to a base value.
    #[must_use]
    pub fn apply(&self, x: i64) -> Option<i64> {
        match self {
            Self::Pure => Some(x),
            Self::Succ => Some((x + 1).rem_euclid(3)),
            Self::Succ2 => Some((x + 2).rem_euclid(3)),
            Self::Fail => None,
        }
    }

    /// Compose two Kleisli arrows. `(g ∘k f)(x) = bind(f(x), g)`. Like
    /// [`EndoArr::compose`], synthesised by behaviour and required to land
    /// in the sampled carrier; panics if not.
    #[must_use]
    pub fn compose(g: Self, f: Self) -> Self {
        let base = EndoArr::base();
        let composed: Vec<Option<i64>> = base
            .iter()
            .map(|x| match f.apply(*x) {
                Some(y) => g.apply(y),
                None => None,
            })
            .collect();
        for candidate in Self::all() {
            let table: Vec<Option<i64>> = base.iter().map(|x| candidate.apply(*x)).collect();
            if table == composed {
                return candidate;
            }
        }
        panic!(
            "KArr::compose({g:?}, {f:?}): composition not in sampled carrier; \
             extend the carrier to include all closure elements"
        );
    }

    /// Verify Kleisli-composition closure of the sampled carrier.
    pub fn assert_closed() {
        for g in Self::all() {
            for f in Self::all() {
                let _ = Self::compose(g, f);
            }
        }
    }
}

impl ValueRoundTrip for EndoArr {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Str(
            match self {
                Self::Id => "Id",
                Self::Succ => "Succ",
                Self::Succ2 => "Succ2",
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
                other => Err(format!("EndoArr: unknown tag {other}")),
            },
            other => Err(format!("EndoArr: expected Str, got {other:?}")),
        }
    }
}

impl ValueRoundTrip for KArr {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Str(
            match self {
                Self::Pure => "Pure",
                Self::Succ => "Succ",
                Self::Succ2 => "Succ2",
                Self::Fail => "Fail",
            }
            .into(),
        )
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Str(s) => match s.as_str() {
                "Pure" => Ok(Self::Pure),
                "Succ" => Ok(Self::Succ),
                "Succ2" => Ok(Self::Succ2),
                "Fail" => Ok(Self::Fail),
                other => Err(format!("KArr: unknown tag {other}")),
            },
            other => Err(format!("KArr: expected Str, got {other:?}")),
        }
    }
}

/// The finite carrier of `FA = Option(A)` for `A = {0, 1, 2}`.
#[must_use]
pub fn option_carrier() -> Vec<Option<i64>> {
    vec![None, Some(0), Some(1), Some(2)]
}

/// A re-export so external callers can construct the Arc-wrapped closures
/// when building panproto-gat model `add_op` arguments without importing
/// `std::sync::Arc` directly.
#[must_use]
pub fn share<T: Send + Sync + 'static>(t: T) -> Arc<T> {
    Arc::new(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endo_arr_carrier_is_closed_under_composition() {
        EndoArr::assert_closed();
    }

    #[test]
    fn karr_carrier_is_closed_under_composition() {
        KArr::assert_closed();
    }

    #[test]
    fn option_fmap_matches_option_map() {
        let some = Some(5_i64);
        let none: Option<i64> = None;
        assert_eq!(OptionFm::fmap(&some, |x| x + 1), Some(6));
        assert_eq!(OptionFm::fmap(&none, |x| x + 1), None);
    }

    #[test]
    fn option_bind_matches_option_and_then() {
        let some = Some(2_i64);
        let none: Option<i64> = None;
        assert_eq!(OptionFm::bind(&some, |x| Some(x * 10)), Some(20));
        assert_eq!(OptionFm::bind(&none, |x| Some(x * 10)), None);
        assert_eq!(OptionFm::bind(&some, |_| None::<i64>), None);
    }
}
