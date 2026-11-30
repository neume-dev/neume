//! Shared easing curves and tempo-integration primitives.

use serde::{Deserialize, Serialize};

use crate::Ticks;

/// A normalized easing curve.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ease {
    /// Hold the initial value until the endpoint.
    Hold,
    /// Linear interpolation.
    Linear,
    /// Cubic ease in.
    EaseIn,
    /// Cubic ease out.
    EaseOut,
    /// Symmetric cubic ease in and out.
    EaseInOut,
}

impl Ease {
    /// Evaluate the curve on the unit interval.
    #[must_use]
    pub fn apply(self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Self::Hold => 0.0,
            Self::Linear => u,
            Self::EaseIn => u * u * u,
            Self::EaseOut => 1.0 - (1.0 - u).powi(3),
            Self::EaseInOut if u < 0.5 => 4.0 * u.powi(3),
            Self::EaseInOut => 1.0 + (2.0 * u - 2.0).powi(3) / 2.0,
        }
    }
}

/// Closed-form seconds integral for a linear BPM ramp.
#[must_use]
pub fn seconds_linear_ramp(
    bpm_start: f64,
    bpm_end: f64,
    ramp_start: Ticks,
    ramp_end: Ticks,
    start: Ticks,
    end: Ticks,
    ppq: f64,
) -> f64 {
    if (bpm_end - bpm_start).abs() < 1e-9 {
        return (end - start) as f64 * 60.0 / (bpm_start.max(1.0) * ppq);
    }
    let span = (ramp_end - ramp_start).max(1) as f64;
    let u0 = ((start - ramp_start) as f64 / span).clamp(0.0, 1.0);
    let u1 = ((end - ramp_start) as f64 / span).clamp(0.0, 1.0);
    let b0 = (bpm_start + (bpm_end - bpm_start) * u0).max(1e-6);
    let b1 = (bpm_start + (bpm_end - bpm_start) * u1).max(1e-6);
    span * 60.0 / ppq / (bpm_end - bpm_start) * (b1 / b0).ln()
}

/// Sampled seconds integral for an eased BPM ramp.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn seconds_eased_ramp(
    bpm_start: f64,
    bpm_end: f64,
    ramp_start: Ticks,
    ramp_end: Ticks,
    ease: Ease,
    start: Ticks,
    end: Ticks,
    ppq: f64,
) -> f64 {
    let segment_span = (ramp_end - ramp_start).max(1) as f64;
    let mut total = 0.0;
    let mut cursor = start as f64;
    let end = end as f64;
    while cursor < end {
        let next = (cursor + 1.0).min(end);
        let u = (((cursor + next) * 0.5 - ramp_start as f64) / segment_span).clamp(0.0, 1.0);
        let bpm = (bpm_start + (bpm_end - bpm_start) * ease.apply(u)).max(1e-6);
        total += (next - cursor) * 60.0 / (bpm * ppq);
        cursor = next;
    }
    total
}
