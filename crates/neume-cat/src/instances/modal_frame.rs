//! Directed modal subsets embedded in the existing `N`-EDO GIS.
//!
//! A modal frame is not generally closed under every chromatic translation, so
//! it is not itself a GIS. [`DirectedSubGis`] records the faithful inclusion of
//! its ascent and descent carriers into [`PitchClassN`], where intervals and
//! translations continue to use the certified ambient GIS. Octave closure is
//! structural: every supplied degree is reduced into `Z/NZ`.

use crate::instances::n_edo::PitchClassN;
use crate::instances::zn::Zn;
use crate::laws::check_gis_model;
use crate::traits::Gis;

/// Construction failure for a directed modal sub-GIS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModalSubGisError {
    /// An ascent or descent carrier was empty.
    EmptyDirection {
        /// Direction whose carrier was empty.
        direction: &'static str,
    },
}

impl core::fmt::Display for ModalSubGisError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyDirection { direction } => {
                write!(formatter, "modal {direction} carrier must not be empty")
            }
        }
    }
}

impl std::error::Error for ModalSubGisError {}

/// Direction-dependent subsets faithfully included in [`PitchClassN<N>`].
///
/// Construction reduces every degree modulo `N`, sorts it, and removes
/// duplicates. Consequently the stored carriers are closed under octave
/// equivalence while interval calculation remains the ambient GIS operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectedSubGis<const N: u32> {
    ascent: Vec<PitchClassN<N>>,
    descent: Vec<PitchClassN<N>>,
}

impl<const N: u32> DirectedSubGis<N> {
    /// Construct a directed inclusion from raw tuning-degree indices.
    ///
    /// # Errors
    ///
    /// Returns [`ModalSubGisError::EmptyDirection`] when either direction has
    /// no admissible degree.
    pub fn new(
        ascent: impl IntoIterator<Item = u32>,
        descent: impl IntoIterator<Item = u32>,
    ) -> Result<Self, ModalSubGisError> {
        assert!(N > 0, "DirectedSubGis requires a positive ambient modulus");
        let ascent = canonical_degrees(ascent);
        let descent = canonical_degrees(descent);
        if ascent.is_empty() {
            return Err(ModalSubGisError::EmptyDirection {
                direction: "ascent",
            });
        }
        if descent.is_empty() {
            return Err(ModalSubGisError::EmptyDirection {
                direction: "descent",
            });
        }
        Ok(Self { ascent, descent })
    }

    /// Borrow the canonical ascending carrier.
    #[must_use]
    pub fn ascent(&self) -> &[PitchClassN<N>] {
        &self.ascent
    }

    /// Borrow the canonical descending carrier.
    #[must_use]
    pub fn descent(&self) -> &[PitchClassN<N>] {
        &self.descent
    }

    /// Test ascending membership after octave reduction.
    #[must_use]
    pub fn contains_ascent(&self, degree: u32) -> bool {
        self.ascent.contains(&PitchClassN::new(degree))
    }

    /// Test descending membership after octave reduction.
    #[must_use]
    pub fn contains_descent(&self, degree: u32) -> bool {
        self.descent.contains(&PitchClassN::new(degree))
    }

    /// Compute the certified ambient interval between two included degrees.
    #[must_use]
    pub fn ambient_interval(a: u32, b: u32) -> Zn<N> {
        PitchClassN::<N>::interval(&PitchClassN::new(a), &PitchClassN::new(b))
    }

    /// Translate a degree in the ambient GIS.
    #[must_use]
    pub fn ambient_translate(degree: u32, interval: &Zn<N>) -> PitchClassN<N> {
        PitchClassN::<N>::translate(&PitchClassN::new(degree), interval)
    }

    /// Check the structural octave-closure witness for both directions.
    #[must_use]
    pub fn is_octave_closed(&self) -> bool {
        self.ascent
            .iter()
            .chain(&self.descent)
            .all(|degree| PitchClassN::<N>::new(degree.value().saturating_add(N)) == *degree)
    }

    /// Certify the ambient finite GIS with Panproto and verify that both
    /// directed carriers are closed under octave equivalence.
    ///
    /// # Errors
    ///
    /// Returns a diagnostic when model construction fails, an ambient GIS law
    /// is violated, or octave closure does not hold.
    pub fn certify(&self, name: &str) -> Result<(), String> {
        let violations = check_gis_model::<PitchClassN<N>>(
            format!("{name}:PitchClassN<{N}>"),
            &PitchClassN::<N>::carrier(),
        )
        .map_err(|error| error.to_string())?;
        if !violations.is_empty() {
            return Err(format!(
                "{name} ambient GIS violates its equations: {violations:#?}"
            ));
        }
        if !self.is_octave_closed() {
            return Err(format!("{name} is not closed under octave equivalence"));
        }
        Ok(())
    }
}

fn canonical_degrees<const N: u32>(degrees: impl IntoIterator<Item = u32>) -> Vec<PitchClassN<N>> {
    let mut degrees = degrees
        .into_iter()
        .map(PitchClassN::<N>::new)
        .collect::<Vec<_>>();
    degrees.sort_unstable_by_key(|degree| degree.value());
    degrees.dedup();
    degrees
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_frame_octave_closure_passes_check_model() {
        let dorian =
            DirectedSubGis::<12>::new([0, 2, 3, 5, 7, 9, 10, 12], [12, 10, 9, 7, 5, 3, 2, 0])
                .unwrap();
        dorian.certify("dorian").unwrap();
        assert!(dorian.is_octave_closed());
        assert_eq!(
            dorian
                .ascent()
                .iter()
                .map(|degree| degree.value())
                .collect::<Vec<_>>(),
            vec![0, 2, 3, 5, 7, 9, 10]
        );
    }

    #[test]
    fn direction_sets_remain_distinct_inside_one_ambient_gis() {
        let melodic =
            DirectedSubGis::<12>::new([0, 2, 3, 5, 7, 9, 11], [0, 2, 3, 5, 7, 8, 10]).unwrap();
        assert!(melodic.contains_ascent(11));
        assert!(!melodic.contains_descent(11));
        assert_eq!(
            DirectedSubGis::<12>::ambient_translate(
                11,
                &DirectedSubGis::<12>::ambient_interval(11, 14)
            )
            .value(),
            2
        );
    }

    #[test]
    fn empty_direction_is_rejected() {
        assert_eq!(
            DirectedSubGis::<12>::new([], [0, 2, 4]).unwrap_err(),
            ModalSubGisError::EmptyDirection {
                direction: "ascent"
            }
        );
    }
}
