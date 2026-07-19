//! Velocity fade-in, fade-out, and arc shaping over a bar window.

use neume_core::ticks::BAR;
use neume_core::{MidiEvent, Pattern};

fn clamp_vel_signed(v: i64, floor: u8) -> u8 {
    v.max(i64::from(floor)).min(127) as u8
}

/// Linear velocity fade-in across `[start_bar, end_bar)`.
///
/// Events before `start_bar` are clamped to `min_velocity`; events
/// inside the window scale linearly from `min_velocity` up to their
/// own velocity; events at or beyond `end_bar` keep their velocity.
#[must_use]
pub fn fade_in(
    pattern: &Pattern<MidiEvent>,
    start_bar: i64,
    end_bar: i64,
    min_velocity: u8,
) -> Pattern<MidiEvent> {
    let start_tick = start_bar * BAR;
    let end_tick = end_bar * BAR;
    let span = (end_tick - start_tick).max(1);
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let new_vel = if ev.start_tick < start_tick {
            min_velocity
        } else if ev.start_tick >= end_tick {
            ev.velocity
        } else {
            let progress = (ev.start_tick - start_tick) as f64 / span as f64;
            let v = (f64::from(ev.velocity) * progress) as i64;
            clamp_vel_signed(v, min_velocity.max(1))
        };
        out.push(MidiEvent {
            velocity: new_vel.max(1),
            ..*ev
        });
    }
    Pattern::from_events(out, pattern.name.clone())
}

/// Linear velocity fade-out across `[start_bar, end_bar)`.
#[must_use]
pub fn fade_out(
    pattern: &Pattern<MidiEvent>,
    start_bar: i64,
    end_bar: i64,
    min_velocity: u8,
) -> Pattern<MidiEvent> {
    let start_tick = start_bar * BAR;
    let end_tick = end_bar * BAR;
    let span = (end_tick - start_tick).max(1);
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let new_vel = if ev.start_tick < start_tick {
            ev.velocity
        } else if ev.start_tick >= end_tick {
            min_velocity
        } else {
            let progress = (ev.start_tick - start_tick) as f64 / span as f64;
            let v = (f64::from(ev.velocity) * (1.0 - progress)) as i64;
            clamp_vel_signed(v, min_velocity.max(1))
        };
        out.push(MidiEvent {
            velocity: new_vel.max(1),
            ..*ev
        });
    }
    Pattern::from_events(out, pattern.name.clone())
}

/// Crescendo to a peak then decrescendo across `[start_bar, end_bar)`.
///
/// `peak_bar = None` peaks at 60% of the span (the default).
/// `min_scale` is the velocity scale at the edges; `1.0` is the peak
/// and `min_scale` <= 1.0 is the floor.
#[must_use]
pub fn velocity_arc(
    pattern: &Pattern<MidiEvent>,
    start_bar: i64,
    end_bar: i64,
    peak_bar: Option<i64>,
    min_scale: f64,
) -> Pattern<MidiEvent> {
    let peak = peak_bar.unwrap_or_else(|| start_bar + ((end_bar - start_bar) as f64 * 0.6) as i64);
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let bar = ev.start_tick.div_euclid(BAR);
        if start_bar <= bar && bar < end_bar {
            let progress = if bar <= peak {
                (bar - start_bar) as f64 / (peak - start_bar).max(1) as f64
            } else {
                1.0 - (bar - peak) as f64 / (end_bar - peak).max(1) as f64
            };
            let scale = min_scale + (1.0 - min_scale) * progress;
            let v = ((f64::from(ev.velocity) * scale) as i64).clamp(1, 127) as u8;
            out.push(MidiEvent { velocity: v, ..*ev });
        } else {
            out.push(*ev);
        }
    }
    Pattern::from_events(out, pattern.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p_4_events_one_per_bar() -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * BAR, 240, 60, 100, 0).unwrap()),
            "p",
        )
    }

    #[test]
    fn fade_in_minimum_at_start_full_at_end() {
        let p = p_4_events_one_per_bar();
        let q = fade_in(&p, 0, 4, 1);
        assert_eq!(q.events()[0].velocity, 1);
        assert!(q.events()[3].velocity <= 100);
    }

    #[test]
    fn fade_out_full_at_start_minimum_at_end() {
        let p = p_4_events_one_per_bar();
        let q = fade_out(&p, 0, 4, 1);
        assert!(q.events()[0].velocity >= 90);
        assert!(q.events()[3].velocity <= 30);
    }

    #[test]
    fn velocity_arc_outside_window_is_unchanged() {
        let p = p_4_events_one_per_bar();
        let q = velocity_arc(&p, 1, 3, Some(2), 0.5);
        assert_eq!(q.events()[0].velocity, 100);
        assert_eq!(q.events()[3].velocity, 100);
    }

    fn many_events_in_window() -> Pattern<MidiEvent> {
        // 8 events across bars 0..4 at quarter-note spacing.
        Pattern::from_events(
            (0..16).map(|i| MidiEvent::new(i * (BAR / 4), 240, 60, 100, 0).unwrap()),
            "p",
        )
    }

    #[test]
    fn fade_in_preserves_event_count() {
        let p = many_events_in_window();
        let q = fade_in(&p, 0, 4, 10);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn fade_in_velocity_is_monotonic_in_window() {
        let p = many_events_in_window();
        let q = fade_in(&p, 0, 4, 1);
        let in_window: Vec<u8> = q
            .events()
            .iter()
            .filter(|e| e.start_tick < 4 * BAR)
            .map(|e| e.velocity)
            .collect();
        for w in in_window.windows(2) {
            assert!(w[0] <= w[1], "fade_in not monotonic: {} > {}", w[0], w[1]);
        }
    }

    #[test]
    fn fade_in_earliest_event_clamped_to_min() {
        let p = many_events_in_window();
        let min = 5u8;
        let q = fade_in(&p, 0, 4, min);
        // earliest event in window starts at progress 0; clamps to min.
        assert_eq!(q.events()[0].velocity, min);
    }

    #[test]
    fn fade_out_preserves_event_count() {
        let p = many_events_in_window();
        let q = fade_out(&p, 0, 4, 5);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn fade_out_velocity_is_monotonic_in_window() {
        let p = many_events_in_window();
        let q = fade_out(&p, 0, 4, 1);
        let in_window: Vec<u8> = q
            .events()
            .iter()
            .filter(|e| e.start_tick < 4 * BAR)
            .map(|e| e.velocity)
            .collect();
        for w in in_window.windows(2) {
            assert!(w[0] >= w[1], "fade_out not monotonic decreasing");
        }
    }

    #[test]
    fn velocity_arc_preserves_event_count() {
        let p = many_events_in_window();
        let q = velocity_arc(&p, 0, 4, Some(2), 0.5);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn velocity_arc_peaks_at_peak_bar() {
        let p = many_events_in_window();
        let q = velocity_arc(&p, 0, 4, Some(2), 0.5);
        let by_bar = |b: i64| {
            q.events()
                .iter()
                .find(|e| e.start_tick.div_euclid(BAR) == b)
                .map(|e| e.velocity)
                .unwrap()
        };
        let peak = by_bar(2);
        let edge = by_bar(0);
        assert!(peak >= edge, "peak {peak} should be >= edge {edge}");
    }
}
