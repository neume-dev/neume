//! Glide transform: emit a [`PitchBendEvent`] stream interpolating
//! between two pitches over a fixed span.
//!
//! Lifts [`neume_core::PitchBendEvent::glide`] into the transform
//! vocabulary so the foreign-DSL bridges can compose it with the
//! other registered transformations. The output is a
//! `Pattern<PitchBendEvent>`: when interleaved with the host
//! `Pattern<MidiEvent>` at scheduling time, the bend stream plays
//! alongside the note.
//!
//! ## PatternTransform laws
//!
//! - **Endpoint exactness at `steps = 2`**: the two emitted bend
//!   events are at the start tick with value `from_semitones`
//!   (scaled) and at the midpoint with value `to_semitones`
//!   (scaled). Verified by `two_step_glide_emits_endpoints`.
//! - **Monotonicity**: when `from < to`, the bend values are
//!   monotonically non-decreasing in tick order. Verified by
//!   `monotone_glide_is_non_decreasing`.

use neume_core::ticks::Ticks;
use neume_core::{Pattern, PitchBendEvent};

/// Emit a glide as a `Pattern<PitchBendEvent>`.
///
/// `total_ticks` is the span over which the glide plays.
/// `from_semitones` / `to_semitones` are the starting and ending
/// pitch offsets in semitones. `bend_range` is the synth's
/// configured bend range (typically `2.0` for ±2 semitones). `steps`
/// is the number of bend points emitted; minimum 2.
///
/// `channel` selects the MIDI channel for the bend stream.
#[must_use]
pub fn glide(
    start_tick: Ticks,
    total_ticks: Ticks,
    from_semitones: f32,
    to_semitones: f32,
    bend_range: f32,
    steps: u32,
    channel: u8,
) -> Pattern<PitchBendEvent> {
    let events = PitchBendEvent::glide(
        start_tick,
        total_ticks,
        from_semitones,
        to_semitones,
        bend_range,
        steps,
        channel,
    );
    Pattern::from_events(events, "glide")
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::{BAR, QUARTER};

    #[test]
    fn two_step_glide_emits_endpoints() {
        let p = glide(0, BAR, 0.0, 2.0, 2.0, 2, 0);
        assert_eq!(p.len(), 2);
        assert_eq!(p.events()[0].value(), 0);
        assert_eq!(p.events()[1].value(), PitchBendEvent::MAX_BEND);
    }

    #[test]
    fn step_count_clamped_below_two() {
        let p = glide(0, BAR, 0.0, 1.0, 2.0, 1, 0);
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn monotone_glide_is_non_decreasing() {
        let p = glide(0, BAR, -2.0, 2.0, 2.0, 16, 0);
        for win in p.events().windows(2) {
            assert!(
                win[1].value() >= win[0].value(),
                "non-monotonic: {} → {}",
                win[0].value(),
                win[1].value()
            );
        }
    }

    #[test]
    fn decreasing_glide_is_non_increasing() {
        let p = glide(0, BAR, 2.0, -2.0, 2.0, 16, 0);
        for win in p.events().windows(2) {
            assert!(
                win[1].value() <= win[0].value(),
                "non-decreasing: {} → {}",
                win[0].value(),
                win[1].value()
            );
        }
    }

    #[test]
    fn unit_glide_no_change_emits_zero_bends_throughout() {
        let p = glide(0, BAR, 0.0, 0.0, 2.0, 8, 0);
        for ev in p.events() {
            assert_eq!(ev.value(), 0);
        }
    }

    #[test]
    fn bend_range_scaling_changes_endpoint_values() {
        // With bend_range = 12, +2 semitones maps to value 2/12 of MAX.
        let p = glide(0, BAR, 0.0, 2.0, 12.0, 2, 0);
        // Last point: 2 / 12 ≈ 0.167 of 8192 ≈ 1365.
        let last = p.events().last().unwrap();
        let expected_approx = (8192.0_f32 * 2.0 / 12.0).round() as i16;
        assert!((last.value() - expected_approx).abs() <= 1);
    }

    #[test]
    fn channel_propagates_to_every_bend() {
        let p = glide(0, BAR, 0.0, 1.0, 2.0, 4, 7);
        for ev in p.events() {
            assert_eq!(ev.channel(), 7);
        }
    }

    #[test]
    fn start_tick_anchors_first_emission() {
        let p = glide(QUARTER, BAR, 0.0, 1.0, 2.0, 4, 0);
        assert_eq!(p.events()[0].start_tick(), QUARTER);
    }
}
