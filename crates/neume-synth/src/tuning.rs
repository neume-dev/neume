//! Degree-to-frequency tuning tables.
//!
//! A table maps consecutive keys to degrees in a repeating period. The
//! constructors allocate during setup; [`TuningTable::key_to_hz`] is a
//! read-only calculation suitable for the audio thread.

use serde::{Deserialize, Serialize};

/// Canonical built-in tuning-table registry keys.
pub const BUILTIN_TUNING_NAMES: &[&str] = &[
    "12tet",
    "19edo",
    "22edo",
    "24edo",
    "maqam_24edo",
    "makam_53edo",
    "sruti_22",
    "neume_teaching_slendro_5",
    "slendro",
    "pelog",
    "ji_3_limit",
    "ji_5_limit",
];

/// A repeating degree-to-frequency realization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TuningTable {
    /// Registry and display name.
    pub name: String,
    /// Reference MIDI key.
    pub base_key: u8,
    /// Frequency of [`Self::base_key`].
    pub base_hz: f32,
    /// Cents of each degree within one period. Degree zero is 0 cents.
    pub cents: Vec<f64>,
    /// Size of one repeating period in cents.
    pub period_cents: f64,
}

impl TuningTable {
    /// Canonical built-in registry keys.
    #[must_use]
    pub const fn names() -> &'static [&'static str] {
        BUILTIN_TUNING_NAMES
    }

    /// Construct an equal division of the octave.
    ///
    /// # Panics
    ///
    /// Panics when `n` is zero.
    #[must_use]
    pub fn edo(n: u32) -> Self {
        assert!(n > 0, "an EDO must contain at least one degree");
        let step = 1200.0 / f64::from(n);
        Self {
            name: format!("{n}edo"),
            base_key: 69,
            base_hz: 440.0,
            cents: (0..n).map(|degree| f64::from(degree) * step).collect(),
            period_cents: 1200.0,
        }
    }

    /// Construct a repeating table from explicit cents.
    ///
    /// # Panics
    ///
    /// Panics when `cents` is empty, its first value is not zero, or the
    /// period and values are not finite and positive where required.
    #[must_use]
    pub fn from_cents(cents: Vec<f64>, period_cents: f64) -> Self {
        assert!(
            !cents.is_empty(),
            "a tuning table needs at least one degree"
        );
        assert!(
            cents[0].abs() <= f64::EPSILON,
            "degree zero must be 0 cents"
        );
        assert!(
            period_cents.is_finite() && period_cents > 0.0,
            "the tuning period must be finite and positive"
        );
        assert!(
            cents
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0 && *value < period_cents),
            "degree cents must be finite and lie within the period"
        );
        Self {
            name: "custom".to_owned(),
            base_key: 69,
            base_hz: 440.0,
            cents,
            period_cents,
        }
    }

    /// Construct an octave-repeating table from positive frequency ratios.
    ///
    /// # Panics
    ///
    /// Panics when the ratio list is empty, a numerator or denominator is
    /// zero, the first ratio is not unison, or a ratio lies outside the
    /// half-open octave `[1/1, 2/1)`.
    #[must_use]
    pub fn from_ratios(ratios: &[(u32, u32)]) -> Self {
        assert!(
            !ratios.is_empty(),
            "a tuning table needs at least one ratio"
        );
        let cents = ratios
            .iter()
            .map(|&(numerator, denominator)| {
                assert!(
                    numerator > 0 && denominator > 0,
                    "tuning ratios must be positive"
                );
                1200.0 * (f64::from(numerator) / f64::from(denominator)).log2()
            })
            .collect();
        Self::from_cents(cents, 1200.0)
    }

    /// Return this table with a registry/display name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Convert a MIDI-shaped key into Hz using Euclidean period
    /// decomposition around [`Self::base_key`].
    #[must_use]
    pub fn key_to_hz(&self, key: u8) -> f32 {
        self.degree_to_hz(i32::from(key) - i32::from(self.base_key))
    }

    /// Convert a signed degree offset from the reference into Hz.
    #[must_use]
    pub fn degree_to_hz(&self, degree: i32) -> f32 {
        let cents = self.degree_to_cents(degree);
        (f64::from(self.base_hz) * 2.0_f64.powf(cents / 1200.0)) as f32
    }

    /// Convert a signed degree offset into cents from the reference.
    #[must_use]
    pub fn degree_to_cents(&self, degree: i32) -> f64 {
        let degree_count =
            i32::try_from(self.cents.len()).expect("tuning table degree count fits i32");
        let periods = degree.div_euclid(degree_count);
        let index = degree.rem_euclid(degree_count) as usize;
        f64::from(periods) * self.period_cents + self.cents[index]
    }

    /// Resolve one of the built-in tuning-table names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "12tet" | "12edo" => Some(Self::edo(12).with_name("12tet")),
            "19edo" => Some(Self::edo(19)),
            "22edo" => Some(Self::edo(22)),
            "24edo" => Some(Self::edo(24)),
            "maqam_24edo" | "dastgah_microtonal" => Some(Self::maqam_24edo()),
            "makam_53edo" => Some(Self::makam_53edo()),
            "sruti_22" => Some(Self::sruti_22()),
            "neume_teaching_slendro_5" => Some(Self::neume_teaching_slendro_5()),
            "slendro" => Some(Self::slendro()),
            "pelog" => Some(Self::pelog()),
            "ji_3_limit" => Some(Self::ji_3_limit()),
            "ji_5_limit" => Some(Self::ji_5_limit()),
            _ => None,
        }
    }

    /// Arabic maqam quarter-tone grid.
    #[must_use]
    pub fn maqam_24edo() -> Self {
        Self::edo(24).with_name("maqam_24edo")
    }

    /// Turkish makam Holdrian-comma grid.
    #[must_use]
    pub fn makam_53edo() -> Self {
        Self::edo(53).with_name("makam_53edo")
    }

    /// One traditional unequal 22-sruti realization.
    ///
    /// Values use the commonly tabulated 4-, 3-, and 2-sruti step pattern
    /// represented by the Pythagorean limma (90.225 cents), syntonic comma
    /// (21.506 cents), and their sums.
    #[must_use]
    pub fn sruti_22() -> Self {
        Self::from_cents(
            vec![
                0.000, 90.225, 111.731, 182.404, 203.910, 294.135, 315.641, 386.314, 407.820,
                498.045, 519.551, 590.224, 611.730, 701.955, 792.180, 813.686, 884.359, 905.865,
                996.090, 1017.596, 1088.269, 1109.775,
            ],
            1200.0,
        )
        .with_name("sruti_22")
    }

    /// Representative five-degree slendro table.
    ///
    /// Gamelan tunings are instrument-specific; this table intentionally
    /// records a usable representative rather than claiming a standard.
    #[must_use]
    pub fn slendro() -> Self {
        Self::from_cents(vec![0.0, 231.0, 474.0, 717.0, 955.0], 1200.0).with_name("slendro")
    }

    /// Explicitly scoped five-degree slendro teaching coordinate.
    ///
    /// This uses the same representative cents as [`Self::slendro`] but gives
    /// tutorials a registry identity whose name does not imply a standard
    /// tuning. It is not a measurement of any particular ensemble.
    #[must_use]
    pub fn neume_teaching_slendro_5() -> Self {
        Self::from_cents(vec![0.0, 231.0, 474.0, 717.0, 955.0], 1200.0)
            .with_name("neume_teaching_slendro_5")
    }

    /// Representative seven-degree pelog table.
    ///
    /// As with slendro, individual ensembles vary.
    #[must_use]
    pub fn pelog() -> Self {
        Self::from_cents(vec![0.0, 133.0, 276.0, 548.0, 680.0, 819.0, 1092.0], 1200.0)
            .with_name("pelog")
    }

    /// Seven-degree 3-limit Pythagorean realization.
    #[must_use]
    pub fn ji_3_limit() -> Self {
        Self::from_ratios(&[
            (1, 1),
            (9, 8),
            (81, 64),
            (4, 3),
            (3, 2),
            (27, 16),
            (243, 128),
        ])
        .with_name("ji_3_limit")
    }

    /// Seven-degree 5-limit just major realization.
    #[must_use]
    pub fn ji_5_limit() -> Self {
        Self::from_ratios(&[(1, 1), (9, 8), (5, 4), (4, 3), (3, 2), (5, 3), (15, 8)])
            .with_name("ji_5_limit")
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::note_to_hz;

    #[test]
    fn twelve_edo_matches_midi_reference() {
        let tuning = TuningTable::edo(12);
        assert!((tuning.key_to_hz(69) - note_to_hz(69)).abs() < f32::EPSILON);
        assert!((tuning.key_to_hz(60) - note_to_hz(60)).abs() < 0.000_1);
    }

    #[test]
    fn twenty_four_edo_advances_by_a_quarter_tone() {
        let tuning = TuningTable::edo(24);
        let expected = 440.0 * 2.0_f32.powf(50.0 / 1200.0);
        assert!((tuning.key_to_hz(70) - expected).abs() < 0.000_1);
    }

    #[test]
    fn ratios_become_cents() {
        let tuning = TuningTable::from_ratios(&[(1, 1), (3, 2)]);
        assert_eq!(tuning.cents[0], 0.0);
        assert!((tuning.cents[1] - 701.955).abs() < 0.001);
    }

    #[test]
    fn negative_degrees_use_euclidean_periods() {
        let tuning = TuningTable::edo(12);
        assert!((tuning.key_to_hz(68) - note_to_hz(68)).abs() < 0.000_1);
    }

    #[test]
    fn sruti_table_is_unequal() {
        let tuning = TuningTable::sruti_22();
        assert_eq!(tuning.cents.len(), 22);
        let steps: Vec<_> = tuning
            .cents
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .collect();
        let equal_step = 1200.0 / 22.0;
        assert!(steps.iter().any(|step| (*step - equal_step).abs() > 1.0));
    }

    #[test]
    fn scoped_slendro_name_resolves_without_claiming_a_standard() {
        let teaching = TuningTable::named("neume_teaching_slendro_5").unwrap();
        assert_eq!(teaching.name, "neume_teaching_slendro_5");
        assert_eq!(teaching.cents, TuningTable::slendro().cents);
        assert!(TuningTable::names().contains(&teaching.name.as_str()));
    }
}
