//! The length-`N` cyclic non-empty list comonad.
//!
//! The non-empty list (or "cofree comonad over the identity functor", or
//! "stream comonad" in finite presentation) is the prototypical
//! non-trivial comonad. Here we fix length `N` to keep the carrier finite
//! and identify the head of the list with the *focus*. `extract` returns the
//! focus; `extend` produces a new list whose `i`-th entry is the supplied
//! function applied to the list rotated left by `i`.
//!
//! Concretely for `N = 3` and a list `[x, y, z]`:
//!   - `extract([x, y, z]) = x`
//!   - `extend(f, [x, y, z]) = [f([x, y, z]), f([y, z, x]), f([z, x, y])]`
//!
//! This is a comonad: each entry of the extension is the focused view of a
//! progressively-rotated version of the input. The three comonad laws hold
//! by direct calculation; the panproto-gat certification enumerates a small
//! finite carrier (sub-set of `A^N` plus closed sub-monoid of co-Kleisli
//! arrows).

use crate::laws::ValueRoundTrip;
use crate::traits::{Comonad, Functor};

/// A length-3 cyclic non-empty list with elements drawn from `i64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CycList3 {
    /// Elements `[x, y, z]`; focus is `x`.
    pub elems: [i64; 3],
}

impl CycList3 {
    /// Construct from a fixed-length array.
    #[must_use]
    pub const fn new(elems: [i64; 3]) -> Self {
        Self { elems }
    }

    /// Rotate left by one (the focus becomes the previous second element).
    #[must_use]
    pub fn rotate_left(self) -> Self {
        Self {
            elems: [self.elems[1], self.elems[2], self.elems[0]],
        }
    }
}

impl ValueRoundTrip for CycList3 {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::List(
            self.elems
                .iter()
                .map(|n| panproto_gat::ModelValue::Int(*n))
                .collect(),
        )
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::List(items) if items.len() == 3 => {
                let mut elems = [0_i64; 3];
                for (i, item) in items.iter().enumerate() {
                    match item {
                        panproto_gat::ModelValue::Int(n) => elems[i] = *n,
                        other => {
                            return Err(format!("CycList3: expected Int at {i}, got {other:?}"));
                        }
                    }
                }
                Ok(Self { elems })
            }
            other => Err(format!(
                "CycList3: expected List of length 3, got {other:?}"
            )),
        }
    }
}

/// The cyclic-list comonad as a unit struct.
#[derive(Debug, Default, Clone, Copy)]
pub struct CycListComonad;

impl Functor for CycListComonad {
    type Wrapped<T> = [T; 3];

    fn fmap<A, B, F: Fn(&A) -> B>(fa: &Self::Wrapped<A>, f: F) -> Self::Wrapped<B> {
        [f(&fa[0]), f(&fa[1]), f(&fa[2])]
    }
}

impl Comonad for CycListComonad {
    fn extract<A: Clone>(wa: &Self::Wrapped<A>) -> A {
        wa[0].clone()
    }

    fn extend<A: Clone, B, K: Fn(&Self::Wrapped<A>) -> B>(
        wa: &Self::Wrapped<A>,
        k: K,
    ) -> Self::Wrapped<B> {
        let r0: [A; 3] = [wa[0].clone(), wa[1].clone(), wa[2].clone()];
        let r1: [A; 3] = [wa[1].clone(), wa[2].clone(), wa[0].clone()];
        let r2: [A; 3] = [wa[2].clone(), wa[0].clone(), wa[1].clone()];
        [k(&r0), k(&r1), k(&r2)]
    }
}

// ----- Concrete CycList3 extend / extract used for check_model -------------

impl CycList3 {
    /// `extract` for CycList3: return the focused (first) element.
    #[must_use]
    pub fn extract(&self) -> i64 {
        self.elems[0]
    }

    /// `extend` for CycList3 with a co-Kleisli arrow over CycList3.
    #[must_use]
    pub fn extend<F: Fn(&CycList3) -> i64>(&self, f: F) -> CycList3 {
        let r0 = *self;
        let r1 = self.rotate_left();
        let r2 = self.rotate_left().rotate_left();
        CycList3::new([f(&r0), f(&r1), f(&r2)])
    }
}

/// Encoded co-Kleisli arrow `CycList3 → i64`.
///
/// We sample a small *closed* sub-monoid of co-Kleisli arrows:
///
/// - `Head`: `[x, y, z] ↦ x` (the co-Kleisli identity `extract_k`).
/// - `Second`: `[x, y, z] ↦ y`.
/// - `Third`: `[x, y, z] ↦ z`.
///
/// Co-Kleisli composition `(g ∘ck f)(wa) = g(extend(f, wa))`. For these
/// three arrows the composition is closed under {Head, Second, Third}:
/// the result of `extend(f, [x, y, z])` is `[f([x, y, z]), f([y, z, x]),
/// f([z, x, y])]`; applying `g = Head` to this list returns the head, which
/// equals `f([x, y, z]) = f` applied to the input. So `Head ∘ck f = f` for
/// any `f` — exactly the comonad left-unit law in Kleisli form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoKArr {
    /// `[x, y, z] ↦ x` (Kleisli identity).
    Head,
    /// `[x, y, z] ↦ y`.
    Second,
    /// `[x, y, z] ↦ z`.
    Third,
}

impl CoKArr {
    /// All sampled arrows in canonical order.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![Self::Head, Self::Second, Self::Third]
    }

    /// Apply the co-Kleisli arrow to a wrapped value.
    #[must_use]
    pub fn apply(&self, wa: &CycList3) -> i64 {
        match self {
            Self::Head => wa.elems[0],
            Self::Second => wa.elems[1],
            Self::Third => wa.elems[2],
        }
    }

    /// Co-Kleisli composition `(g ∘ck f)(wa) = g(extend(f, wa))`. The result
    /// of `extend(f, wa)` is determined by `f`'s effect on the three rotations
    /// of `wa`; subsequently extracting the head/second/third recovers a
    /// specific rotation of `f`'s behaviour. Concretely:
    ///
    /// - `Head ∘ck f = f` (Kleisli identity is the right identity, but Head
    ///   on the left simply extracts the head of `extend(f, wa)`, which is
    ///   `f(wa)`, equal to `f` applied to the input).
    /// - `Second ∘ck Head = Second`.
    /// - `Second ∘ck Second = Third`.
    /// - `Second ∘ck Third = Head`.
    /// - `Third ∘ck Head = Third`.
    /// - `Third ∘ck Second = Head`.
    /// - `Third ∘ck Third = Second`.
    ///
    /// These rules establish that {Head, Second, Third} is closed under
    /// co-Kleisli composition and forms a cyclic structure under composition
    /// (specifically, Head is the identity and Second/Third generate a Z/3Z
    /// quotient).
    #[must_use]
    pub fn compose(g: Self, f: Self) -> Self {
        // Verify by computing on a representative input: take wa = [0, 1, 2]
        // and a few rotations; check what `g(extend(f, wa))` resolves to for
        // each (g, f) pair. The carrier is then identified by which of the
        // three sampled arrows produces the same i64 output.
        let probe = CycList3::new([10, 20, 30]);
        let composed = g.apply(&probe.extend(|wa| f.apply(wa)));
        for candidate in Self::all() {
            if candidate.apply(&probe) == composed {
                return candidate;
            }
        }
        panic!("CoKArr::compose({g:?}, {f:?}): result {composed} not in sampled carrier");
    }

    /// Assert that the sampled carrier is closed under composition.
    pub fn assert_closed() {
        for g in Self::all() {
            for f in Self::all() {
                let _ = Self::compose(g, f);
            }
        }
    }
}

impl ValueRoundTrip for CoKArr {
    fn to_modelvalue(&self) -> panproto_gat::ModelValue {
        panproto_gat::ModelValue::Str(
            match self {
                Self::Head => "Head",
                Self::Second => "Second",
                Self::Third => "Third",
            }
            .into(),
        )
    }

    fn from_modelvalue(v: &panproto_gat::ModelValue) -> Result<Self, String> {
        match v {
            panproto_gat::ModelValue::Str(s) => match s.as_str() {
                "Head" => Ok(Self::Head),
                "Second" => Ok(Self::Second),
                "Third" => Ok(Self::Third),
                other => Err(format!("CoKArr: unknown tag {other}")),
            },
            other => Err(format!("CoKArr: expected Str, got {other:?}")),
        }
    }
}

/// A small carrier of CycList3 values. We use lists drawn from
/// `{[0,0,0], [1,2,3], [3,1,2], [2,3,1]}` — the three non-identity ones are
/// cyclic permutations of each other under `rotate_left`, so the action of
/// `extend(f, ·)` for any `f ∈ CoKArr` stays inside this carrier.
#[must_use]
pub fn small_carrier() -> Vec<CycList3> {
    vec![
        CycList3::new([0, 0, 0]),
        CycList3::new([1, 2, 3]),
        CycList3::new([2, 3, 1]),
        CycList3::new([3, 1, 2]),
    ]
}

/// The base set `A = {0, 1, 2, 3}` for the comonad certification.
#[must_use]
pub fn base() -> Vec<i64> {
    vec![0, 1, 2, 3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cokarr_carrier_is_closed() {
        CoKArr::assert_closed();
    }

    #[test]
    fn extract_returns_head() {
        let l = CycList3::new([5, 6, 7]);
        assert_eq!(l.extract(), 5);
    }

    #[test]
    fn extend_with_extract_k_is_identity() {
        let l = CycList3::new([5, 6, 7]);
        // extract_k is Head: applies Head (i.e. extract) to each rotation, so
        // extend(Head, [5,6,7]) = [Head([5,6,7]), Head([6,7,5]), Head([7,5,6])]
        //                       = [5, 6, 7] = l.
        let e = l.extend(|wa| CoKArr::Head.apply(wa));
        assert_eq!(e, l);
    }

    #[test]
    fn extract_after_extend_recovers_arrow() {
        let l = CycList3::new([5, 6, 7]);
        for arr in CoKArr::all() {
            let e = l.extend(|wa| arr.apply(wa));
            // extract(extend(f, wa)) should equal apply_ck(f, wa) — the
            // comonad left-identity in Kleisli form.
            assert_eq!(e.extract(), arr.apply(&l));
        }
    }

    #[test]
    fn small_carrier_is_closed_under_extend() {
        for wa in small_carrier() {
            for arr in CoKArr::all() {
                let e = wa.extend(|w| arr.apply(w));
                assert!(
                    small_carrier().contains(&e),
                    "extend({arr:?}, {wa:?}) = {e:?} not in carrier"
                );
            }
        }
    }
}
