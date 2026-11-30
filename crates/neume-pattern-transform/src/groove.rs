//! Per-grid-position timing-and-velocity offset transform.

use neume_core::ticks::{BAR, SIXTEENTH, Ticks};
use neume_core::{MidiEvent, Pattern};
use serde::{Deserialize, Serialize};

use crate::common::clamp_velocity;

/// A groove template: paired per-grid-position timing and velocity
/// offsets. The two slices must be the same length; that length
/// defines the cycle.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrooveTemplate {
    /// Per-position timing offsets, in ticks (signed).
    pub timing: Vec<i32>,
    /// Per-position velocity offsets, signed.
    pub velocity: Vec<i32>,
}

impl GrooveTemplate {
    /// Construct a template; both vectors must be the same length.
    pub fn new(timing: Vec<i32>, velocity: Vec<i32>) -> Result<Self, GrooveError> {
        if timing.len() != velocity.len() {
            return Err(GrooveError::LengthMismatch {
                timing: timing.len(),
                velocity: velocity.len(),
            });
        }
        if timing.is_empty() {
            return Err(GrooveError::Empty);
        }
        Ok(Self { timing, velocity })
    }

    /// Number of grid positions in the cycle.
    pub fn len(&self) -> usize {
        self.timing.len()
    }

    /// True when the template has no positions.
    pub fn is_empty(&self) -> bool {
        self.timing.is_empty()
    }
}

/// Errors that arise constructing a [`GrooveTemplate`].
#[derive(Debug)]
pub enum GrooveError {
    /// `timing` and `velocity` had different lengths.
    LengthMismatch {
        /// Number of timing offsets supplied.
        timing: usize,
        /// Number of velocity offsets supplied.
        velocity: usize,
    },
    /// The template was empty.
    Empty,
}

impl std::fmt::Display for GrooveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GrooveError::LengthMismatch { timing, velocity } => write!(
                f,
                "groove template timing/velocity length mismatch: {timing} vs {velocity}"
            ),
            GrooveError::Empty => write!(f, "groove template must have at least one position"),
        }
    }
}

impl std::error::Error for GrooveError {}

/// Apply per-grid-position timing and velocity offsets, blended by
/// `strength` (0.0 leaves the pattern unchanged, 1.0 applies fully).
#[must_use]
pub fn apply_groove(
    pattern: &Pattern<MidiEvent>,
    timing_offsets: &[i32],
    velocity_offsets: &[i32],
    grid: Ticks,
    strength: f64,
) -> Pattern<MidiEvent> {
    if timing_offsets.is_empty() || velocity_offsets.is_empty() {
        return pattern.clone();
    }
    let grid = if grid == 0 { SIXTEENTH } else { grid };
    let positions = timing_offsets.len().min(velocity_offsets.len()) as i64;
    let mut out: Vec<MidiEvent> = Vec::with_capacity(pattern.len());
    for ev in pattern.events() {
        let idx = (ev.start_tick().rem_euclid(BAR).div_euclid(grid)).rem_euclid(positions) as usize;
        let t_off = (f64::from(timing_offsets[idx]) * strength) as i64;
        let v_off = (f64::from(velocity_offsets[idx]) * strength) as i32;
        let new_start = (ev.start_tick() + t_off).max(0);
        let new_v = clamp_velocity(f64::from(ev.velocity()) + f64::from(v_off));
        out.push((*ev).with_start_tick(new_start).with_velocity(new_v));
    }
    Pattern::from_events(out, pattern.name.clone())
}

/// Apply a groove template positionally; convenience wrapper around
/// [`apply_groove`].
#[must_use]
pub fn apply_groove_template(
    pattern: &Pattern<MidiEvent>,
    template: &GrooveTemplate,
    grid: Ticks,
    strength: f64,
) -> Pattern<MidiEvent> {
    apply_groove(
        pattern,
        &template.timing,
        &template.velocity,
        grid,
        strength,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_lengths_must_match() {
        assert!(GrooveTemplate::new(vec![1, 2], vec![3]).is_err());
    }

    #[test]
    fn zero_strength_is_identity() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_groove(&p, &[10, -5, 0, 5], &[5, -5, 0, 5], SIXTEENTH, 0.0);
        assert_eq!(p.events()[0].start_tick(), q.events()[0].start_tick());
        assert_eq!(p.events()[0].velocity(), q.events()[0].velocity());
    }

    #[test]
    fn full_strength_applies_first_position_offset() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "p");
        let q = apply_groove(&p, &[10, -5, 0, 5], &[5, -5, 0, 5], SIXTEENTH, 1.0);
        assert_eq!(q.events()[0].start_tick(), 10);
        assert_eq!(q.events()[0].velocity(), 85);
    }

    #[test]
    fn groove_preserves_event_count() {
        let p = Pattern::from_events(
            (0..8).map(|i| MidiEvent::new(i * SIXTEENTH, 240, 60, 80, 0).unwrap()),
            "p",
        );
        let q = apply_groove(&p, &[10, -5, 0, 5], &[5, -5, 0, 5], SIXTEENTH, 1.0);
        assert_eq!(p.len(), q.len());
    }

    #[test]
    fn groove_offsets_applied_per_beat() {
        // 4 events on consecutive sixteenths; expect timing offsets
        // [10, -5, 0, 5] applied in order.
        let p = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * SIXTEENTH, 240, 60 + i as u8, 80, 0).unwrap()),
            "p",
        );
        let q = apply_groove(&p, &[10, -5, 0, 5], &[0, 0, 0, 0], SIXTEENTH, 1.0);
        // After offsetting, events may resort; match by pitch.
        for (i, orig) in p.events().iter().enumerate() {
            let new_ev = q
                .events()
                .iter()
                .find(|e| e.pitch() == orig.pitch())
                .unwrap();
            let off = [10_i64, -5, 0, 5][i];
            assert_eq!(new_ev.start_tick(), (orig.start_tick() + off).max(0));
        }
    }
}
