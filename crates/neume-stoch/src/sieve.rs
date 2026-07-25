//! Stochastic conditioning through the certified residue-class sieve carrier.

pub use neume_cat::instances::sieve::{MAX_NORMAL_PERIOD, Residue, Sieve, SieveError, SieveNormal};

use crate::{Mass, MassError};

/// Build the membership predicate consumed by [`Mass::condition`].
pub fn membership<'a, A>(
    sieve: &'a Sieve,
    key: impl Fn(&A) -> i64 + 'a,
) -> impl Fn(&A) -> bool + 'a {
    move |value| sieve.contains(key(value))
}

/// Restrict a finite distribution to values selected by a sieve.
///
/// This adapter preserves the categorical sieve as the single source of
/// membership semantics and reuses [`Mass::condition`] for exact
/// renormalization.
///
/// # Errors
///
/// Returns [`MassError::Overflow`] if exact renormalization overflows. Returns
/// `Ok(None)` when the sieve excludes the distribution's complete support.
pub fn condition_mass<A: Ord + Clone>(
    mass: &Mass<A>,
    sieve: &Sieve,
    key: impl Fn(&A) -> i64,
) -> Result<Option<Mass<A>>, MassError> {
    mass.condition(membership(sieve, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mass_conditioning_reuses_mass_and_sieve_abstractions() {
        let mass = Mass::weighted([(1, 0_i64), (1, 1), (1, 2), (1, 3)]).unwrap();
        let evens = condition_mass(
            &mass,
            &Sieve::class(2, 0).expect("valid residue"),
            |value| *value,
        )
        .unwrap()
        .unwrap();
        assert_eq!(evens.support().copied().collect::<Vec<_>>(), vec![0, 2]);
        assert!(
            condition_mass(&mass, &Sieve::Empty, |value| *value)
                .unwrap()
                .is_none()
        );
    }
}
