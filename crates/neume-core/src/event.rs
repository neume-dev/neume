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

    /// Return a copy retimed to an absolute `start_tick` and `duration_ticks`.
    ///
    /// Both values saturate at zero.  This is the duration-aware counterpart
    /// to [`Event::shift`]: structural time representations such as weighted
    /// rhythm trees need to interpret one payload over a newly allocated
    /// span without knowing its concrete event type.
    #[must_use]
    fn with_timing(&self, start_tick: Ticks, duration_ticks: Ticks) -> Self;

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
#[serde(try_from = "RawMidiEvent")]
pub struct MidiEvent {
    /// Absolute tick where the note begins; non-negative.
    start_tick: Ticks,
    /// Length in ticks; non-negative.
    duration_ticks: Ticks,
    /// MIDI note number, 0..=127.
    pitch: u8,
    /// MIDI velocity, 1..=127.
    velocity: u8,
    /// MIDI channel, 0..=15.
    channel: u8,
}

#[derive(Deserialize)]
struct RawMidiEvent {
    start_tick: Ticks,
    duration_ticks: Ticks,
    pitch: u8,
    velocity: u8,
    channel: u8,
}

impl TryFrom<RawMidiEvent> for MidiEvent {
    type Error = CoreError;

    fn try_from(raw: RawMidiEvent) -> Result<Self> {
        Self::new(
            raw.start_tick,
            raw.duration_ticks,
            raw.pitch,
            raw.velocity,
            raw.channel,
        )
    }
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

    /// Absolute tick where the note begins.
    #[must_use]
    pub const fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    /// Length of the note in ticks.
    #[must_use]
    pub const fn duration_ticks(&self) -> Ticks {
        self.duration_ticks
    }

    /// MIDI note number in `0..=127`.
    #[must_use]
    pub const fn pitch(&self) -> u8 {
        self.pitch
    }

    /// MIDI velocity in `1..=127`.
    #[must_use]
    pub const fn velocity(&self) -> u8 {
        self.velocity
    }

    /// MIDI channel in `0..=15`.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        self.channel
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

    /// Return a copy with a non-negative absolute start tick.
    #[must_use]
    pub fn with_start_tick(self, start_tick: Ticks) -> Self {
        Self {
            start_tick: start_tick.max(0),
            ..self
        }
    }

    /// Return a copy with a non-negative duration.
    #[must_use]
    pub fn with_duration_ticks(self, duration_ticks: Ticks) -> Self {
        Self {
            duration_ticks: duration_ticks.max(0),
            ..self
        }
    }

    /// Return a copy with `pitch` clamped to the MIDI range.
    #[must_use]
    pub fn with_pitch(self, pitch: u8) -> Self {
        Self {
            pitch: pitch.min(127),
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

    fn with_timing(&self, start_tick: Ticks, duration_ticks: Ticks) -> Self {
        Self {
            start_tick: start_tick.max(0),
            duration_ticks: duration_ticks.max(0),
            ..*self
        }
    }

    fn event_sort_name() -> &'static str {
        "MidiEvent"
    }
}

/// A tuning-relative note whose pitch is a signed scale degree.
///
/// Unlike [`MidiEvent`], this event does not commit to a 12-EDO MIDI key.
/// A realization pass combines it with a tuning table and produces concrete
/// notes plus pitch-bend events for a fixed MIDI sink.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawDegreeEvent")]
pub struct DegreeEvent {
    start_tick: Ticks,
    duration_ticks: Ticks,
    degree: i32,
    velocity: u8,
    channel: u8,
}

#[derive(Deserialize)]
struct RawDegreeEvent {
    start_tick: Ticks,
    duration_ticks: Ticks,
    degree: i32,
    velocity: u8,
    channel: u8,
}

impl TryFrom<RawDegreeEvent> for DegreeEvent {
    type Error = CoreError;

    fn try_from(raw: RawDegreeEvent) -> Result<Self> {
        Self::new(
            raw.start_tick,
            raw.duration_ticks,
            raw.degree,
            raw.velocity,
            raw.channel,
        )
    }
}

impl DegreeEvent {
    /// Construct a validated degree event.
    pub fn new(
        start_tick: Ticks,
        duration_ticks: Ticks,
        degree: i32,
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
            degree,
            velocity,
            channel,
        })
    }

    /// Absolute tick where the note begins.
    #[must_use]
    pub const fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    /// Length of the note in ticks.
    #[must_use]
    pub const fn duration_ticks(&self) -> Ticks {
        self.duration_ticks
    }

    /// Signed scale degree relative to the tuning reference.
    #[must_use]
    pub const fn degree(&self) -> i32 {
        self.degree
    }

    /// MIDI velocity in `1..=127`.
    #[must_use]
    pub const fn velocity(&self) -> u8 {
        self.velocity
    }

    /// Preferred logical MIDI channel.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        self.channel
    }
}

impl Event for DegreeEvent {
    fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    fn duration_ticks(&self) -> Ticks {
        self.duration_ticks
    }

    fn shift(&self, ticks: Ticks) -> Self {
        Self {
            start_tick: (self.start_tick + ticks).max(0),
            ..*self
        }
    }

    fn with_timing(&self, start_tick: Ticks, duration_ticks: Ticks) -> Self {
        Self {
            start_tick: start_tick.max(0),
            duration_ticks: duration_ticks.max(0),
            ..*self
        }
    }

    fn event_sort_name() -> &'static str {
        "DegreeEvent"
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
    fn midi_with_timing_replaces_only_time_fields_and_saturates() {
        let event = MidiEvent::new(120, 240, 64, 91, 3).unwrap();
        let retimed = Event::with_timing(&event, -10, -20);
        assert_eq!(retimed.start_tick(), 0);
        assert_eq!(retimed.duration_ticks(), 0);
        assert_eq!(retimed.pitch(), 64);
        assert_eq!(retimed.velocity(), 91);
        assert_eq!(retimed.channel(), 3);
    }

    #[test]
    fn degree_with_timing_replaces_only_time_fields() {
        let event = DegreeEvent::new(120, 240, -2, 91, 3).unwrap();
        let retimed = Event::with_timing(&event, 480, 960);
        assert_eq!(retimed.start_tick(), 480);
        assert_eq!(retimed.duration_ticks(), 960);
        assert_eq!(retimed.degree(), -2);
        assert_eq!(retimed.velocity(), 91);
        assert_eq!(retimed.channel(), 3);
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

    #[test]
    fn deserialize_invalid_midi_event_is_err() {
        for json in [
            r#"{"start_tick":0,"duration_ticks":0,"pitch":60,"velocity":0,"channel":0}"#,
            r#"{"start_tick":0,"duration_ticks":0,"pitch":200,"velocity":100,"channel":0}"#,
            r#"{"start_tick":0,"duration_ticks":0,"pitch":60,"velocity":100,"channel":200}"#,
            r#"{"start_tick":-1,"duration_ticks":0,"pitch":60,"velocity":100,"channel":0}"#,
        ] {
            assert!(serde_json::from_str::<MidiEvent>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn valid_midi_event_serde_shape_is_stable() {
        let event = MidiEvent::new(120, 240, 64, 96, 3).unwrap();
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"start_tick":120,"duration_ticks":240,"pitch":64,"velocity":96,"channel":3}"#
        );
        assert_eq!(serde_json::from_str::<MidiEvent>(&json).unwrap(), event);
    }

    #[test]
    fn degree_event_supports_negative_degrees_and_event_operations() {
        let event = DegreeEvent::new(120, 240, -3, 96, 2).unwrap();
        assert_eq!(event.degree(), -3);
        assert_eq!(Event::end_tick(&event), 360);
        assert_eq!(Event::shift(&event, -200).start_tick(), 0);
        assert_eq!(DegreeEvent::event_sort_name(), "DegreeEvent");
    }

    #[test]
    fn degree_event_validates_transport_fields_on_deserialize() {
        let invalid =
            r#"{"start_tick":0,"duration_ticks":240,"degree":1,"velocity":0,"channel":0}"#;
        assert!(serde_json::from_str::<DegreeEvent>(invalid).is_err());
    }
}
