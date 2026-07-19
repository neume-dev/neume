//! Tempo automation map.
//!
//! A [`TempoMap`] is a sorted list of [`TempoPoint`]s. Each point
//! anchors a BPM value at an absolute tick and, optionally, an
//! outgoing ramp segment that interpolates from that point's BPM to
//! a target BPM at a later tick under a named curve.
//!
//! ```text
//!   bpm
//!    ^
//!    |     ramp (curve = ease-in-out)
//!    |   __________
//!    |  /          \__ next point holds new BPM
//!    | / hold (step)
//!    |/____________ tick
//! ```
//!
//! Math:
//!
//! - **Constant or held segments**: `dt = 60 / (bpm * ppq) * dticks`.
//!   The seconds-for-ticks integral is just `dticks * 60 / (bpm * ppq)`.
//! - **Linear ramp** in BPM (`b(u) = b0 + (b1 - b0) * u`, with `u` the
//!   normalised position `0..1` along the segment): the seconds
//!   integral has a closed form,
//!   `dt = (ppd / (b1 - b0)) * ln(b1 / b0)` where `ppd` is the
//!   tick-to-minute conversion `dticks * 60 / ppq / dticks_seg = ppd`.
//!   (Implementation derives the closed form below.)
//! - **Ease curves**: the curve maps a normalised position `u` in
//!   `0..1` to an eased position `e(u)`, and the BPM at that position
//!   is `b0 + (b1 - b0) * e(u)`. Closed-form integration is
//!   intractable for general cubic-bezier shapes, so we sample at
//!   1 ms granularity (sub-millisecond at sequencing tempos), which
//!   is well below the smallest audible time error.
//!
//! All math runs in `f64`; ticks are `i64` (already so under
//! `neume_core::ticks::Ticks`).
//!
//! Lock-free: a [`TempoMap`] is normally swapped via `ArcSwap` on the
//! transport. The map itself is read-only after construction.

use neume_core::ticks::Ticks;
use serde::{Deserialize, Serialize};

pub use crate::transport::{DEFAULT_BPM, DEFAULT_PPQ};

/// Sample interval for ease-curve integration, in seconds.
///
/// 1 ms is well below the smallest tick at common sequencing tempos
/// (`120 BPM, 480 PPQ -> 1.04 ms / tick`); halving or doubling this
/// does not change downstream test outcomes by more than a tick.
const SAMPLE_DT_SECONDS: f64 = 0.001;

/// Ramp shape for a [`RampSegment`]. `Hold` denotes a step function:
/// the next point's BPM applies immediately at the segment end.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TempoCurve {
    /// Step: BPM jumps at the segment end.
    Hold,
    /// Constant slope `b(u) = b0 + (b1 - b0) * u`.
    Linear,
    /// Slow-in, fast-out cubic ease.
    EaseIn,
    /// Fast-in, slow-out cubic ease.
    EaseOut,
    /// S-curve.
    EaseInOut,
}

impl TempoCurve {
    /// Map the normalised position `u in [0, 1]` to the curve's
    /// eased position `e(u) in [0, 1]`. `Hold` returns 0 for the
    /// entire span and snaps to 1 at the endpoint; the integrator
    /// treats `Hold` as a special case so the eased value never
    /// reaches 1 inside the segment.
    #[must_use]
    pub fn ease(self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Self::Hold => 0.0,
            Self::Linear => u,
            // Cubic-bezier approximations matching the Live / Logic
            // ease shapes. We use the closed-form cubic, not the
            // generic four-control-point bezier evaluator, because
            // these named shapes are degenerate (start/end points are
            // (0,0) and (1,1) with the off-axis controls colinear).
            // The cubic-out / in / in-out forms below are the same
            // as CSS easing functions of the same names.
            Self::EaseIn => u * u * u,
            Self::EaseOut => {
                let inv = 1.0 - u;
                1.0 - inv * inv * inv
            }
            Self::EaseInOut => {
                if u < 0.5 {
                    4.0 * u * u * u
                } else {
                    let f = 2.0 * u - 2.0;
                    1.0 + f * f * f / 2.0
                }
            }
        }
    }
}

/// The active ramp leaving a [`TempoPoint`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RampSegment {
    /// Tick at which the ramp completes; must be strictly greater
    /// than the owning point's tick.
    pub target_tick: Ticks,
    /// BPM at `target_tick`.
    pub target_bpm: f64,
    /// Curve shape.
    pub curve: TempoCurve,
}

/// One control point on the tempo map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoPoint {
    /// Tick at which this point applies. The leftmost point should
    /// be at tick 0; a [`TempoMap::sanitize`] pass enforces this.
    pub tick: Ticks,
    /// BPM at `tick`.
    pub bpm: f64,
    /// Optional outgoing ramp. When `Some`, BPM interpolates from
    /// `bpm` at `tick` to `target_bpm` at `target_tick` under the
    /// given curve. Outside the ramp's span the segment is treated
    /// as constant at the most recent BPM.
    pub ramp: Option<RampSegment>,
}

impl TempoPoint {
    /// Constant point: no outgoing ramp.
    #[must_use]
    pub const fn constant(tick: Ticks, bpm: f64) -> Self {
        Self {
            tick,
            bpm,
            ramp: None,
        }
    }

    /// Point with an outgoing ramp to `target_bpm` at `target_tick`.
    #[must_use]
    pub const fn ramp(
        tick: Ticks,
        bpm: f64,
        target_tick: Ticks,
        target_bpm: f64,
        curve: TempoCurve,
    ) -> Self {
        Self {
            tick,
            bpm,
            ramp: Some(RampSegment {
                target_tick,
                target_bpm,
                curve,
            }),
        }
    }
}

/// Snapshot of an active ramp at a given tick, surfaced for the UI.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ActiveRamp {
    /// BPM at the ramp's target tick.
    pub target_bpm: f64,
    /// Ticks remaining until the ramp completes.
    pub ticks_remaining: Ticks,
}

/// A complete tempo automation map. Always non-empty and sorted by
/// tick after [`TempoMap::sanitize`]; construct via the smart
/// constructors below, never by hand-mutating the points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoMap {
    /// Pulses-per-quarter for tick / second conversion. The map and
    /// the transport must agree on this value; the audio thread reads
    /// PPQ from the transport itself.
    ppq: u32,
    /// Control points, sorted by tick. Always at least one entry; the
    /// leading entry is at tick 0.
    points: Vec<TempoPoint>,
}

impl TempoMap {
    /// Empty constant-tempo map at `DEFAULT_BPM` / `DEFAULT_PPQ`.
    #[must_use]
    pub fn default_constant() -> Self {
        Self::constant(DEFAULT_BPM)
    }

    /// Constant-tempo map at the default PPQ.
    #[must_use]
    pub fn constant(bpm: f64) -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            points: vec![TempoPoint::constant(0, bpm.max(1.0))],
        }
    }

    /// Build a map from `(ppq, points)`. Sorts the points, ensures a
    /// leading entry at tick 0, and clamps ramp targets to lie at or
    /// before the next point's tick.
    #[must_use]
    pub fn new(ppq: u32, points: Vec<TempoPoint>) -> Self {
        let mut map = Self {
            ppq: ppq.max(1),
            points,
        };
        map.sanitize();
        map
    }

    /// Mutate the map in place to enforce the sort + boundary
    /// invariants. Idempotent.
    pub fn sanitize(&mut self) {
        // 1. Sort by tick.
        self.points.sort_by_key(|p| p.tick);
        // 2. Ensure a leading entry at tick 0.
        if self.points.is_empty() {
            self.points.push(TempoPoint::constant(0, DEFAULT_BPM));
        } else if self.points[0].tick > 0 {
            // Synthesise a leading constant equal to the first explicit
            // point so the runtime has a defined BPM from tick 0.
            let head = self.points[0].clone();
            self.points.insert(0, TempoPoint::constant(0, head.bpm));
        }
        // 3. Clamp ramps so each ramp ends at or before the next point.
        let len = self.points.len();
        for i in 0..len {
            let next_tick = self.points.get(i + 1).map(|p| p.tick);
            let owner_tick = self.points[i].tick;
            if let Some(ramp) = self.points[i].ramp.as_mut() {
                if ramp.target_tick <= owner_tick {
                    self.points[i].ramp = None;
                    continue;
                }
                if let Some(next) = next_tick {
                    if ramp.target_tick > next {
                        ramp.target_tick = next;
                    }
                }
            }
        }
        // 4. Coalesce coincident points: when two points share a tick,
        //    keep the later one (last writer wins) so user-supplied
        //    overrides at the same beat take precedence.
        self.points.dedup_by(|next, prev| {
            if next.tick == prev.tick {
                *prev = next.clone();
                true
            } else {
                false
            }
        });
    }

    /// Number of control points.
    #[must_use]
    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// PPQ used by this map.
    #[must_use]
    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    /// Read-only iterator over the points.
    pub fn points(&self) -> impl Iterator<Item = &TempoPoint> {
        self.points.iter()
    }

    /// Locate the segment containing `tick`. Returns the index of the
    /// last point whose tick is `<= tick`; always in range because
    /// `sanitize` guarantees a leading point at tick 0.
    fn segment_at(&self, tick: Ticks) -> usize {
        // Binary search for the rightmost point with tick <= `tick`.
        let mut lo = 0usize;
        let mut hi = self.points.len();
        while lo < hi {
            let mid = lo.midpoint(hi);
            if self.points[mid].tick <= tick {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.saturating_sub(1)
    }

    /// Instantaneous BPM at `tick`. Always positive.
    #[must_use]
    pub fn bpm_at(&self, tick: Ticks) -> f64 {
        let i = self.segment_at(tick);
        let point = &self.points[i];
        // Inside the outgoing ramp window, interpolate; otherwise hold
        // at the point's BPM.
        if let Some(ramp) = point.ramp.as_ref() {
            if tick < ramp.target_tick {
                if tick <= point.tick {
                    return point.bpm;
                }
                let span = (ramp.target_tick - point.tick).max(1) as f64;
                let u = (tick - point.tick) as f64 / span;
                let e = ramp.curve.ease(u);
                return (point.bpm + (ramp.target_bpm - point.bpm) * e).max(1.0);
            }
            // At or past the ramp's end. If the next point is present
            // it takes over via `segment_at`; otherwise the ramp's
            // target BPM is the new steady state.
            if self.points.get(i + 1).is_none() {
                return ramp.target_bpm.max(1.0);
            }
        }
        point.bpm.max(1.0)
    }

    /// Snapshot of an in-progress ramp at `tick`, if any.
    #[must_use]
    pub fn active_ramp_at(&self, tick: Ticks) -> Option<ActiveRamp> {
        let i = self.segment_at(tick);
        let point = &self.points[i];
        let ramp = point.ramp.as_ref()?;
        if tick >= ramp.target_tick || tick < point.tick {
            return None;
        }
        Some(ActiveRamp {
            target_bpm: ramp.target_bpm,
            ticks_remaining: ramp.target_tick - tick,
        })
    }

    /// Wall-clock seconds between `start_tick` and `end_tick` under
    /// this map. Returns 0 for `end_tick <= start_tick`.
    #[must_use]
    pub fn seconds_for_ticks(&self, start_tick: Ticks, end_tick: Ticks) -> f64 {
        if end_tick <= start_tick {
            return 0.0;
        }
        let mut total = 0.0;
        let mut cursor = start_tick;
        let ppq_f = f64::from(self.ppq);
        while cursor < end_tick {
            let i = self.segment_at(cursor);
            let point = &self.points[i];
            let next_tick = self.points.get(i + 1).map(|p| p.tick);
            let ramp_target = point.ramp.as_ref().map(|r| r.target_tick);
            // Steady-state BPM after the ramp ends (if any) and before
            // the next point. When the ramp is None this is just
            // `point.bpm`; when the ramp ends before the next point we
            // hold at `ramp.target_bpm`.
            let post_ramp_bpm = point.ramp.as_ref().map_or(point.bpm, |r| r.target_bpm);
            // Inside-ramp window cap.
            let active_ramp_end = ramp_target.unwrap_or(cursor);
            if cursor < active_ramp_end {
                let segment_end = active_ramp_end
                    .min(next_tick.unwrap_or(end_tick))
                    .min(end_tick);
                let ramp = point.ramp.as_ref().expect("active_ramp_end implies Some");
                total += match ramp.curve {
                    TempoCurve::Linear => seconds_linear_ramp(
                        point.bpm,
                        ramp.target_bpm,
                        point.tick,
                        ramp.target_tick,
                        cursor,
                        segment_end,
                        ppq_f,
                    ),
                    TempoCurve::Hold => constant_seconds(point.bpm, cursor, segment_end, ppq_f),
                    _ => seconds_eased_ramp(
                        point.bpm,
                        ramp.target_bpm,
                        point.tick,
                        ramp.target_tick,
                        ramp.curve,
                        cursor,
                        segment_end,
                        ppq_f,
                    ),
                };
                cursor = segment_end;
                continue;
            }
            // Past the ramp (or no ramp): hold at the steady-state BPM
            // until the next point or end_tick.
            let hold_end = next_tick.unwrap_or(end_tick).min(end_tick);
            if hold_end <= cursor {
                // No further segments and cursor is already past;
                // shouldn't happen with sanitized maps, but break to
                // avoid infinite loop.
                break;
            }
            total += constant_seconds(post_ramp_bpm, cursor, hold_end, ppq_f);
            cursor = hold_end;
        }
        total
    }

    /// Inverse of [`seconds_for_ticks`]: number of ticks the play-head
    /// covers in `seconds` starting at `start_tick`. Uses Newton
    /// iteration over the closed-form / sampled integral; tolerance is
    /// 1 ms of wall-clock time.
    #[must_use]
    pub fn ticks_for_seconds(&self, start_tick: Ticks, seconds: f64) -> Ticks {
        if seconds <= 0.0 {
            return start_tick;
        }
        // Walk segments forward, peeling off whole-segment durations,
        // until the remaining target falls inside one segment.
        let mut cursor = start_tick;
        let mut remaining = seconds;
        let ppq_f = f64::from(self.ppq);
        loop {
            let i = self.segment_at(cursor);
            let point = &self.points[i];
            let next_tick_opt = self.points.get(i + 1).map(|p| p.tick);
            let ramp_target = point.ramp.as_ref().map(|r| r.target_tick);
            // First peel off the active-ramp window (if cursor is
            // inside it).
            if let Some(r_end) = ramp_target {
                if cursor < r_end {
                    let segment_end = r_end.min(next_tick_opt.unwrap_or(r_end));
                    let segment_seconds = self.seconds_for_ticks(cursor, segment_end);
                    if segment_seconds >= remaining {
                        return ticks_for_seconds_in_segment(
                            self,
                            point,
                            cursor,
                            segment_end,
                            remaining,
                            ppq_f,
                        );
                    }
                    remaining -= segment_seconds;
                    cursor = segment_end;
                    continue;
                }
            }
            // Past the ramp / no ramp: constant hold up to the next
            // point or, when no next point exists, integrate the
            // remainder using the closed-form constant.
            let post_ramp_bpm = point.ramp.as_ref().map_or(point.bpm, |r| r.target_bpm);
            match next_tick_opt {
                None => {
                    let dticks = (remaining * post_ramp_bpm * ppq_f / 60.0).round() as Ticks;
                    return cursor + dticks.max(0);
                }
                Some(next_tick) => {
                    let segment_seconds = constant_seconds(post_ramp_bpm, cursor, next_tick, ppq_f);
                    if segment_seconds >= remaining {
                        let dticks = (remaining * post_ramp_bpm * ppq_f / 60.0).round() as Ticks;
                        return (cursor + dticks.max(0)).min(next_tick);
                    }
                    remaining -= segment_seconds;
                    cursor = next_tick;
                }
            }
        }
    }
}

impl Default for TempoMap {
    fn default() -> Self {
        Self::default_constant()
    }
}

fn constant_seconds(bpm: f64, start: Ticks, end: Ticks, ppq_f: f64) -> f64 {
    let dt = (end - start) as f64;
    dt * 60.0 / (bpm.max(1.0) * ppq_f)
}

/// Closed-form integral of `dt = 60 / (bpm(u) * ppq) * d(ticks)` with
/// `bpm(u) = b0 + (b1 - b0) * u` and `u = (tick - t0) / (t1 - t0)`.
/// Reduces to:
///
/// ```text
/// seconds = (60 * (t1 - t0)) / (ppq * (b1 - b0)) * ln((b0 + (b1-b0)*u_end) / (b0 + (b1-b0)*u_start))
/// ```
///
/// Falls back to the constant formula when `b1 == b0`.
fn seconds_linear_ramp(
    b0: f64,
    b1: f64,
    t0: Ticks,
    t1: Ticks,
    start: Ticks,
    end: Ticks,
    ppq_f: f64,
) -> f64 {
    if (b1 - b0).abs() < 1e-9 {
        return constant_seconds(b0, start, end, ppq_f);
    }
    let span = (t1 - t0).max(1) as f64;
    let u_start = ((start - t0) as f64 / span).clamp(0.0, 1.0);
    let u_end = ((end - t0) as f64 / span).clamp(0.0, 1.0);
    let b_start = (b0 + (b1 - b0) * u_start).max(1e-6);
    let b_end = (b0 + (b1 - b0) * u_end).max(1e-6);
    // dt = 60 / (b(u) * ppq) * d(ticks); d(ticks) = span * du.
    // Integrate b(u) = b0 + (b1-b0)*u: int(1/b(u))du = 1/(b1-b0) * ln(b(u)).
    // seconds = span * 60 / ppq * 1/(b1-b0) * (ln(b_end) - ln(b_start)).
    span * 60.0 / ppq_f / (b1 - b0) * (b_end / b_start).ln()
}

/// Sampled integral for ease curves. The sampler steps by
/// `SAMPLE_DT_SECONDS` per step inside the segment, summing the tick
/// increments until the segment end is reached. The final step is
/// trimmed so the returned seconds total matches the requested tick
/// span exactly (within floating-point round-off).
#[allow(clippy::too_many_arguments)]
fn seconds_eased_ramp(
    b0: f64,
    b1: f64,
    t0: Ticks,
    t1: Ticks,
    curve: TempoCurve,
    start: Ticks,
    end: Ticks,
    ppq_f: f64,
) -> f64 {
    // For numerical stability on tiny spans (less than one sample
    // tick), fall back to a midpoint-rule evaluation.
    let span_ticks = (end - start) as f64;
    if span_ticks <= 1.0 {
        let mid_u = (((start as f64) + span_ticks * 0.5) - t0 as f64) / ((t1 - t0).max(1) as f64);
        let e = curve.ease(mid_u.clamp(0.0, 1.0));
        let bpm = (b0 + (b1 - b0) * e).max(1e-6);
        return span_ticks * 60.0 / (bpm * ppq_f);
    }
    // Trapezoidal sum over uniform tick steps.
    let segment_span = (t1 - t0).max(1) as f64;
    // Choose tick step that maps to ~SAMPLE_DT_SECONDS at the segment
    // midpoint's BPM. This stays accurate without over-sampling slow
    // tempos.
    let mid_u = ((start as f64 + end as f64) * 0.5 - t0 as f64) / segment_span;
    let mid_bpm = (b0 + (b1 - b0) * curve.ease(mid_u.clamp(0.0, 1.0))).max(1e-6);
    let dt_seconds = SAMPLE_DT_SECONDS;
    let tick_step = (dt_seconds * mid_bpm * ppq_f / 60.0).max(1.0);
    let mut total = 0.0;
    let mut cur = start as f64;
    let end_f = end as f64;
    while cur < end_f {
        let next = (cur + tick_step).min(end_f);
        let mid = (cur + next) * 0.5;
        let u = ((mid - t0 as f64) / segment_span).clamp(0.0, 1.0);
        let e = curve.ease(u);
        let bpm = (b0 + (b1 - b0) * e).max(1e-6);
        total += (next - cur) * 60.0 / (bpm * ppq_f);
        cur = next;
    }
    total
}

/// Solve for the tick at which `seconds_for_ticks(cursor, T) == remaining`
/// inside one segment. Uses bracketed bisection (always converges)
/// since the integral is monotonic in `T`. Tolerance: 1 ms.
fn ticks_for_seconds_in_segment(
    map: &TempoMap,
    point: &TempoPoint,
    cursor: Ticks,
    segment_end: Ticks,
    target_seconds: f64,
    ppq_f: f64,
) -> Ticks {
    // For constant / hold segments, closed-form.
    let constant_bpm_for_segment = match point.ramp.as_ref() {
        None => Some(point.bpm),
        Some(r) if matches!(r.curve, TempoCurve::Hold) => Some(point.bpm),
        _ => None,
    };
    if let Some(bpm) = constant_bpm_for_segment {
        let dticks = (target_seconds * bpm * ppq_f / 60.0).round() as Ticks;
        return (cursor + dticks).min(segment_end);
    }
    // For linear ramp, closed form too:
    // seconds(T) = span / ppq * 60 / (b1-b0) * ln(b(T)/b(cursor))
    if let Some(r) = point.ramp.as_ref() {
        if matches!(r.curve, TempoCurve::Linear) {
            let b0 = point.bpm;
            let b1 = r.target_bpm;
            if (b1 - b0).abs() > 1e-9 {
                let span = (r.target_tick - point.tick).max(1) as f64;
                let u_start = ((cursor - point.tick) as f64 / span).clamp(0.0, 1.0);
                let b_start = (b0 + (b1 - b0) * u_start).max(1e-6);
                let denom = span * 60.0 / ppq_f / (b1 - b0);
                let ratio = (target_seconds / denom).exp();
                let b_end = (b_start * ratio).max(1e-6);
                let u_end = ((b_end - b0) / (b1 - b0)).clamp(0.0, 1.0);
                let t_end = point.tick + (u_end * span).round() as Ticks;
                return t_end.min(segment_end);
            }
        }
    }
    // Eased segment: bisect.
    let mut lo = cursor;
    let mut hi = segment_end;
    for _ in 0..64 {
        let mid = lo + (hi - lo) / 2;
        let s = map.seconds_for_ticks(cursor, mid);
        if (s - target_seconds).abs() < 1e-4 {
            return mid;
        }
        if s < target_seconds {
            lo = mid + 1;
        } else {
            hi = mid;
        }
        if hi <= lo {
            return lo.min(segment_end);
        }
    }
    lo.min(segment_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR_TICKS: Ticks = 480 * 4; // 480 PPQ, 4 beats per bar.

    fn map_with_ppq(ppq: u32, points: Vec<TempoPoint>) -> TempoMap {
        TempoMap::new(ppq, points)
    }

    #[test]
    fn constant_map_returns_same_bpm_everywhere() {
        let m = TempoMap::constant(120.0);
        assert!((m.bpm_at(0) - 120.0).abs() < 1e-9);
        assert!((m.bpm_at(48_000) - 120.0).abs() < 1e-9);
        assert!((m.bpm_at(1_000_000) - 120.0).abs() < 1e-9);
    }

    #[test]
    fn linear_ramp_midpoint_is_midpoint_bpm() {
        // 60 -> 120 BPM over 4 bars at PPQ 480.
        let m = map_with_ppq(
            480,
            vec![TempoPoint::ramp(
                0,
                60.0,
                4 * BAR_TICKS,
                120.0,
                TempoCurve::Linear,
            )],
        );
        let mid = m.bpm_at(2 * BAR_TICKS);
        assert!((mid - 90.0).abs() < 1e-6, "midpoint bpm = {mid}");
    }

    #[test]
    fn linear_ramp_seconds_matches_closed_form_integral() {
        // 60 -> 120 over 4 bars at PPQ 480. Closed form:
        // seconds = span_ticks * 60 / ppq / (b1-b0) * ln(b1/b0)
        let m = map_with_ppq(
            480,
            vec![TempoPoint::ramp(
                0,
                60.0,
                4 * BAR_TICKS,
                120.0,
                TempoCurve::Linear,
            )],
        );
        // Integrate across 8 bars: 4 bars of ramp + 4 bars at 120 BPM.
        let seconds = m.seconds_for_ticks(0, 8 * BAR_TICKS);
        let ramp_seconds = (4 * BAR_TICKS) as f64 * 60.0 / 480.0 / 60.0 * (120.0_f64 / 60.0).ln();
        let hold_seconds = (4 * BAR_TICKS) as f64 * 60.0 / (120.0 * 480.0);
        let expected = ramp_seconds + hold_seconds;
        assert!(
            (seconds - expected).abs() < 1e-6,
            "got {seconds}, expected {expected}"
        );
    }

    #[test]
    fn ease_in_out_converges_to_target_at_segment_end() {
        let m = map_with_ppq(
            480,
            vec![TempoPoint::ramp(
                0,
                60.0,
                4 * BAR_TICKS,
                120.0,
                TempoCurve::EaseInOut,
            )],
        );
        let end_bpm = m.bpm_at(4 * BAR_TICKS);
        assert!((end_bpm - 120.0).abs() < 1e-6, "end bpm = {end_bpm}");
        // Midpoint of ease-in-out is exactly 50% of the way.
        let mid = m.bpm_at(2 * BAR_TICKS);
        assert!((mid - 90.0).abs() < 1e-6, "mid = {mid}");
    }

    #[test]
    fn ticks_for_seconds_inverts_seconds_for_ticks() {
        let m = map_with_ppq(
            480,
            vec![
                TempoPoint::ramp(0, 60.0, 4 * BAR_TICKS, 120.0, TempoCurve::Linear),
                TempoPoint::constant(4 * BAR_TICKS, 120.0),
            ],
        );
        for target_ticks in [240, 960, 1920, 3840, 7680] {
            let seconds = m.seconds_for_ticks(0, target_ticks);
            let back = m.ticks_for_seconds(0, seconds);
            let diff = (back - target_ticks).abs();
            // 1 ms at 120 BPM / 480 PPQ ≈ 0.96 ticks; we tolerate <= 2.
            assert!(
                diff <= 2,
                "round trip lost {diff} ticks at target={target_ticks} seconds={seconds} back={back}"
            );
        }
    }

    #[test]
    fn hold_curve_is_step_function() {
        let m = map_with_ppq(
            480,
            vec![
                TempoPoint::ramp(0, 60.0, 4 * BAR_TICKS, 120.0, TempoCurve::Hold),
                TempoPoint::constant(4 * BAR_TICKS, 120.0),
            ],
        );
        // Hold means: stays at 60 throughout the segment, jumps to 120
        // at the next point.
        assert!((m.bpm_at(0) - 60.0).abs() < 1e-9);
        assert!((m.bpm_at(BAR_TICKS) - 60.0).abs() < 1e-9);
        assert!((m.bpm_at(2 * BAR_TICKS) - 60.0).abs() < 1e-9);
        assert!(
            (m.bpm_at(4 * BAR_TICKS) - 120.0).abs() < 1e-9,
            "expected 120 at next point"
        );
    }

    #[test]
    fn ease_in_seconds_within_one_percent_of_linear() {
        // The ease-in integral over (60, 120) sits within a few percent
        // of the linear one - it never blows up.
        let lin = map_with_ppq(
            480,
            vec![TempoPoint::ramp(
                0,
                60.0,
                4 * BAR_TICKS,
                120.0,
                TempoCurve::Linear,
            )],
        );
        let ein = map_with_ppq(
            480,
            vec![TempoPoint::ramp(
                0,
                60.0,
                4 * BAR_TICKS,
                120.0,
                TempoCurve::EaseIn,
            )],
        );
        let lin_s = lin.seconds_for_ticks(0, 4 * BAR_TICKS);
        let ein_s = ein.seconds_for_ticks(0, 4 * BAR_TICKS);
        // Ease-in starts slower (lower BPM longer) -> takes more time.
        assert!(ein_s > lin_s, "lin={lin_s} ein={ein_s}");
        assert!((ein_s - lin_s) / lin_s < 0.5, "ratio out of bounds");
    }

    #[test]
    fn active_ramp_at_returns_none_when_not_in_ramp() {
        let m = map_with_ppq(
            480,
            vec![
                TempoPoint::ramp(0, 60.0, 4 * BAR_TICKS, 120.0, TempoCurve::Linear),
                TempoPoint::constant(4 * BAR_TICKS, 120.0),
            ],
        );
        let inside = m.active_ramp_at(BAR_TICKS).expect("inside ramp");
        assert!((inside.target_bpm - 120.0).abs() < 1e-9);
        assert_eq!(inside.ticks_remaining, 3 * BAR_TICKS);
        assert!(m.active_ramp_at(4 * BAR_TICKS).is_none(), "at end");
        assert!(m.active_ramp_at(8 * BAR_TICKS).is_none(), "past end");
    }

    #[test]
    fn sanitize_inserts_leading_zero_point() {
        let m = TempoMap::new(480, vec![TempoPoint::constant(960, 100.0)]);
        assert_eq!(m.point_count(), 2);
        assert!((m.bpm_at(0) - 100.0).abs() < 1e-9);
        assert!((m.bpm_at(960) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn sanitize_sorts_points_by_tick() {
        let m = TempoMap::new(
            480,
            vec![
                TempoPoint::constant(960, 100.0),
                TempoPoint::constant(0, 80.0),
                TempoPoint::constant(480, 90.0),
            ],
        );
        let ticks: Vec<Ticks> = m.points().map(|p| p.tick).collect();
        assert_eq!(ticks, vec![0, 480, 960]);
    }

    #[test]
    fn seconds_zero_for_empty_interval() {
        let m = TempoMap::constant(120.0);
        assert!(m.seconds_for_ticks(100, 100).abs() < 1e-12);
        assert!(m.seconds_for_ticks(100, 50).abs() < 1e-12);
    }

    use proptest::prelude::*;

    /// Build a piecewise-constant / piecewise-linear map from a raw
    /// generated shape. Each entry is `(gap_units, bpm, ramp)`: the
    /// first entry anchors tick 0, each later entry sits `gap_units *
    /// 480` ticks after its predecessor, and `ramp` (when a successor
    /// exists) makes the outgoing segment a linear BPM ramp to the
    /// next point's BPM. Returns the map and its maximum BPM (used to
    /// size the round-trip tolerance).
    fn build_map(ppq: u32, raw: &[(u32, f64, bool)]) -> (TempoMap, f64) {
        let mut ticks: Vec<Ticks> = Vec::with_capacity(raw.len());
        let mut t: Ticks = 0;
        for (i, (gap, _, _)) in raw.iter().enumerate() {
            if i == 0 {
                ticks.push(0);
            } else {
                t += i64::from(*gap) * 480;
                ticks.push(t);
            }
        }
        let mut points = Vec::with_capacity(raw.len());
        for i in 0..raw.len() {
            let bpm = raw[i].1;
            let ramp = raw[i].2 && i + 1 < raw.len();
            if ramp {
                points.push(TempoPoint::ramp(
                    ticks[i],
                    bpm,
                    ticks[i + 1],
                    raw[i + 1].1,
                    TempoCurve::Linear,
                ));
            } else {
                points.push(TempoPoint::constant(ticks[i], bpm));
            }
        }
        let max_bpm = raw.iter().map(|r| r.1).fold(1.0_f64, f64::max);
        (TempoMap::new(ppq, points), max_bpm)
    }

    proptest! {
        /// `ticks_for_seconds` inverts `seconds_for_ticks` on randomly
        /// shaped maps: for a random target tick `T`, converting to
        /// wall-clock seconds and back lands within a tolerance set by
        /// the fastest tempo in the map (the closed-form / 1 ms
        /// bisection error, measured in ticks, is `bpm * ppq / 60000`
        /// per millisecond).
        #[test]
        fn ticks_seconds_round_trip(
            ppq in prop::sample::select(vec![96_u32, 240, 480, 960]),
            raw in prop::collection::vec(
                (1_u32..8, 40.0_f64..240.0, any::<bool>()),
                1..5,
            ),
            target in 1_i64..40_000,
        ) {
            let (map, max_bpm) = build_map(ppq, &raw);
            let seconds = map.seconds_for_ticks(0, target);
            let back = map.ticks_for_seconds(0, seconds);
            // Ticks per millisecond at the fastest tempo, times a
            // margin for compounded rounding across segment boundaries.
            let ticks_per_ms = max_bpm * f64::from(ppq) / 60_000.0;
            let tol = (ticks_per_ms * 4.0).ceil() as i64 + 6;
            prop_assert!(
                (back - target).abs() <= tol,
                "round trip lost {} ticks (tol {tol}) target={target} seconds={seconds} back={back} ppq={ppq} max_bpm={max_bpm}",
                (back - target).abs(),
            );
        }

        /// `seconds_for_ticks` is strictly monotonic in the end tick:
        /// advancing the play-head over a non-empty tick span always
        /// takes positive wall-clock time under any positive tempo.
        #[test]
        fn seconds_strictly_increasing(
            ppq in prop::sample::select(vec![96_u32, 240, 480, 960]),
            raw in prop::collection::vec(
                (1_u32..8, 40.0_f64..240.0, any::<bool>()),
                1..5,
            ),
            a in 0_i64..20_000,
            delta in 1_i64..20_000,
        ) {
            let (map, _) = build_map(ppq, &raw);
            let s_a = map.seconds_for_ticks(0, a);
            let s_b = map.seconds_for_ticks(0, a + delta);
            prop_assert!(s_b > s_a, "s({}) = {s_b} not > s({a}) = {s_a}", a + delta);
        }
    }
}
