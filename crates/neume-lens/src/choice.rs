//! Choice lens: deterministic weighted selection among variants.
//!
//! Given a list of `(weight, value)` pairs, picks one value
//! deterministically against a seed-driven PRNG. Used by foreign-DSL
//! bridges to materialise constructs like Tidal's `<a b c>`
//! alternation or weighted-variant Markov generators.
//!
//! ## Mathematical structure
//!
//! The choice lens is a function `(Vec<(Weight, T)>, Seed) → T`. It
//! samples from the categorical distribution with parameters
//! `weights / sum(weights)`. Under a fixed seed, the function is
//! deterministic (the same seed picks the same variant); under
//! `seed = None` the choice samples from the system entropy.
//!
//! ## Laws
//!
//! - **Single-variant collapse**: `choose([(w, v)], _) ≡ v` for any
//!   positive weight `w`. Verified by `single_variant_returns_it`.
//! - **Seed reproducibility**: `choose(variants, Some(s)) =
//!   choose(variants, Some(s))`. Verified by `seeded_is_reproducible`.
//! - **Weight-zero exclusion**: a variant with `weight = 0.0` is
//!   never selected (when other variants have positive weight).
//!   Verified by `zero_weight_never_selected`.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// One weighted variant.
#[derive(Clone, Debug)]
pub struct WeightedVariant<T: Clone> {
    /// Non-negative selection weight.
    pub weight: f64,
    /// The carried value.
    pub value: T,
}

impl<T: Clone> WeightedVariant<T> {
    /// Convenience constructor.
    pub fn new(weight: f64, value: T) -> Self {
        Self {
            weight: weight.max(0.0),
            value,
        }
    }
}

/// Sample one variant from a weighted list.
///
/// Returns `None` if the list is empty or every weight is zero.
/// Otherwise returns a clone of the chosen `value`. Deterministic
/// under a given `seed`.
#[must_use]
pub fn choose<T: Clone>(
    variants: &[WeightedVariant<T>],
    seed: Option<u64>,
) -> Option<T> {
    let total: f64 = variants.iter().map(|v| v.weight.max(0.0)).sum();
    if total <= 0.0 {
        return None;
    }
    let mut rng = match seed {
        Some(s) => ChaCha8Rng::seed_from_u64(s),
        None => ChaCha8Rng::seed_from_u64(rand::rng().random()),
    };
    let r: f64 = rng.random_range(0.0..total);
    let mut acc = 0.0;
    for v in variants {
        acc += v.weight.max(0.0);
        if r < acc {
            return Some(v.value.clone());
        }
    }
    // Numerical edge: if `r == total` due to rounding, return the last
    // positive-weight variant.
    variants
        .iter()
        .rev()
        .find(|v| v.weight > 0.0)
        .map(|v| v.value.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_variants_yields_none() {
        let v: Vec<WeightedVariant<u32>> = Vec::new();
        assert_eq!(choose(&v, Some(0)), None);
    }

    #[test]
    fn all_zero_weights_yields_none() {
        let v = vec![
            WeightedVariant::new(0.0, 1u32),
            WeightedVariant::new(0.0, 2u32),
        ];
        assert_eq!(choose(&v, Some(0)), None);
    }

    #[test]
    fn single_variant_returns_it() {
        let v = vec![WeightedVariant::new(1.0, "only")];
        assert_eq!(choose(&v, Some(123)), Some("only"));
    }

    #[test]
    fn seeded_is_reproducible() {
        let v = vec![
            WeightedVariant::new(1.0, "a"),
            WeightedVariant::new(1.0, "b"),
            WeightedVariant::new(1.0, "c"),
        ];
        let a = choose(&v, Some(42));
        let b = choose(&v, Some(42));
        assert_eq!(a, b);
    }

    #[test]
    fn zero_weight_never_selected() {
        let v = vec![
            WeightedVariant::new(0.0, "never"),
            WeightedVariant::new(1.0, "always"),
        ];
        for s in 0..200u64 {
            assert_eq!(choose(&v, Some(s)), Some("always"));
        }
    }

    #[test]
    fn weighted_distribution_skews_to_heavier_variant() {
        // Variant "heavy" has weight 9, "light" has weight 1. Over
        // 1000 samples we expect ~900 heavy. Test a loose bound to
        // avoid CI flakiness with seeded chacha (deterministic, so
        // the count is exact for a given seed range).
        let v = vec![
            WeightedVariant::new(9.0, "heavy"),
            WeightedVariant::new(1.0, "light"),
        ];
        let mut heavy = 0;
        for s in 0..1000u64 {
            if choose(&v, Some(s)) == Some("heavy") {
                heavy += 1;
            }
        }
        // 900 ± 50 is a comfortable bound for a 90% prior under 1000
        // independent samples (the actual count is deterministic).
        assert!(
            (850..=950).contains(&heavy),
            "heavy variant chosen {heavy} times out of 1000; expected ~900"
        );
    }

    #[test]
    fn negative_weights_treated_as_zero() {
        let v = vec![
            WeightedVariant::new(-5.0, "bad"),
            WeightedVariant::new(1.0, "good"),
        ];
        for s in 0..50u64 {
            assert_eq!(choose(&v, Some(s)), Some("good"));
        }
    }
}
