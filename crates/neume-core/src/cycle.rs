//! Pointed, labelled cyclic meter forms.
//!
//! [`CycleForm`] retains the internal grouping that an ordinary time
//! signature erases. A 7/8 bar may therefore be represented as
//! `[2, 2, 3]`, and a sixteen-pulse tala as `[4, 4, 4, 4]`, while all
//! consumers still share one authoritative cycle length.

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::ticks::{Meter, Ticks};

/// Musical role attached to the beginning of one cycle group.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeClass {
    /// Marked cycle origin: sam, gong, clave one, or downbeat.
    Anchor,
    /// Strong group onset.
    Stressed,
    /// Weak group onset.
    Unstressed,
    /// Empty or waved group, such as teental matra nine.
    Khali,
    /// Tradition-specific named stroke stratum.
    Open(String),
}

/// Validation error returned by [`CycleForm::new`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CycleError {
    /// A pulse must occupy a positive number of ticks.
    #[error("cycle pulse length must be positive")]
    ZeroPulseTicks,
    /// A cycle must contain at least one group.
    #[error("cycle must contain at least one group")]
    EmptyGroups,
    /// Every group must contain at least one pulse.
    #[error("cycle group {index} has zero pulses")]
    ZeroGroup {
        /// Index of the empty group.
        index: usize,
    },
    /// The anchor phase must lie inside the cycle.
    #[error("cycle anchor {anchor} is outside pulse count {pulse_count}")]
    AnchorOutOfRange {
        /// Invalid anchor phase.
        anchor: u32,
        /// Total pulse count.
        pulse_count: u32,
    },
    /// Each group must carry exactly one label.
    #[error("cycle has {groups} groups but {labels} group labels")]
    LabelCount {
        /// Number of groups.
        groups: usize,
        /// Number of labels.
        labels: usize,
    },
    /// Summing the groups overflowed the pulse-count carrier.
    #[error("cycle pulse count exceeds u32")]
    PulseCountOverflow,
    /// Multiplying the pulse length by the pulse count overflowed ticks.
    #[error("cycle tick length exceeds i64")]
    CycleTicksOverflow,
    /// Uniform meter expansion is bounded before allocating its groups.
    #[error("uniform cycle has {groups} groups; maximum supported is {max}")]
    TooManyUniformGroups {
        /// Requested meter numerator.
        groups: u32,
        /// Allocation safety limit.
        max: u32,
    },
}

/// A pointed, labelled ordered composition of a cyclic pulse count.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct CycleForm {
    pulse_ticks: Ticks,
    groups: Vec<u32>,
    anchor: u32,
    group_labels: Vec<StrokeClass>,
}

impl CycleForm {
    /// Construct and validate a cycle.
    ///
    /// # Errors
    ///
    /// Returns [`CycleError`] when the pulse length or any group is
    /// zero, the label count differs from the group count, the anchor
    /// lies outside the cycle, or the pulse count overflows `u32`.
    pub fn new(
        pulse_ticks: Ticks,
        groups: Vec<u32>,
        anchor: u32,
        group_labels: Vec<StrokeClass>,
    ) -> Result<Self, CycleError> {
        if pulse_ticks <= 0 {
            return Err(CycleError::ZeroPulseTicks);
        }
        if groups.is_empty() {
            return Err(CycleError::EmptyGroups);
        }
        if let Some(index) = groups.iter().position(|group| *group == 0) {
            return Err(CycleError::ZeroGroup { index });
        }
        if groups.len() != group_labels.len() {
            return Err(CycleError::LabelCount {
                groups: groups.len(),
                labels: group_labels.len(),
            });
        }
        let pulse_count = groups
            .iter()
            .try_fold(0_u32, |sum, group| sum.checked_add(*group))
            .ok_or(CycleError::PulseCountOverflow)?;
        if anchor >= pulse_count {
            return Err(CycleError::AnchorOutOfRange {
                anchor,
                pulse_count,
            });
        }
        pulse_ticks
            .checked_mul(Ticks::from(pulse_count))
            .ok_or(CycleError::CycleTicksOverflow)?;
        Ok(Self {
            pulse_ticks,
            groups,
            anchor,
            group_labels,
        })
    }

    /// Number of ticks in one pulse.
    #[must_use]
    pub const fn pulse_ticks(&self) -> Ticks {
        self.pulse_ticks
    }

    /// Ordered group composition.
    #[must_use]
    pub fn groups(&self) -> &[u32] {
        &self.groups
    }

    /// Marked anchor phase.
    #[must_use]
    pub const fn anchor(&self) -> u32 {
        self.anchor
    }

    /// Labels corresponding one-to-one with [`groups`](Self::groups).
    #[must_use]
    pub fn group_labels(&self) -> &[StrokeClass] {
        &self.group_labels
    }

    /// Total number of pulses in one cycle.
    #[must_use]
    pub fn pulse_count(&self) -> u32 {
        self.groups.iter().copied().sum()
    }

    /// Total number of ticks in one cycle.
    #[must_use]
    pub fn cycle_ticks(&self) -> Ticks {
        self.pulse_ticks
            .checked_mul(Ticks::from(self.pulse_count()))
            .expect("CycleForm construction validates tick multiplication")
    }

    /// Pulse phase of `tick`, reduced into this cycle.
    #[must_use]
    pub fn phase_of(&self, tick: Ticks) -> u32 {
        tick.div_euclid(self.pulse_ticks)
            .rem_euclid(Ticks::from(self.pulse_count())) as u32
    }

    /// Index of the group containing `phase`.
    ///
    /// Phases outside the cycle are reduced modulo the pulse count.
    #[must_use]
    pub fn group_of(&self, phase: u32) -> usize {
        let phase = phase % self.pulse_count();
        let mut boundary = 0_u32;
        for (index, group) in self.groups.iter().enumerate() {
            boundary += *group;
            if phase < boundary {
                return index;
            }
        }
        unreachable!("validated non-empty cycle covers every reduced phase")
    }

    /// Tick offset of every group onset, including tick zero.
    #[must_use]
    pub fn group_boundaries(&self) -> Vec<Ticks> {
        let mut pulse = 0_u32;
        self.groups
            .iter()
            .map(|group| {
                let boundary = Ticks::from(pulse) * self.pulse_ticks;
                pulse += *group;
                boundary
            })
            .collect()
    }

    /// Whether `tick` lands on the marked anchor phase.
    #[must_use]
    pub fn is_anchor(&self, tick: Ticks) -> bool {
        self.phase_of(tick) == self.anchor
    }

    /// Translation in the phase ring that carries `phase` to the anchor.
    #[must_use]
    pub fn rotation_to_anchor(&self, phase: u32) -> u32 {
        CyclePhase::new(phase, self.pulse_count())
            .interval_to(CyclePhase::new(self.anchor, self.pulse_count()))
    }
}

/// Validated serde wire representation for [`CycleForm`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleFormWire {
    /// Ticks per pulse.
    pub pulse_ticks: Ticks,
    /// Ordered group composition.
    pub groups: Vec<u32>,
    /// Marked anchor phase.
    pub anchor: u32,
    /// One label per group.
    pub group_labels: Vec<StrokeClass>,
}

impl TryFrom<CycleFormWire> for CycleForm {
    type Error = CycleError;

    fn try_from(wire: CycleFormWire) -> Result<Self, Self::Error> {
        Self::new(
            wire.pulse_ticks,
            wire.groups,
            wire.anchor,
            wire.group_labels,
        )
    }
}

impl<'de> Deserialize<'de> for CycleForm {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        CycleFormWire::deserialize(deserializer)?
            .try_into()
            .map_err(serde::de::Error::custom)
    }
}

/// Runtime-modulus phase-ring element used by [`CycleForm`].
///
/// Its action is addition modulo `modulus`, the same action certified
/// for `Zn<P>` by neume-cat at representative const moduli.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CyclePhase {
    value: u32,
    modulus: u32,
}

impl CyclePhase {
    /// Construct a reduced phase.
    #[must_use]
    pub fn new(value: u32, modulus: u32) -> Self {
        assert!(modulus > 0, "validated cycles have a nonzero phase modulus");
        Self {
            value: value % modulus,
            modulus,
        }
    }

    /// Translation carrying `self` to `target`.
    #[must_use]
    pub fn interval_to(self, target: Self) -> u32 {
        assert_eq!(self.modulus, target.modulus, "phase moduli must match");
        ((u64::from(target.value) + u64::from(self.modulus) - u64::from(self.value))
            % u64::from(self.modulus)) as u32
    }

    /// Apply a translation in this phase ring.
    #[must_use]
    pub fn act(self, translation: u32) -> Self {
        let value = (u64::from(self.value) + u64::from(translation)) % u64::from(self.modulus);
        Self::new(value as u32, self.modulus)
    }

    /// Reduced representative.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.value
    }
}

/// Meter payload carried by timeline segments.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeterSpec {
    /// Ordinary time signature without an internal grouping.
    Simple(Meter),
    /// Pointed, grouped cyclic meter.
    Cycle(CycleForm),
}

impl MeterSpec {
    /// Authoritative length of one bar or cycle.
    #[must_use]
    pub fn cycle_ticks(&self) -> Ticks {
        match self {
            Self::Simple(meter) => meter.ticks_per_bar(),
            Self::Cycle(cycle) => cycle.cycle_ticks(),
        }
    }
}

impl From<Meter> for MeterSpec {
    fn from(value: Meter) -> Self {
        Self::Simple(value)
    }
}

impl From<CycleForm> for MeterSpec {
    fn from(value: CycleForm) -> Self {
        Self::Cycle(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::{EIGHTH, QUARTER};

    fn labels(len: usize) -> Vec<StrokeClass> {
        (0..len)
            .map(|index| {
                if index == 0 {
                    StrokeClass::Anchor
                } else {
                    StrokeClass::Stressed
                }
            })
            .collect()
    }

    #[test]
    fn additive_cycle_has_authoritative_phase_and_boundaries() {
        let cycle = CycleForm::new(EIGHTH, vec![2, 2, 3], 0, labels(3)).unwrap();
        assert_eq!(cycle.pulse_count(), 7);
        assert_eq!(cycle.cycle_ticks(), 7 * EIGHTH);
        assert_eq!(cycle.group_boundaries(), vec![0, 2 * EIGHTH, 4 * EIGHTH]);
        assert_eq!(cycle.group_of(6), 2);
        assert!(cycle.is_anchor(7 * EIGHTH));
    }

    #[test]
    fn representative_groupings_retain_their_structure() {
        let teental = CycleForm::new(QUARTER, vec![4, 4, 4, 4], 0, labels(4)).unwrap();
        let adi = CycleForm::new(QUARTER, vec![4, 2, 2], 0, labels(3)).unwrap();
        let kopanitsa = CycleForm::new(EIGHTH, vec![2, 2, 3, 2, 2], 0, labels(5)).unwrap();
        assert_eq!(teental.pulse_count(), 16);
        assert_eq!(adi.pulse_count(), 8);
        assert_eq!(kopanitsa.pulse_count(), 11);
    }

    #[test]
    fn rejects_incoherent_cycles() {
        assert_eq!(
            CycleForm::new(QUARTER, vec![4, 4], 0, labels(1)),
            Err(CycleError::LabelCount {
                groups: 2,
                labels: 1
            })
        );
        assert!(matches!(
            CycleForm::new(QUARTER, vec![4], 4, labels(1)),
            Err(CycleError::AnchorOutOfRange { .. })
        ));
    }

    #[test]
    fn deserialization_revalidates_malicious_wire_values() {
        for json in [
            r#"{"pulse_ticks":0,"groups":[4],"anchor":0,"group_labels":["anchor"]}"#,
            r#"{"pulse_ticks":480,"groups":[],"anchor":0,"group_labels":[]}"#,
            r#"{"pulse_ticks":480,"groups":[4],"anchor":4,"group_labels":["anchor"]}"#,
            r#"{"pulse_ticks":480,"groups":[4,4],"anchor":0,"group_labels":["anchor"]}"#,
            r#"{"pulse_ticks":9223372036854775807,"groups":[2],"anchor":0,"group_labels":["anchor"]}"#,
        ] {
            assert!(serde_json::from_str::<CycleForm>(json).is_err(), "{json}");
        }
    }
}
