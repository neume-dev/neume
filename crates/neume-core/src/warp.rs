//! Serializable phrase-local elastic time warps.

use serde::{Deserialize, Serialize};

use crate::{Ease, TickRange, Ticks};

/// Curve used inside one warp segment.
pub type WarpCurve = Ease;

/// One monotone piece of a score-to-performance tick map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarpSegment {
    /// Score-tick domain.
    pub src: TickRange,
    /// Performed tick at `src.start`.
    pub dst_start: Ticks,
    /// Rational slope numerator.
    pub slope_num: i64,
    /// Positive rational slope denominator.
    pub slope_den: i64,
    /// Normalized easing curve.
    pub curve: WarpCurve,
}

/// A sorted phrase-local piecewise time map. An empty segment list is identity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Warp {
    segments: Vec<WarpSegment>,
}

impl Warp {
    /// Identity warp.
    #[must_use]
    pub const fn identity() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// Borrow the validated segment list.
    #[must_use]
    pub fn segments(&self) -> &[WarpSegment] {
        &self.segments
    }

    /// Apply the warp, rounding its rational result to the nearest tick.
    #[must_use]
    pub fn apply(&self, tick: Ticks) -> Ticks {
        let Some(segment) = self.segments.iter().find(|s| s.src.contains(tick)) else {
            return self.offset_outside(tick);
        };
        let span = segment.src.length().max(1) as f64;
        let u = (tick - segment.src.start) as f64 / span;
        let distance =
            span * segment.curve.apply(u) * segment.slope_num as f64 / segment.slope_den as f64;
        segment.dst_start + distance.round() as Ticks
    }

    fn offset_outside(&self, tick: Ticks) -> Ticks {
        let Some(last) = self.segments.last() else {
            return tick;
        };
        if tick < self.segments[0].src.start {
            tick
        } else {
            let mapped_end =
                last.dst_start + (last.src.length() * last.slope_num).div_euclid(last.slope_den);
            mapped_end + tick - last.src.end
        }
    }

    /// Invert a piecewise-linear warp exactly on its rational carrier.
    #[must_use]
    pub fn inverse(&self) -> Self {
        let segments = self
            .segments
            .iter()
            .map(|segment| {
                let dst_end = segment.dst_start
                    + (segment.src.length() * segment.slope_num).div_euclid(segment.slope_den);
                WarpSegment {
                    src: TickRange::new(segment.dst_start, dst_end),
                    dst_start: segment.src.start,
                    slope_num: segment.slope_den,
                    slope_den: segment.slope_num,
                    curve: segment.curve,
                }
            })
            .collect();
        Self { segments }
    }

    /// Compose two warps as `self` after `other`.
    #[must_use]
    pub fn compose(&self, other: &Self) -> Self {
        if self.segments.is_empty() {
            return other.clone();
        }
        if other.segments.is_empty() {
            return self.clone();
        }
        let segments = other
            .segments
            .iter()
            .map(|segment| {
                let start = self.apply(segment.dst_start);
                let end = self.apply(other.apply(segment.src.end));
                WarpSegment {
                    src: segment.src,
                    dst_start: start,
                    slope_num: end - start,
                    slope_den: segment.src.length().max(1),
                    curve: Ease::Linear,
                }
            })
            .collect();
        Self { segments }
    }

    /// Constant rational time scale over a finite span.
    #[must_use]
    pub fn scale(num: i64, den: i64, over: TickRange) -> Self {
        assert!(num > 0 && den > 0 && over.length() > 0);
        Self {
            segments: vec![WarpSegment {
                src: over,
                dst_start: over.start,
                slope_num: num,
                slope_den: den,
                curve: Ease::Linear,
            }],
        }
    }

    /// Smooth local rubato, returning to the accumulated endpoint offset.
    #[must_use]
    pub fn rubato(over: TickRange, depth: f64, curve: WarpCurve) -> Self {
        let scale = (1.0 + depth).max(0.01);
        Self::scale((scale * 1_000_000.0).round() as i64, 1_000_000, over).with_curve(curve)
    }

    /// Agogic stretch beginning at one tick.
    #[must_use]
    pub fn agogic(at: Ticks, stretch: i64, den: i64) -> Self {
        Self::scale(stretch, den, TickRange::new(at, at + den.abs().max(1)))
    }

    /// Alternating unequal subdivision over a span.
    #[must_use]
    pub fn notes_inegales(over: TickRange, ratio: (i64, i64)) -> Self {
        assert!(ratio.0 > 0 && ratio.1 > 0);
        let mid = over.start + over.length() / 2;
        let total = ratio.0 + ratio.1;
        let first = over.length() * ratio.0 / total;
        Self {
            segments: vec![
                WarpSegment {
                    src: TickRange::new(over.start, mid),
                    dst_start: over.start,
                    slope_num: first,
                    slope_den: (mid - over.start).max(1),
                    curve: Ease::Linear,
                },
                WarpSegment {
                    src: TickRange::new(mid, over.end),
                    dst_start: over.start + first,
                    slope_num: over.length() - first,
                    slope_den: (over.end - mid).max(1),
                    curve: Ease::Linear,
                },
            ],
        }
    }

    fn with_curve(mut self, curve: WarpCurve) -> Self {
        self.segments[0].curve = curve;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_scale_inverse_and_recipes_are_monotone() {
        for tick in -16..=16 {
            assert_eq!(Warp::identity().apply(tick), tick);
        }
        let warp = Warp::scale(3, 2, TickRange::new(0, 100));
        for tick in 0..99 {
            assert!(warp.apply(tick) < warp.apply(tick + 1));
        }
        for tick in 0..100 {
            assert!((warp.inverse().apply(warp.apply(tick)) - tick).abs() <= 1);
        }
        assert_eq!(
            Warp::notes_inegales(TickRange::new(0, 120), (2, 1)).apply(60),
            80
        );
        assert_eq!(Warp::agogic(10, 2, 1).apply(11), 12);
        assert!(Warp::rubato(TickRange::new(0, 100), 0.1, Ease::EaseInOut).apply(50) > 0);
    }
}
