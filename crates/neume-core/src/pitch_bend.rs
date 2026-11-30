//! `PitchBendEvent`: continuous-pitch automation on a single MIDI
//! channel, encoded as a 14-bit signed bend value plus a span over
//! which the bend is held.
//!
//! ## Why a first-class Event variant
//!
//! Every foreign DSL with continuous-pitch automation needs to
//! round-trip through neume:
//!
//! * Tidal's `~>` operator between pitches (glide / portamento).
//! * Lilypond's `\glissando` connecting two notes.
//! * ABC's `~` ornament (slide).
//! * MusicXML's `<pitch-bend>` and `<slide>`.
//! * MIDI's own Pitch Bend message (status `0xE_`).
//!
//! Without a discrete pitch-bend event variant, every foreign-side
//! glide degrades to a step quantisation in the neume target, which
//! breaks the section law of the bridge lens. This module is the
//! R8 extension closing that gap structurally.
//!
//! ## Encoding
//!
//! The 14-bit MIDI pitch-bend range `0..=16383` is mapped to a
//! signed `i16` value in `[-8192, +8191]`. `0` is no bend; positive
//! values bend up by the synth's configured semitone range
//! (typically ±2 semitones; some synths configure ±12 or ±24).
//! Conversion helpers ([`PitchBendEvent::to_midi14`],
//! [`PitchBendEvent::from_midi14`]) move between signed and 14-bit
//! unsigned forms.
//!
//! ## Identity
//!
//! `value == 0` is the neutral / no-bend event: emitted at note
//! boundaries to reset the bend register so subsequent notes start
//! cleanly. The renderer can elide trailing zero-bend events when
//! they're a no-op, but the *Event* identity is preserved
//! structurally so round-trip lenses don't drop them.

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

use crate::event::Event;
use crate::ticks::Ticks;
use crate::{CoreError, Result};

/// One MIDI pitch-bend value held for a span of ticks on a single
/// channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawPitchBendEvent")]
pub struct PitchBendEvent {
    /// Absolute tick where the bend takes effect; non-negative.
    start_tick: Ticks,
    /// Length in ticks; non-negative. A duration of 0 is an
    /// instantaneous bend update.
    duration_ticks: Ticks,
    /// Bend value in `[-8192, +8191]` (signed 14-bit). 0 = no bend.
    value: i16,
    /// MIDI channel `0..=15`.
    channel: u8,
}

#[derive(Deserialize)]
struct RawPitchBendEvent {
    start_tick: Ticks,
    duration_ticks: Ticks,
    value: i16,
    channel: u8,
}

impl TryFrom<RawPitchBendEvent> for PitchBendEvent {
    type Error = CoreError;

    fn try_from(raw: RawPitchBendEvent) -> Result<Self> {
        Self::new(raw.start_tick, raw.duration_ticks, raw.value, raw.channel)
    }
}

impl PitchBendEvent {
    /// Lowest legal bend value.
    pub const MIN_BEND: i16 = -8192;
    /// Highest legal bend value.
    pub const MAX_BEND: i16 = 8191;

    /// Construct a pitch-bend event with full validation.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidField`] for negative ticks, out-of-range
    /// bend values, or channel `> 15`.
    pub fn new(start_tick: Ticks, duration_ticks: Ticks, value: i16, channel: u8) -> Result<Self> {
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
        if !(Self::MIN_BEND..=Self::MAX_BEND).contains(&value) {
            return Err(CoreError::InvalidField {
                field: "value",
                reason: format!("must be in [{}, {}]", Self::MIN_BEND, Self::MAX_BEND),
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
            value,
            channel,
        })
    }

    /// Absolute tick where the bend takes effect.
    #[must_use]
    pub const fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    /// Length of the bend event in ticks.
    #[must_use]
    pub const fn duration_ticks(&self) -> Ticks {
        self.duration_ticks
    }

    /// Signed 14-bit bend value in `[-8192, +8191]`.
    #[must_use]
    pub const fn value(&self) -> i16 {
        self.value
    }

    /// MIDI channel in `0..=15`.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        self.channel
    }

    const fn from_validated_parts(
        start_tick: Ticks,
        duration_ticks: Ticks,
        value: i16,
        channel: u8,
    ) -> Self {
        Self {
            start_tick,
            duration_ticks,
            value,
            channel,
        }
    }

    /// Neutral / no-bend event of zero duration at the given tick.
    /// Useful as a register-reset between notes.
    #[must_use]
    pub const fn neutral(start_tick: Ticks, channel: u8) -> Self {
        Self::from_validated_parts(
            if start_tick < 0 { 0 } else { start_tick },
            0,
            0,
            if channel > 15 { 15 } else { channel },
        )
    }

    /// Encode the signed bend as a 14-bit MIDI unsigned integer
    /// `0..=16383`. The MIDI spec centres at `8192`, so this is
    /// `value + 8192`.
    #[must_use]
    pub const fn to_midi14(self) -> u16 {
        (self.value as i32 + 8192) as u16
    }

    /// Decode a 14-bit MIDI bend value `0..=16383` to the signed form.
    ///
    /// Values above 16383 saturate at `MAX_BEND`; values below 0 are
    /// unrepresentable in `u16` and don't occur.
    #[must_use]
    pub const fn from_midi14(
        start_tick: Ticks,
        duration_ticks: Ticks,
        midi14: u16,
        channel: u8,
    ) -> Self {
        let clipped = if midi14 > 16383 { 16383 } else { midi14 };
        let value = (clipped as i32 - 8192) as i16;
        Self::from_validated_parts(
            if start_tick < 0 { 0 } else { start_tick },
            if duration_ticks < 0 {
                0
            } else {
                duration_ticks
            },
            value,
            if channel > 15 { 15 } else { channel },
        )
    }

    /// Convert the bend to a semitone offset given the synth's
    /// configured `bend_range` in semitones (positive). 0 → 0, ±MAX
    /// → ±bend_range.
    #[must_use]
    pub fn to_semitones(self, bend_range: f32) -> f32 {
        f32::from(self.value) / 8192.0 * bend_range
    }

    /// Inverse of [`Self::to_semitones`]: encode `semitones` in
    /// `[-bend_range, +bend_range]` as a bend value, clipping at
    /// the range bounds.
    #[must_use]
    pub fn from_semitones(
        start_tick: Ticks,
        duration_ticks: Ticks,
        semitones: f32,
        bend_range: f32,
        channel: u8,
    ) -> Self {
        let bend_range = bend_range.max(0.0001);
        let normalised = (semitones / bend_range).clamp(-1.0, 1.0);
        let raw = (normalised * 8192.0).round() as i32;
        let clamped = raw.clamp(i32::from(Self::MIN_BEND), i32::from(Self::MAX_BEND)) as i16;
        Self::from_validated_parts(
            start_tick.max(0),
            duration_ticks.max(0),
            clamped,
            channel.min(15),
        )
    }

    /// Linearly interpolate a glide between `from_semitones` and
    /// `to_semitones` over `total_ticks`, emitting `steps` pitch-bend
    /// events at equal tick intervals.
    ///
    /// Returns at least two events: one at `start_tick` with value
    /// `from`, and one at `start_tick + total_ticks - tick_step` with
    /// value `to`. `steps >= 2` is enforced; smaller values are
    /// clamped to 2.
    #[must_use]
    pub fn glide(
        start_tick: Ticks,
        total_ticks: Ticks,
        from_semitones: f32,
        to_semitones: f32,
        bend_range: f32,
        steps: u32,
        channel: u8,
    ) -> Vec<Self> {
        let steps = steps.max(2);
        let tick_step = total_ticks / Ticks::from(steps);
        let mut out: Vec<Self> = Vec::with_capacity(steps as usize);
        for i in 0..steps {
            let t = if steps <= 1 {
                0.0
            } else {
                (i as f32) / ((steps - 1) as f32)
            };
            let semis = from_semitones + t * (to_semitones - from_semitones);
            out.push(Self::from_semitones(
                start_tick + Ticks::from(i) * tick_step,
                tick_step,
                semis,
                bend_range,
                channel,
            ));
        }
        out
    }
}

impl Event for PitchBendEvent {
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
        "PitchBendEvent"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::QUARTER;

    #[test]
    fn constructor_rejects_out_of_range_bend() {
        assert!(PitchBendEvent::new(0, QUARTER, 9000, 0).is_err());
        assert!(PitchBendEvent::new(0, QUARTER, -9000, 0).is_err());
    }

    #[test]
    fn with_timing_replaces_only_time_fields() {
        let event = PitchBendEvent::new(120, 240, 2048, 3).unwrap();
        let retimed = Event::with_timing(&event, 480, 960);
        assert_eq!(retimed.start_tick(), 480);
        assert_eq!(retimed.duration_ticks(), 960);
        assert_eq!(retimed.value(), 2048);
        assert_eq!(retimed.channel(), 3);
    }

    #[test]
    fn constructor_rejects_negative_ticks() {
        assert!(PitchBendEvent::new(-1, QUARTER, 0, 0).is_err());
        assert!(PitchBendEvent::new(0, -1, 0, 0).is_err());
    }

    #[test]
    fn constructor_rejects_channel_overflow() {
        assert!(PitchBendEvent::new(0, QUARTER, 0, 16).is_err());
    }

    #[test]
    fn neutral_is_zero_bend_zero_duration() {
        let n = PitchBendEvent::neutral(QUARTER, 3);
        assert_eq!(n.start_tick, QUARTER);
        assert_eq!(n.duration_ticks, 0);
        assert_eq!(n.value, 0);
        assert_eq!(n.channel, 3);
    }

    #[test]
    fn midi14_round_trip_through_zero_center() {
        // 0 → 8192 → 0
        let p = PitchBendEvent::from_validated_parts(0, 0, 0, 0);
        assert_eq!(p.to_midi14(), 8192);
        let q = PitchBendEvent::from_midi14(0, 0, 8192, 0);
        assert_eq!(q.value, 0);
    }

    #[test]
    fn midi14_round_trip_at_bounds() {
        let max = PitchBendEvent::from_validated_parts(0, 0, PitchBendEvent::MAX_BEND, 0);
        assert_eq!(max.to_midi14(), 16383);
        let recovered = PitchBendEvent::from_midi14(0, 0, 16383, 0);
        assert_eq!(recovered.value, PitchBendEvent::MAX_BEND);

        let min = PitchBendEvent::from_validated_parts(0, 0, PitchBendEvent::MIN_BEND, 0);
        assert_eq!(min.to_midi14(), 0);
        let recovered = PitchBendEvent::from_midi14(0, 0, 0, 0);
        assert_eq!(recovered.value, PitchBendEvent::MIN_BEND);
    }

    #[test]
    fn semitones_round_trip_through_bend_range_two() {
        // ±2 semitone range: +2 → MAX_BEND, -2 → MIN_BEND, 0 → 0.
        let p = PitchBendEvent::from_semitones(0, 0, 2.0, 2.0, 0);
        assert_eq!(p.value, PitchBendEvent::MAX_BEND);
        assert!((p.to_semitones(2.0) - 2.0).abs() < 1e-2);

        let p = PitchBendEvent::from_semitones(0, 0, -2.0, 2.0, 0);
        assert_eq!(p.value, PitchBendEvent::MIN_BEND);
        assert!((p.to_semitones(2.0) - (-2.0)).abs() < 1e-2);

        let p = PitchBendEvent::from_semitones(0, 0, 0.0, 2.0, 0);
        assert_eq!(p.value, 0);
        assert!(p.to_semitones(2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn semitones_clamp_at_bend_range_bounds() {
        // ±2 range, request +5: clamps to +2 (MAX_BEND).
        let p = PitchBendEvent::from_semitones(0, 0, 5.0, 2.0, 0);
        assert_eq!(p.value, PitchBendEvent::MAX_BEND);
    }

    #[test]
    fn glide_emits_requested_step_count() {
        let evs = PitchBendEvent::glide(0, 4 * QUARTER, 0.0, 2.0, 2.0, 8, 0);
        assert_eq!(evs.len(), 8);
        // First event at value 0, last event at MAX_BEND.
        assert_eq!(evs[0].value, 0);
        assert_eq!(evs[7].value, PitchBendEvent::MAX_BEND);
    }

    #[test]
    fn glide_clamps_step_count_to_minimum_two() {
        let evs = PitchBendEvent::glide(0, QUARTER, 0.0, 1.0, 2.0, 1, 0);
        assert_eq!(evs.len(), 2);
    }

    #[test]
    fn glide_monotonically_progresses() {
        // Going up: every successive event has value >= previous.
        let evs = PitchBendEvent::glide(0, 4 * QUARTER, -1.5, 1.5, 2.0, 16, 0);
        for win in evs.windows(2) {
            assert!(
                win[1].value >= win[0].value,
                "non-monotonic: {} then {}",
                win[0].value,
                win[1].value
            );
        }
    }

    #[test]
    fn shift_saturates_at_zero() {
        let p = PitchBendEvent::new(QUARTER, 0, 0, 0).unwrap();
        let s = Event::shift(&p, -10_000);
        assert_eq!(s.start_tick, 0);
    }

    #[test]
    fn event_trait_methods_return_carrier_fields() {
        let p = PitchBendEvent::new(QUARTER, 2 * QUARTER, 4096, 1).unwrap();
        assert_eq!(Event::start_tick(&p), QUARTER);
        assert_eq!(Event::duration_ticks(&p), 2 * QUARTER);
        assert_eq!(Event::end_tick(&p), 3 * QUARTER);
    }

    #[test]
    fn round_trip_through_serde_json() {
        let p = PitchBendEvent::new(QUARTER, 0, 1234, 7).unwrap();
        let j = serde_json::to_string(&p).unwrap();
        let q: PitchBendEvent = serde_json::from_str(&j).unwrap();
        assert_eq!(p, q);
    }

    #[test]
    fn deserialize_invalid_pitch_bend_event_is_err() {
        for json in [
            r#"{"start_tick":-1,"duration_ticks":0,"value":0,"channel":0}"#,
            r#"{"start_tick":0,"duration_ticks":-1,"value":0,"channel":0}"#,
            r#"{"start_tick":0,"duration_ticks":0,"value":9000,"channel":0}"#,
            r#"{"start_tick":0,"duration_ticks":0,"value":0,"channel":16}"#,
        ] {
            assert!(
                serde_json::from_str::<PitchBendEvent>(json).is_err(),
                "{json}"
            );
        }
    }

    #[test]
    fn valid_pitch_bend_event_serde_shape_is_stable() {
        let event = PitchBendEvent::new(120, 240, -2048, 3).unwrap();
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"start_tick":120,"duration_ticks":240,"value":-2048,"channel":3}"#
        );
        assert_eq!(
            serde_json::from_str::<PitchBendEvent>(&json).unwrap(),
            event
        );
    }

    #[test]
    fn infallible_constructors_preserve_invariants() {
        let neutral = PitchBendEvent::neutral(-1, 200);
        assert_eq!(neutral.start_tick(), 0);
        assert_eq!(neutral.channel(), 15);

        let midi = PitchBendEvent::from_midi14(-1, -1, u16::MAX, 200);
        assert_eq!(midi.start_tick(), 0);
        assert_eq!(midi.duration_ticks(), 0);
        assert_eq!(midi.value(), PitchBendEvent::MAX_BEND);
        assert_eq!(midi.channel(), 15);

        let semitones = PitchBendEvent::from_semitones(-1, -1, 100.0, 2.0, 200);
        assert_eq!(semitones.start_tick(), 0);
        assert_eq!(semitones.duration_ticks(), 0);
        assert_eq!(semitones.value(), PitchBendEvent::MAX_BEND);
        assert_eq!(semitones.channel(), 15);
    }
}
