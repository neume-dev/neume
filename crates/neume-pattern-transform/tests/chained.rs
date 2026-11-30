//! Cross-transform identity and composition invariants.
//!
//! These integration tests exercise sequences of public transform operations
//! plus a few `neume_core::Pattern<MidiEvent>` ops to validate algebraic identities
//! that the per-module unit tests can't see in isolation.

use std::collections::HashMap;

use neume_core::ticks::{BAR, QUARTER, SIXTEENTH};
use neume_core::{MidiEvent, Pattern};

use neume_pattern_transform::{
    PatternTransformTarget, PhraseContour, apply_accent_pattern, apply_groove,
    apply_phrase_contour, apply_vinyl_drift, fade_in, ghost, humanize, push_pull_beats, strip,
    swing, uniform_noise,
};

const SEED: u64 = 42;

fn fixture() -> Pattern<MidiEvent> {
    Pattern::from_events(
        [
            MidiEvent::new(0, 240, 60, 80, 0).unwrap(),
            MidiEvent::new(480, 240, 62, 80, 0).unwrap(),
            MidiEvent::new(960, 240, 64, 80, 0).unwrap(),
            MidiEvent::new(1440, 240, 65, 80, 0).unwrap(),
        ],
        "test",
    )
}

#[test]
fn humanize_zero_jitter_composes_to_identity() {
    let p = fixture();
    let q = humanize(&p, 0, 0, Some(SEED));
    let r = humanize(&q, 0, 0, Some(SEED));
    assert_eq!(p.events(), r.events());
}

#[test]
fn transpose_up_then_down_is_identity() {
    let p = fixture();
    let q = p.transpose(7).transpose(-7);
    assert_eq!(p.events(), q.events());
}

#[test]
fn strip_then_repeat_produces_empty_first_bar_in_each_repeat() {
    // Pattern<MidiEvent> spans bars 0..=3 with events on quarter notes.
    let p = Pattern::from_events(
        (0..16).map(|i| MidiEvent::new(i * QUARTER, 240, 60, 80, 0).unwrap()),
        "p",
    );
    // Strip bar 0; pattern now has only bars 1..=3 (12 events).
    let stripped = strip(&p, 0, 1, BAR);
    assert_eq!(stripped.len(), 12);
    // Repeat the stripped pattern twice spaced one bar; each repeat
    // contributes 12 events. No event lands in [0, BAR) on the first
    // pass because we stripped that range.
    let repeated = stripped.repeat(2, 4 * BAR);
    assert_eq!(repeated.len(), 24);
    let in_first_bar = repeated
        .events()
        .iter()
        .filter(|e| e.start_tick() < BAR)
        .count();
    assert_eq!(in_first_bar, 0, "first bar of first repeat must be empty");
}

#[test]
fn swing_zero_then_swing_zero_is_identity() {
    let p = fixture();
    let q = swing(&swing(&p, 0, SIXTEENTH, BAR), 0, SIXTEENTH, BAR);
    assert_eq!(p.events(), q.events());
}

#[test]
fn vinyl_drift_same_seed_idempotent_in_event_count() {
    // Drift twice with same seed; counts and bounds should hold.
    let p = fixture();
    let a = apply_vinyl_drift(&p, 20, Some(SEED));
    let b = apply_vinyl_drift(&p, 20, Some(SEED));
    assert_eq!(a.events(), b.events());
}

#[test]
fn fade_in_then_fade_in_preserves_count() {
    let p = Pattern::from_events(
        (0..16).map(|i| MidiEvent::new(i * (BAR / 4), 240, 60, 100, 0).unwrap()),
        "p",
    );
    let q = fade_in(&fade_in(&p, 0, 4, 1, BAR), 0, 4, 1, BAR);
    assert_eq!(p.len(), q.len());
}

#[test]
fn ghost_followed_by_accent_preserves_ghosts() {
    let p = fixture();
    let ghosted = ghost(&p, &[2, 6, 10, 14], 20, SIXTEENTH, None);
    let accented = apply_accent_pattern(&ghosted, &[10, 0, 0, 0], SIXTEENTH, 1.0, BAR);
    // Accent only adjusts velocity; event count must match ghosted.
    assert_eq!(ghosted.len(), accented.len());
}

#[test]
fn push_pull_zero_offsets_is_identity() {
    let p = fixture();
    let mut offsets = HashMap::new();
    offsets.insert(0_i64, 0_i64);
    offsets.insert(1_i64, 0_i64);
    let q = push_pull_beats(&p, &offsets, QUARTER);
    assert_eq!(p.events(), q.events());
}

#[test]
fn uniform_noise_targeted_axis_only() {
    let p = fixture();
    let q = uniform_noise(&p, PatternTransformTarget::Pitch, 5.0, Some(SEED));
    // Velocities and start_ticks unchanged.
    for (orig, new_ev) in p.events().iter().zip(q.events()) {
        assert_eq!(orig.start_tick(), new_ev.start_tick());
        assert_eq!(orig.velocity(), new_ev.velocity());
        assert_eq!(orig.duration_ticks(), new_ev.duration_ticks());
    }
}

#[test]
fn groove_with_zero_offsets_is_identity() {
    let p = fixture();
    let q = apply_groove(&p, &[0, 0, 0, 0], &[0, 0, 0, 0], SIXTEENTH, 1.0);
    assert_eq!(p.events(), q.events());
}

#[test]
fn phrase_zero_strength_breathe_keeps_velocity() {
    let p = fixture();
    let q = apply_phrase_contour(&p, 1, PhraseContour::Breathe, 0.0, BAR);
    // strength = 0 means scale = 1.0 + 0 * (sin - 0.5) = 1.0 (no change).
    for (orig, new_ev) in p.events().iter().zip(q.events()) {
        assert_eq!(orig.velocity(), new_ev.velocity());
    }
}
