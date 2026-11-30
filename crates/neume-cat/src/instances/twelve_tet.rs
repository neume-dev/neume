//! 12-tone equal temperament as a special case of `N`-EDO.
//!
//! Provided as a named convenience so that downstream code can refer to
//! `TwelveTet` / `PitchClass12` without naming the const parameter. The full
//! GIS structure is the same as [`crate::instances::n_edo::PitchClassN<12>`].

use crate::instances::n_edo::PitchClassN;
use crate::instances::zn::Zn;

/// The chromatic interval group of 12-TET.
pub type Z12 = Zn<12>;

/// A pitch class in 12-TET. Alias of [`crate::instances::n_edo::PitchClassN<12>`].
pub type PitchClass12 = PitchClassN<12>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::{Gis, Group, GroupAction};

    #[test]
    fn interval_then_translate_round_trips() {
        for a in PitchClass12::carrier() {
            for b in PitchClass12::carrier() {
                let g = PitchClass12::interval(&a, &b);
                assert_eq!(PitchClass12::translate(&a, &g), b);
            }
        }
    }

    #[test]
    fn translate_then_interval_round_trips() {
        for a in PitchClass12::carrier() {
            for g in Z12::carrier() {
                let b = PitchClass12::translate(&a, &g);
                assert_eq!(PitchClass12::interval(&a, &b), g);
            }
        }
    }

    #[test]
    fn identity_action_is_identity() {
        for a in PitchClass12::carrier() {
            assert_eq!(a.act(&Z12::identity()), a);
        }
    }

    #[test]
    fn action_is_compatible() {
        for a in PitchClass12::carrier() {
            for g in Z12::carrier() {
                for h in Z12::carrier() {
                    assert_eq!(a.act(&g.op(&h)), a.act(&g).act(&h));
                }
            }
        }
    }
}
