//! The `Event` trait and the concrete `MidiEvent` realization.
//!
//! `Event` is the abstract algebraic spine of a musical event: a thing with
//! a start tick and a duration, that can be shifted in time. Concrete event
//! types (currently [`MidiEvent`], with `SvaraEvent`, `MaqamEvent`,
//! `JiEvent`, etc. to follow as user-authored recipes bind them) implement
//! the trait and add domain-specific fields and operations on top.
//!
//! Every event type also has a parallel panproto `Schema` (declared via
//! [`event_schema`] / [`MidiEvent::schema`]) so instances flow through
//! `panproto-lens`, `panproto-mig`, and `panproto-vcs` pipelines without
//! ad-hoc serialisation.

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

use crate::ticks::Ticks;
use crate::{CoreError, Result};

/// The abstract algebraic spine of an event.
///
/// Every concrete event type carries an absolute `start_tick` and a
/// `duration_ticks`, can be shifted in time, and is fully round-trippable
/// through `serde`. Domain-specific operations (pitch, velocity, channel,
/// microtonal shift, ornament insertion, ...) live on the concrete type's
/// inherent methods, not on this trait.
pub trait Event:
    Clone + Debug + PartialEq + Serialize + for<'de> Deserialize<'de> + Send + Sync + 'static
{
    /// Absolute start tick of the event.
    fn start_tick(&self) -> Ticks;

    /// Length of the event in ticks. A duration of 0 is an instantaneous trigger.
    fn duration_ticks(&self) -> Ticks;

    /// Absolute tick position when the event ends.
    #[inline]
    fn end_tick(&self) -> Ticks {
        self.start_tick() + self.duration_ticks()
    }

    /// Return a copy with the `start_tick` shifted by `ticks`, saturating at zero.
    #[must_use]
    fn shift(&self, ticks: Ticks) -> Self;

    /// The name of the panproto sort under which this event type registers.
    /// Used by [`crate::pattern::Pattern`] when emitting a parallel panproto
    /// `Schema` for the pattern.
    fn event_sort_name() -> &'static str;
}

/// One MIDI note event with absolute tick positions.
///
/// Velocity 0 is reserved for NoteOff in MIDI semantics; the validated
/// [`MidiEvent::new`] constructor rejects it. Pitch ranges are 0..=127,
/// channel 0..=15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MidiEvent {
    /// Absolute tick where the note begins; non-negative.
    pub start_tick: Ticks,
    /// Length in ticks; non-negative.
    pub duration_ticks: Ticks,
    /// MIDI note number, 0..=127.
    pub pitch: u8,
    /// MIDI velocity, 1..=127.
    pub velocity: u8,
    /// MIDI channel, 0..=15.
    pub channel: u8,
}

impl MidiEvent {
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
    pub const fn new_unchecked(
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

    /// Return a copy with the pitch transposed, clamped to 0..=127.
    #[must_use]
    pub fn transpose(self, semitones: i32) -> Self {
        let p = i32::from(self.pitch) + semitones;
        Self {
            pitch: p.clamp(0, 127) as u8,
            ..self
        }
    }

    /// Return a copy with `velocity` set, clamped to 1..=127.
    #[must_use]
    pub fn with_velocity(self, velocity: u8) -> Self {
        let clamped = velocity.clamp(1, 127);
        Self {
            velocity: clamped,
            ..self
        }
    }

    /// Return a copy with `channel` set; out-of-range values are clamped.
    #[must_use]
    pub fn with_channel(self, channel: u8) -> Self {
        Self {
            channel: channel.min(15),
            ..self
        }
    }
}

impl Event for MidiEvent {
    #[inline]
    fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    #[inline]
    fn duration_ticks(&self) -> Ticks {
        self.duration_ticks
    }

    #[inline]
    fn shift(&self, ticks: Ticks) -> Self {
        Self {
            start_tick: (self.start_tick + ticks).max(0),
            ..*self
        }
    }

    fn event_sort_name() -> &'static str {
        "MidiEvent"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_rejects_zero_velocity() {
        assert!(matches!(
            MidiEvent::new(0, 240, 60, 0, 0),
            Err(CoreError::InvalidField {
                field: "velocity",
                ..
            })
        ));
    }

    #[test]
    fn constructor_rejects_pitch_overflow() {
        assert!(matches!(
            MidiEvent::new(0, 240, 200, 100, 0),
            Err(CoreError::InvalidField { field: "pitch", .. })
        ));
    }

    #[test]
    fn end_tick_is_start_plus_duration() {
        let e = MidiEvent::new(100, 240, 60, 100, 0).unwrap();
        assert_eq!(Event::end_tick(&e), 340);
    }

    #[test]
    fn shift_saturates_at_zero() {
        let e = MidiEvent::new(50, 240, 60, 100, 0).unwrap();
        assert_eq!(Event::shift(&e, -1000).start_tick, 0);
    }

    #[test]
    fn transpose_clamps_to_midi_range() {
        let e = MidiEvent::new(0, 240, 60, 100, 0).unwrap();
        assert_eq!(e.transpose(200).pitch, 127);
        assert_eq!(e.transpose(-200).pitch, 0);
    }
}
