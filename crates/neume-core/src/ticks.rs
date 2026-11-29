//! Tick-based timing primitives.
//!
//! Every duration in neume is an integer count of ticks at a fixed
//! pulses-per-quarter resolution. `PPQ = 480` matches the Ableton Live
//! convention and this crate; other resolutions
//! are supported by scaling at the I/O boundary.
//!
//! A [`Meter`] is `(beats_per_bar, beat_unit)` where `beat_unit` is
//! the reciprocal of the beat note value: `4` for a quarter beat,
//! `8` for an eighth beat, and so on.

use serde::{Deserialize, Serialize};

/// Signed tick count; usable for both durations and absolute positions.
pub type Ticks = i64;

pub(crate) fn gcd(mut left: Ticks, mut right: Ticks) -> Ticks {
    while right != 0 {
        let remainder = left.rem_euclid(right);
        left = right;
        right = remainder;
    }
    left.max(1)
}

/// Pulses per quarter note.
pub const PPQ: Ticks = 480;
/// Ticks per whole note.
pub const WHOLE: Ticks = PPQ * 4;
/// Ticks per half note.
pub const HALF: Ticks = PPQ * 2;
/// Ticks per quarter note.
pub const QUARTER: Ticks = PPQ;
/// Ticks per eighth note.
pub const EIGHTH: Ticks = PPQ / 2;
/// Ticks per sixteenth note.
pub const SIXTEENTH: Ticks = PPQ / 4;
/// Ticks per 4/4 bar (the default-meter convenience constant).
pub const BAR: Ticks = QUARTER * 4;
/// Maximum number of groups expanded from a simple meter.
///
/// This keeps public and deserialized meter numerators from requesting
/// unbounded allocations when converted to a uniform
/// [`CycleForm`](crate::cycle::CycleForm).
pub const MAX_UNIFORM_CYCLE_GROUPS: u32 = 65_536;

/// Time signature pair: `(beats_per_bar, beat_unit)`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Meter {
    /// Beats per bar (numerator of the time signature).
    pub beats_per_bar: u32,
    /// Beat unit (denominator); `4` for quarter, `8` for eighth, etc.
    pub beat_unit: u32,
}

impl Meter {
    /// Construct a meter; both arguments must be positive.
    pub const fn new(beats_per_bar: u32, beat_unit: u32) -> Self {
        Self {
            beats_per_bar,
            beat_unit,
        }
    }

    /// 4/4 meter, the default for every helper that omits an explicit meter.
    pub const fn standard() -> Self {
        Self::new(4, 4)
    }

    /// Ticks per beat under this meter.
    pub const fn ticks_per_beat(self) -> Ticks {
        WHOLE / self.beat_unit as Ticks
    }

    /// Ticks per bar under this meter.
    pub const fn ticks_per_bar(self) -> Ticks {
        self.ticks_per_beat() * self.beats_per_bar as Ticks
    }

    /// View this time signature as a uniformly grouped cycle.
    ///
    /// Every beat becomes one group. The first is the cycle anchor;
    /// remaining beats are labelled unstressed. Invalid or excessively
    /// large meters safely fall back to the standard 4/4 cycle; callers
    /// that need to report the error should use [`Self::try_to_cycle`].
    #[must_use]
    pub fn to_cycle(self) -> crate::cycle::CycleForm {
        self.try_to_cycle().unwrap_or_else(|_| {
            Self::standard()
                .try_to_cycle()
                .expect("the standard meter is a valid bounded cycle")
        })
    }

    /// Fallibly expand this time signature at the default [`PPQ`].
    ///
    /// # Errors
    ///
    /// Returns a cycle validation error before allocation when the
    /// numerator is zero or exceeds [`MAX_UNIFORM_CYCLE_GROUPS`], or
    /// when the requested pulse/cycle length cannot be represented.
    pub fn try_to_cycle(self) -> Result<crate::cycle::CycleForm, crate::cycle::CycleError> {
        self.try_to_cycle_at_ppq(PPQ as u32)
    }

    /// Fallibly expand this time signature at an explicit PPQ.
    ///
    /// This is the checked conversion path for deserialized meters.
    ///
    /// # Errors
    ///
    /// Returns a cycle validation error before allocation for an
    /// invalid or excessively large meter, or an unrepresentable tick
    /// length.
    pub fn try_to_cycle_at_ppq(
        self,
        ppq: u32,
    ) -> Result<crate::cycle::CycleForm, crate::cycle::CycleError> {
        use crate::cycle::{CycleError, CycleForm, StrokeClass};

        if self.beats_per_bar == 0 {
            return Err(CycleError::EmptyGroups);
        }
        if self.beats_per_bar > MAX_UNIFORM_CYCLE_GROUPS {
            return Err(CycleError::TooManyUniformGroups {
                groups: self.beats_per_bar,
                max: MAX_UNIFORM_CYCLE_GROUPS,
            });
        }
        if self.beat_unit == 0 || ppq == 0 {
            return Err(CycleError::ZeroPulseTicks);
        }
        let whole_ticks = Ticks::from(ppq)
            .checked_mul(4)
            .ok_or(CycleError::CycleTicksOverflow)?;
        let pulse_ticks = whole_ticks / Ticks::from(self.beat_unit);
        if pulse_ticks <= 0 {
            return Err(CycleError::ZeroPulseTicks);
        }
        let group_count =
            usize::try_from(self.beats_per_bar).map_err(|_| CycleError::TooManyUniformGroups {
                groups: self.beats_per_bar,
                max: MAX_UNIFORM_CYCLE_GROUPS,
            })?;
        let groups = vec![1; group_count];
        let labels = (0..self.beats_per_bar)
            .map(|beat| {
                if beat == 0 {
                    StrokeClass::Anchor
                } else {
                    StrokeClass::Unstressed
                }
            })
            .collect();
        CycleForm::new(pulse_ticks, groups, 0, labels)
    }
}

impl Default for Meter {
    fn default() -> Self {
        Self::standard()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_meter_has_one_bar_at_bar() {
        assert_eq!(Meter::standard().ticks_per_bar(), BAR);
        assert_eq!(Meter::standard().ticks_per_beat(), QUARTER);
    }

    #[test]
    fn six_eight_meter_has_six_eighths_per_bar() {
        let m = Meter::new(6, 8);
        assert_eq!(m.ticks_per_beat(), EIGHTH);
        assert_eq!(m.ticks_per_bar(), EIGHTH * 6);
    }

    #[test]
    fn standard_meter_cycle_is_a_faithful_degenerate() {
        let meter = Meter::standard();
        assert_eq!(meter.to_cycle().cycle_ticks(), meter.ticks_per_bar());
    }

    #[test]
    fn huge_meter_is_rejected_before_uniform_group_allocation() {
        let meter = Meter::new(u32::MAX, 1);
        assert_eq!(
            meter.try_to_cycle(),
            Err(crate::cycle::CycleError::TooManyUniformGroups {
                groups: u32::MAX,
                max: MAX_UNIFORM_CYCLE_GROUPS,
            })
        );
        assert_eq!(meter.to_cycle(), Meter::standard().to_cycle());
    }
}
