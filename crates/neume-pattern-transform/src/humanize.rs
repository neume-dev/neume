//! Humanization: random timing and velocity jitter.

use neume_core::{MidiEvent, Pattern};
use neume_stoch::{SeedLabel, SeedPath};

use crate::common::PatternTransformTarget;
use crate::noise::uniform_noise;

/// Apply random timing and velocity jitter to a pattern.
///
/// Equivalent to two consecutive [`uniform_noise`] applications, one
/// on the [`PatternTransformTarget::Onset`] axis and one on the
/// [`PatternTransformTarget::Velocity`] axis. When a `seed` is supplied, the two
/// passes are driven by derived sub-seeds so the combined gesture is
/// deterministic under the single seed argument.
#[must_use]
pub fn humanize(
    pattern: &Pattern<MidiEvent>,
    timing_ticks: u32,
    velocity: u32,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    if timing_ticks == 0 && velocity == 0 {
        return pattern.clone();
    }
    let seed_t = seed.map(|s| s.wrapping_mul(2).wrapping_add(1));
    let seed_v = seed.map(|s| s.wrapping_mul(2).wrapping_add(2));

    let mut out = pattern.clone();
    if timing_ticks > 0 {
        out = uniform_noise(
            &out,
            PatternTransformTarget::Onset,
            f64::from(timing_ticks),
            seed_t,
        );
    }
    if velocity > 0 {
        out = uniform_noise(
            &out,
            PatternTransformTarget::Velocity,
            f64::from(velocity),
            seed_v,
        );
    }
    out
}

/// Apply humanization using isolated onset and velocity seed subtrees.
///
/// This is the path-derived form used for an unseeded DSL transform. The public
/// integer-seeded [`humanize`] function retains its established byte stream.
#[must_use]
pub fn humanize_from_path(
    pattern: &Pattern<MidiEvent>,
    timing_ticks: u32,
    velocity: u32,
    path: &SeedPath,
) -> Pattern<MidiEvent> {
    if timing_ticks == 0 && velocity == 0 {
        return pattern.clone();
    }
    let onset_seed = path.child(SeedLabel::Name("onset".to_owned())).draw_u64();
    let velocity_seed = path
        .child(SeedLabel::Name("velocity".to_owned()))
        .draw_u64();

    let mut out = pattern.clone();
    if timing_ticks > 0 {
        out = uniform_noise(
            &out,
            PatternTransformTarget::Onset,
            f64::from(timing_ticks),
            Some(onset_seed),
        );
    }
    if velocity > 0 {
        out = uniform_noise(
            &out,
            PatternTransformTarget::Velocity,
            f64::from(velocity),
            Some(velocity_seed),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::{MidiEvent, Pattern};

    #[test]
    fn zero_amplitude_is_identity() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let q = humanize(&p, 0, 0, Some(99));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn seeded_humanize_is_reproducible() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * 240, 240, 60, 80, 0).unwrap()),
            "p",
        );
        let a = humanize(&p, 10, 10, Some(7));
        let b = humanize(&p, 10, 10, Some(7));
        assert_eq!(a.events(), b.events());
        let actual: Vec<_> = a
            .events()
            .iter()
            .map(|event| (event.start_tick(), event.velocity()))
            .collect();
        assert_eq!(
            actual,
            vec![
                (6, 73),
                (232, 84),
                (477, 70),
                (710, 73),
                (957, 75),
                (1191, 81),
                (1442, 80),
                (1672, 83),
            ],
            "explicit seed 7 must retain its established ChaCha8 stream"
        );
    }

    fn fixture() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
                MidiEvent::new(480, 240, 62, 80, 0).unwrap(),
                MidiEvent::new(960, 240, 64, 80, 0).unwrap(),
                MidiEvent::new(1440, 240, 65, 80, 0).unwrap(),
            ],
            "p",
        )
    }

    #[test]
    fn humanize_preserves_event_count() {
        let p = fixture();
        let q = humanize(&p, 30, 20, Some(42));
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn timing_jitter_within_bound() {
        let p = fixture();
        let q = humanize(&p, 30, 0, Some(42));
        // Pattern::from_events sorts by start_tick; match events by pitch instead.
        for orig in p.events() {
            let new_ev = q
                .events()
                .iter()
                .find(|e| e.pitch() == orig.pitch())
                .unwrap();
            let delta = (new_ev.start_tick() - orig.start_tick()).abs();
            assert!(delta <= 30, "delta {delta} exceeds 30");
        }
    }

    #[test]
    fn velocity_jitter_within_bound() {
        let p = fixture();
        let q = humanize(&p, 0, 15, Some(42));
        for (orig, new_ev) in p.events().iter().zip(q.events()) {
            let delta = (i32::from(orig.velocity()) - i32::from(new_ev.velocity())).abs();
            assert!(delta <= 15, "delta {delta} exceeds 15");
        }
    }
}
