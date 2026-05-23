//! MIDI-note random walk.
//!
//! Walks the pitch of each successive event in a [`Pattern<MidiEvent>`]
//! by a random step in `[-step, +step]` semitones, clamping the
//! running pitch into `[lo, hi]` by reflection. Unlike
//! [`crate::random_walk::random_walk`], which produces a continuous CV
//! / pitch-bend sequence, this operator transforms an existing note
//! pattern: each event keeps its onset, duration, velocity, and
//! channel; only the pitch drifts.
//!
//! Use-case: turn a deterministic step-sequencer pattern into a
//! slowly-evolving melodic line that wanders within a modal window
//! without losing rhythmic identity.
//!
//! ## Reproducibility law
//!
//! `note_walk(p, step, [lo, hi], Some(s)) =
//!   note_walk(p, step, [lo, hi], Some(s))` for every `s`. Verified
//! by `seeded_is_reproducible`.
//!
//! ## Bounding law
//!
//! Every output pitch satisfies `lo <= pitch <= hi`. Verified by
//! `pitches_stay_in_bounds`.

use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Walk each successive event's pitch by `±step` semitones, reflecting
/// off `[lo, hi]`. Events are processed in absolute-tick order.
///
/// The first event keeps its source pitch (after clamping to bounds);
/// subsequent events offset by accumulating reflected ±step steps from
/// the previous event's walked pitch. Onset, duration, velocity, and
/// channel are preserved.
///
/// `step == 0` is the identity transform up to bounds clamping.
/// `lo > hi` or `step < 0` are normalised: `lo, hi` are swapped and
/// `step` is taken as `step.unsigned_abs()`.
#[must_use]
pub fn note_walk(
    pattern: &Pattern<MidiEvent>,
    step: i32,
    lo: i32,
    hi: i32,
    seed: Option<u64>,
) -> Pattern<MidiEvent> {
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    let lo = lo.clamp(0, 127);
    let hi = hi.clamp(0, 127);
    let step = step.unsigned_abs() as i32;
    if step == 0 && pattern.events().iter().all(|e| {
        let p = i32::from(e.pitch);
        p >= lo && p <= hi
    }) {
        return pattern.clone();
    }

    let mut rng = match seed {
        Some(s) => ChaCha8Rng::seed_from_u64(s),
        None => ChaCha8Rng::seed_from_u64(rand::rng().random()),
    };

    let mut by_time: Vec<MidiEvent> = pattern.events().to_vec();
    by_time.sort_by_key(|e| e.start_tick);

    let mut walked: Vec<MidiEvent> = Vec::with_capacity(by_time.len());
    let mut current_pitch: Option<i32> = None;
    for ev in by_time {
        let target = match current_pitch {
            None => i32::from(ev.pitch).clamp(lo, hi),
            Some(prev) => {
                let delta: i32 = if step == 0 {
                    0
                } else {
                    rng.random_range(-step..=step)
                };
                reflect(prev + delta, lo, hi)
            }
        };
        current_pitch = Some(target);
        walked.push(MidiEvent {
            start_tick: ev.start_tick,
            duration_ticks: ev.duration_ticks,
            pitch: target as u8,
            velocity: ev.velocity,
            channel: ev.channel,
        });
    }
    Pattern::from_events(walked, pattern.name.clone())
}

/// Reflect `v` into `[lo, hi]`. If `v` is outside the range, fold
/// it back like a wave bouncing off walls. Idempotent inside the
/// range. Used by `note_walk` so the bounding law holds for any
/// step size and any starting pitch.
fn reflect(mut v: i32, lo: i32, hi: i32) -> i32 {
    if hi <= lo {
        return lo;
    }
    let span = hi - lo;
    let period = 2 * span;
    let mut offset = v - lo;
    offset = offset.rem_euclid(period);
    if offset > span {
        offset = period - offset;
    }
    v = lo + offset;
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;

    fn ev(t: i64, p: u8) -> MidiEvent {
        MidiEvent::new(t, 240, p, 100, 0).unwrap()
    }

    #[test]
    fn zero_step_is_identity_when_in_bounds() {
        let p = Pattern::from_events(
            [ev(0, 60), ev(240, 62), ev(480, 64)],
            "p",
        );
        let q = note_walk(&p, 0, 0, 127, Some(7));
        assert_eq!(p.events(), q.events());
    }

    #[test]
    fn seeded_is_reproducible() {
        let p = Pattern::from_events(
            (0..16).map(|i| ev(i * 240, 60)),
            "p",
        );
        let a = note_walk(&p, 3, 48, 84, Some(42));
        let b = note_walk(&p, 3, 48, 84, Some(42));
        assert_eq!(a.events(), b.events());
    }

    #[test]
    fn pitches_stay_in_bounds() {
        let p = Pattern::from_events(
            (0..64).map(|i| ev(i * 120, 60)),
            "p",
        );
        let q = note_walk(&p, 7, 55, 70, Some(13));
        for e in q.events() {
            assert!(
                (55..=70).contains(&i32::from(e.pitch)),
                "pitch {} escaped bounds",
                e.pitch
            );
        }
    }

    #[test]
    fn onset_velocity_channel_preserved() {
        let p = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 80, 3).unwrap(),
                MidiEvent::new(240, 240, 62, 64, 3).unwrap(),
            ],
            "p",
        );
        let q = note_walk(&p, 2, 48, 84, Some(5));
        assert_eq!(p.events().len(), q.events().len());
        for (orig, walked) in p.events().iter().zip(q.events()) {
            assert_eq!(orig.start_tick, walked.start_tick);
            assert_eq!(orig.duration_ticks, walked.duration_ticks);
            assert_eq!(orig.velocity, walked.velocity);
            assert_eq!(orig.channel, walked.channel);
        }
    }

    #[test]
    fn first_pitch_kept_when_in_bounds() {
        let p = Pattern::from_events([ev(0, 65)], "p");
        let q = note_walk(&p, 3, 60, 70, Some(1));
        assert_eq!(q.events()[0].pitch, 65);
    }

    #[test]
    fn first_pitch_clamped_when_out_of_bounds() {
        let p = Pattern::from_events([ev(0, 30)], "p");
        let q = note_walk(&p, 3, 60, 70, Some(1));
        assert_eq!(q.events()[0].pitch, 60);
    }

    #[test]
    fn reflect_inside_range_is_identity() {
        assert_eq!(reflect(65, 60, 70), 65);
    }

    #[test]
    fn reflect_bounces_off_upper() {
        assert_eq!(reflect(72, 60, 70), 68);
    }

    #[test]
    fn reflect_bounces_off_lower() {
        assert_eq!(reflect(58, 60, 70), 62);
    }
}
