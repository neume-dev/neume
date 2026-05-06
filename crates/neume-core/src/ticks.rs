//! Tick-based timing primitives.
//!
//! Every duration in neume is an integer count of ticks at a fixed
//! pulses-per-quarter resolution. `PPQ = 480` matches the Ableton Live
//! convention and the legacy Python implementation; other resolutions
//! are supported by scaling at the I/O boundary.
//!
//! A [`Meter`] is `(beats_per_bar, beat_unit)` where `beat_unit` is
//! the reciprocal of the beat note value: `4` for a quarter beat,
//! `8` for an eighth beat, and so on.

use serde::{Deserialize, Serialize};

/// Signed tick count; usable for both durations and absolute positions.
pub type Ticks = i64;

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
}
