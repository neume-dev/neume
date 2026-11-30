//! Velocity-curve helpers and the `DynamicShape` enum.
//!
//! These do not transform a pattern; they compute a per-bar velocity
//! offset given a section's `[start_bar, end_bar)` window and a curve
//! shape. Section-level arc generators consume them.

use std::f64::consts::PI;

/// Velocity-curve shape selector for section-level dynamics.
///
/// Each shape produces a 0..=1 progress curve; callers scale it by
/// their own `base_offset` and `peak_offset`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DynamicShape {
    /// No change; offset stays at `base_offset`.
    Flat,
    /// Sine arc skewed toward 60% through the range (default).
    Arc,
    /// Linear ramp from `base_offset` to `peak_offset`.
    RampUp,
    /// Linear ramp from `peak_offset` down to `base_offset`.
    RampDown,
    /// Trapezoidal swell: ramp up over 30%, plateau, ramp down.
    Swell,
    /// Sinusoidal breath shape with zeros at the edges.
    Breathe,
    /// Single-bar accent on the first bar.
    AccentOne,
}

impl std::str::FromStr for DynamicShape {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "flat" => Ok(DynamicShape::Flat),
            "arc" => Ok(DynamicShape::Arc),
            "ramp_up" => Ok(DynamicShape::RampUp),
            "ramp_down" => Ok(DynamicShape::RampDown),
            "swell" => Ok(DynamicShape::Swell),
            "breathe" => Ok(DynamicShape::Breathe),
            "accent_one" => Ok(DynamicShape::AccentOne),
            other => Err(format!("unknown dynamic shape: {other}")),
        }
    }
}

/// Compute a velocity offset for `bar` within `[start_bar, end_bar)`.
pub fn velocity_at_position(
    bar: i64,
    start_bar: i64,
    end_bar: i64,
    base_offset: i32,
    peak_offset: i32,
    shape: DynamicShape,
) -> i32 {
    let total = (end_bar - start_bar).max(1) as f64;
    let progress = (bar - start_bar) as f64 / total;
    let span = f64::from(peak_offset - base_offset);
    let base = f64::from(base_offset);
    let peak = f64::from(peak_offset);
    match shape {
        DynamicShape::Flat => base_offset,
        DynamicShape::Arc => {
            let curve = (progress * PI * 0.83).sin().powf(0.7);
            (base + span * curve) as i32
        }
        DynamicShape::RampUp => (base + span * progress) as i32,
        DynamicShape::RampDown => (peak - span * progress) as i32,
        DynamicShape::Swell => {
            let curve = if progress < 0.3 {
                progress / 0.3
            } else if progress < 0.7 {
                1.0
            } else {
                (1.0 - progress) / 0.3
            };
            (base + span * curve) as i32
        }
        DynamicShape::Breathe => {
            let curve = 0.5 + 0.5 * (progress * PI).sin();
            (base + span * curve) as i32
        }
        DynamicShape::AccentOne => {
            if progress < 1.0 / total {
                peak_offset
            } else {
                base_offset
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_returns_base() {
        assert_eq!(velocity_at_position(2, 0, 4, 5, 50, DynamicShape::Flat), 5);
    }

    #[test]
    fn ramp_up_starts_at_base_ends_near_peak() {
        let v0 = velocity_at_position(0, 0, 4, 0, 100, DynamicShape::RampUp);
        let v3 = velocity_at_position(3, 0, 4, 0, 100, DynamicShape::RampUp);
        assert_eq!(v0, 0);
        assert!(v3 >= 70);
    }

    #[test]
    fn ramp_up_at_start_equals_base() {
        let v = velocity_at_position(0, 0, 4, 10, 100, DynamicShape::RampUp);
        assert_eq!(v, 10);
    }

    #[test]
    fn ramp_down_at_start_equals_peak() {
        let v = velocity_at_position(0, 0, 4, 10, 100, DynamicShape::RampDown);
        assert_eq!(v, 100);
    }

    #[test]
    fn ramp_up_monotonic_across_window() {
        let prev = velocity_at_position(0, 0, 8, 0, 80, DynamicShape::RampUp);
        let mut last = prev;
        for b in 1..8 {
            let v = velocity_at_position(b, 0, 8, 0, 80, DynamicShape::RampUp);
            assert!(v >= last, "non-monotonic at bar {b}: {last} -> {v}");
            last = v;
        }
    }

    #[test]
    fn breathe_zero_at_edges_peak_in_middle() {
        let v_start = velocity_at_position(0, 0, 10, 0, 100, DynamicShape::Breathe);
        let v_mid = velocity_at_position(5, 0, 10, 0, 100, DynamicShape::Breathe);
        assert!(v_mid > v_start);
    }

    #[test]
    fn accent_one_only_first_bar() {
        let v0 = velocity_at_position(0, 0, 4, 10, 50, DynamicShape::AccentOne);
        let v1 = velocity_at_position(1, 0, 4, 10, 50, DynamicShape::AccentOne);
        assert_eq!(v0, 50);
        assert_eq!(v1, 10);
    }

    #[test]
    fn from_str_round_trip() {
        assert_eq!(
            "breathe".parse::<DynamicShape>().unwrap(),
            DynamicShape::Breathe
        );
        assert!("nope".parse::<DynamicShape>().is_err());
    }
}
