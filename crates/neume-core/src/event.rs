//! Single-MIDI-note event.

use serde::{Deserialize, Serialize};

use crate::ticks::Ticks;
use crate::{CoreError, Result};

/// One MIDI note event with absolute tick positions.
///
/// Velocity 0 is reserved for NoteOff in MIDI semantics; `Event`
/// constructors reject it. Pitch ranges are 0..=127, channel 0..=15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Event {
    /// Absolute tick where the note begins; non-negative.
    pub start_tick: Ticks,
    /// Length in ticks; non-negative. A duration of 0 is an
    /// instantaneous trigger.
    pub duration_ticks: Ticks,
    /// MIDI note number, 0..=127.
    pub pitch: u8,
    /// MIDI velocity, 1..=127.
    pub velocity: u8,
    /// MIDI channel, 0..=15.
    pub channel: u8,
}

impl Event {
    /// Construct an event, validating every field.
    pub fn new(
        start_tick: Ticks,
        duration_ticks: Ticks,
        pitch: u8,
        velocity: u8,
        channel: u8,
    ) -> Result<Self> {
        if start_tick < 0 {
            return Err(CoreError::InvalidField {
                field: "start_tick",
                reason: "must be >= 0".into(),
            });
        }
        if duration_ticks < 0 {
            return Err(CoreError::InvalidField {
                field: "duration_ticks",
                reason: "must be >= 0".into(),
            });
        }
        if pitch > 127 {
            return Err(CoreError::InvalidField {
                field: "pitch",
                reason: "must be in 0..=127".into(),
            });
        }
        if velocity == 0 || velocity > 127 {
            return Err(CoreError::InvalidField {
                field: "velocity",
                reason: "must be in 1..=127".into(),
            });
        }
        if channel > 15 {
            return Err(CoreError::InvalidField {
                field: "channel",
                reason: "must be in 0..=15".into(),
            });
        }
        Ok(Self {
            start_tick,
            duration_ticks,
            pitch,
            velocity,
            channel,
        })
    }

    /// Convenience constructor that elides validation; intended for
    /// internal call-sites that have just produced known-valid values.
    pub(crate) const fn new_unchecked(
        start_tick: Ticks,
        duration_ticks: Ticks,
        pitch: u8,
        velocity: u8,
        channel: u8,
    ) -> Self {
        Self {
            start_tick,
            duration_ticks,
            pitch,
            velocity,
            channel,
        }
    }

    /// Absolute tick position when the note ends.
    pub const fn end_tick(self) -> Ticks {
        self.start_tick + self.duration_ticks
    }

    /// Return a copy with `start_tick` shifted by `ticks`, saturating at zero.
    pub fn shift(self, ticks: Ticks) -> Self {
        Self {
            start_tick: (self.start_tick + ticks).max(0),
            ..self
        }
    }

    /// Return a copy with the pitch transposed, clamped to 0..=127.
    pub fn transpose(self, semitones: i32) -> Self {
        let p = i32::from(self.pitch) + semitones;
        Self {
            pitch: p.clamp(0, 127) as u8,
            ..self
        }
    }

    /// Return a copy with `velocity` set, clamped to 1..=127.
    pub fn with_velocity(self, velocity: u8) -> Self {
        let clamped = velocity.clamp(1, 127);
        Self {
            velocity: clamped,
            ..self
        }
    }

    /// Return a copy with `channel` set; out-of-range values are clamped.
    pub fn with_channel(self, channel: u8) -> Self {
        Self {
            channel: channel.min(15),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_rejects_zero_velocity() {
        assert!(matches!(
            Event::new(0, 240, 60, 0, 0),
            Err(CoreError::InvalidField {
                field: "velocity",
                ..
            })
        ));
    }

    #[test]
    fn constructor_rejects_pitch_overflow() {
        assert!(matches!(
            Event::new(0, 240, 200, 100, 0),
            Err(CoreError::InvalidField { field: "pitch", .. })
        ));
    }

    #[test]
    fn end_tick_is_start_plus_duration() {
        let e = Event::new(100, 240, 60, 100, 0).unwrap();
        assert_eq!(e.end_tick(), 340);
    }

    #[test]
    fn shift_saturates_at_zero() {
        let e = Event::new(50, 240, 60, 100, 0).unwrap();
        assert_eq!(e.shift(-1000).start_tick, 0);
    }

    #[test]
    fn transpose_clamps_to_midi_range() {
        let e = Event::new(0, 240, 60, 100, 0).unwrap();
        assert_eq!(e.transpose(200).pitch, 127);
        assert_eq!(e.transpose(-200).pitch, 0);
    }
}
