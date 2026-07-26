//! Piecewise-constant timelines for meter and tempo.
//!
//! `TimelineMeter` represents tempo and time signature as a
//! piecewise-constant function over
//! `Range<Ticks>`. Every foreign DSL with mid-piece meter or tempo
//! changes (Lilypond `\time 6/8`, ABC `M:`, MusicXML `<time>`,
//! MIDI tempo metas) now has a first-class neume target, so the
//! round-trip law `parse → neume → emit ≡ id` can hold for these
//! constructs without a lens complement.
//!
//! ## Algebra (RFC: `notes/neume-homogenization-rfc.md`)
//!
//! A [`TimelineMeter`] is a finite list of [`TimelineSegment`]s whose
//! `range` fields are pairwise disjoint. Operations:
//!
//! * [`TimelineMeter::at`]: point query, the partial denotation
//!   `Tick → Option<(Meter, BPM)>`.
//! * [`TimelineMeter::push`]: extend with a non-overlapping segment.
//!   Rejects overlaps; the partition invariant is enforced.
//! * [`TimelineMeter::shift`]: translate every segment by a constant
//!   tick offset.
//! * [`TimelineMeter::restrict`]: clip every segment to an enclosing
//!   range (intersection on each entry, drops empties).
//! * [`TimelineMeter::compose`]: left-biased disjoint union; the
//!   right argument's segments must not overlap any segment in the
//!   left argument. (Total-cover is not required; gaps mean "ambient
//!   default applies", in keeping with how Lilypond `\tempo` and
//!   MusicXML `<sound tempo>` work: a piece without an explicit mark
//!   defaults to the parent or the session ambient.)
//!
//! ## Theory
//!
//! [`neume_cat::theories::timeline`](https://docs.rs/neume-cat) declares
//! the panproto-gat Theory with sorts `Tick`, `Meter`, `BPM`, `Segment`,
//! `Timeline` and equations enforcing pairwise-disjoint segments and
//! identity / associativity of `compose`.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

use crate::context::RhythmicContext;
use crate::cycle::CycleForm;
use crate::ticks::{Meter, Ticks};

/// Tempo in beats per minute. Carried as `f64` so non-integer tempi
/// (e.g. `120.5`) round-trip without quantisation.
pub type Bpm = f64;

/// A half-open tick range `[start, end)`. End-exclusive, matching the
/// convention used by [`crate::section::Section`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TickRange {
    /// Inclusive start tick.
    pub start: Ticks,
    /// Exclusive end tick.
    pub end: Ticks,
}

impl TickRange {
    /// Construct a range, normalising swapped endpoints so `start <= end`.
    #[must_use]
    pub const fn new(start: Ticks, end: Ticks) -> Self {
        if start <= end {
            Self { start, end }
        } else {
            Self {
                start: end,
                end: start,
            }
        }
    }

    /// Length of the range in ticks; always non-negative.
    #[must_use]
    pub const fn length(self) -> Ticks {
        self.end - self.start
    }

    /// Whether the range contains `tick`.
    #[must_use]
    pub const fn contains(self, tick: Ticks) -> bool {
        self.start <= tick && tick < self.end
    }

    /// Whether two ranges share any tick. Disjoint ranges allow
    /// `a.end == b.start` (the half-open convention; touching ranges
    /// are not overlapping).
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// Intersection of two ranges; `None` if disjoint.
    #[must_use]
    pub const fn intersect(self, other: Self) -> Option<Self> {
        let s = if self.start > other.start {
            self.start
        } else {
            other.start
        };
        let e = if self.end < other.end {
            self.end
        } else {
            other.end
        };
        if s < e {
            Some(Self { start: s, end: e })
        } else {
            None
        }
    }
}

/// One labelled segment in a timeline: a tick range with an attached
/// `(meter, bpm)` pair.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimelineSegment {
    /// Tick range the segment covers.
    pub range: TickRange,
    /// Time signature in force during the segment.
    pub meter: Meter,
    /// Grouped cycle in force during the segment. `None` means the
    /// uniform cycle derived from [`meter`](Self::meter).
    #[serde(deserialize_with = "deserialize_explicit_cycle")]
    pub cycle: Option<CycleForm>,
    /// Tempo in BPM during the segment.
    pub bpm: Bpm,
}

fn deserialize_explicit_cycle<'de, D>(deserializer: D) -> Result<Option<CycleForm>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<CycleForm>::deserialize(deserializer)
}

impl TimelineSegment {
    /// Construct a segment.
    #[must_use]
    pub const fn new(range: TickRange, meter: Meter, bpm: Bpm) -> Self {
        Self {
            range,
            meter,
            cycle: None,
            bpm,
        }
    }

    /// Attach an explicit grouped cycle to this segment.
    #[must_use]
    pub fn with_cycle(mut self, cycle: CycleForm) -> Self {
        self.cycle = Some(cycle);
        self
    }

    /// Authoritative bar or cycle length for the segment.
    #[must_use]
    pub fn cycle_ticks(&self) -> Ticks {
        self.cycle
            .as_ref()
            .map_or_else(|| self.meter.ticks_per_bar(), CycleForm::cycle_ticks)
    }
}

/// Errors produced when building or composing timelines.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TimelineError {
    /// Two segments overlap. The partition invariant requires
    /// pairwise-disjoint ranges.
    #[error("timeline segments overlap: [{a_start}..{a_end}) and [{b_start}..{b_end})")]
    Overlap {
        /// First segment's start tick.
        a_start: Ticks,
        /// First segment's end tick.
        a_end: Ticks,
        /// Second segment's start tick.
        b_start: Ticks,
        /// Second segment's end tick.
        b_end: Ticks,
    },
    /// A segment has zero or negative length, which is meaningless.
    #[error("empty timeline segment at tick {at}")]
    Empty {
        /// The offending segment's start (== end) tick.
        at: Ticks,
    },
}

/// Piecewise-constant timeline of meter and tempo.
///
/// Invariant: `segments` is sorted by `range.start` and every pair of
/// segments is range-disjoint. Constructors enforce both; mutator
/// methods preserve them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimelineMeter {
    segments: Vec<TimelineSegment>,
}

impl TimelineMeter {
    /// Empty timeline. Every point query returns `None`; callers
    /// substitute their ambient default at the boundary.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// Build from an iterable of segments, validating the partition
    /// invariant and sorting by start tick.
    ///
    /// # Errors
    ///
    /// Returns [`TimelineError::Overlap`] if any two segments share a
    /// tick, or [`TimelineError::Empty`] for zero-length segments.
    pub fn from_segments<I>(segments: I) -> Result<Self, TimelineError>
    where
        I: IntoIterator<Item = TimelineSegment>,
    {
        let mut sorted: Vec<TimelineSegment> = segments.into_iter().collect();
        for s in &sorted {
            if s.range.length() <= 0 {
                return Err(TimelineError::Empty { at: s.range.start });
            }
        }
        sorted.sort_by_key(|segment| segment.range.start);
        for win in sorted.windows(2) {
            if win[0].range.overlaps(win[1].range) {
                return Err(TimelineError::Overlap {
                    a_start: win[0].range.start,
                    a_end: win[0].range.end,
                    b_start: win[1].range.start,
                    b_end: win[1].range.end,
                });
            }
        }
        Ok(Self { segments: sorted })
    }

    /// Read-only view of the underlying segments, in tick order.
    #[must_use]
    pub fn segments(&self) -> &[TimelineSegment] {
        &self.segments
    }

    /// Point query: which segment is active at `tick`, if any.
    #[must_use]
    pub fn at(&self, tick: Ticks) -> Option<&TimelineSegment> {
        // Binary search by start; the index returned is where `tick`
        // would be inserted, so the *preceding* segment is the
        // candidate.
        let idx = self
            .segments
            .binary_search_by(|s| {
                if s.range.start <= tick {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            })
            .err()?;
        if idx == 0 {
            return None;
        }
        let s = &self.segments[idx - 1];
        if s.range.contains(tick) {
            Some(s)
        } else {
            None
        }
    }

    /// Push a new segment, preserving the partition invariant.
    ///
    /// # Errors
    ///
    /// Returns [`TimelineError::Overlap`] if `seg` overlaps an existing
    /// segment, [`TimelineError::Empty`] if `seg` has zero length.
    pub fn push(&mut self, seg: TimelineSegment) -> Result<(), TimelineError> {
        if seg.range.length() <= 0 {
            return Err(TimelineError::Empty {
                at: seg.range.start,
            });
        }
        for existing in &self.segments {
            if existing.range.overlaps(seg.range) {
                return Err(TimelineError::Overlap {
                    a_start: existing.range.start,
                    a_end: existing.range.end,
                    b_start: seg.range.start,
                    b_end: seg.range.end,
                });
            }
        }
        // Maintain sort.
        let idx = self
            .segments
            .partition_point(|s| s.range.start < seg.range.start);
        self.segments.insert(idx, seg);
        Ok(())
    }

    /// Shift every segment's range by `delta` ticks.
    #[must_use]
    pub fn shift(&self, delta: Ticks) -> Self {
        let segments = self
            .segments
            .iter()
            .map(|s| TimelineSegment {
                range: TickRange::new(s.range.start + delta, s.range.end + delta),
                ..s.clone()
            })
            .collect();
        Self { segments }
    }

    /// Clip every segment to `window`. Segments with empty intersection
    /// are dropped.
    #[must_use]
    pub fn restrict(&self, window: TickRange) -> Self {
        let segments = self
            .segments
            .iter()
            .filter_map(|s| {
                s.range.intersect(window).map(|r| TimelineSegment {
                    range: r,
                    meter: s.meter,
                    cycle: s.cycle.clone(),
                    bpm: s.bpm,
                })
            })
            .collect();
        Self { segments }
    }

    /// Left-biased disjoint composition: `self ⊕ other`. The right
    /// argument's segments must not overlap any segment in `self`.
    ///
    /// # Errors
    ///
    /// Returns [`TimelineError::Overlap`] on any cross-argument overlap.
    pub fn compose(&self, other: &Self) -> Result<Self, TimelineError> {
        let mut out = self.clone();
        for s in &other.segments {
            out.push(s.clone())?;
        }
        Ok(out)
    }

    /// Total tick span covered by the union of segments (sum of
    /// individual lengths since segments are disjoint).
    #[must_use]
    pub fn covered_ticks(&self) -> Ticks {
        self.segments.iter().map(|s| s.range.length()).sum()
    }

    /// Number of segments.
    #[must_use]
    pub fn len(&self) -> usize {
        self.segments.len()
    }

    /// Whether the timeline has no segments.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

impl RhythmicContext for TimelineMeter {
    fn name(&self) -> &'static str {
        "timeline_meter"
    }

    fn strong_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
        self.positions_by_strength(start_tick, end_tick, true)
    }

    fn weak_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
        self.positions_by_strength(start_tick, end_tick, false)
    }

    fn metric_weight(&self, tick: Ticks) -> f64 {
        let Some(segment) = self.at(tick) else {
            return 0.0;
        };
        let default_cycle;
        let cycle = if let Some(cycle) = segment.cycle.as_ref() {
            cycle
        } else {
            default_cycle = segment.meter.to_cycle();
            &default_cycle
        };
        let relative = tick - segment.range.start;
        let pulse_remainder = relative.rem_euclid(cycle.pulse_ticks());
        if pulse_remainder != 0 {
            return if pulse_remainder * 2 == cycle.pulse_ticks() {
                0.375
            } else {
                0.25
            };
        }
        let phase = cycle.phase_of(relative);
        if phase == cycle.anchor() {
            return 1.0;
        }

        let mut group_start = 0_u32;
        for (group, label) in cycle.groups().iter().zip(cycle.group_labels()) {
            if phase == group_start {
                return match label {
                    crate::cycle::StrokeClass::Anchor => 1.0,
                    crate::cycle::StrokeClass::Stressed => 0.875,
                    crate::cycle::StrokeClass::Khali => 0.625,
                    crate::cycle::StrokeClass::Unstressed | crate::cycle::StrokeClass::Open(_) => {
                        0.75
                    }
                };
            }
            group_start += *group;
        }
        0.5
    }
}

impl TimelineMeter {
    fn positions_by_strength(
        &self,
        start_tick: Ticks,
        end_tick: Ticks,
        strong: bool,
    ) -> Vec<Ticks> {
        if start_tick >= end_tick {
            return Vec::new();
        }
        let mut positions = Vec::new();
        for segment in &self.segments {
            let start = start_tick.max(segment.range.start);
            let end = end_tick.min(segment.range.end);
            if start >= end {
                continue;
            }
            let default_cycle;
            let cycle = if let Some(cycle) = segment.cycle.as_ref() {
                cycle
            } else {
                default_cycle = segment.meter.to_cycle();
                &default_cycle
            };
            let pulse = cycle.pulse_ticks();
            let relative_start = start - segment.range.start;
            let mut pulse_offset = relative_start.div_euclid(pulse) * pulse;
            if pulse_offset < relative_start {
                pulse_offset += pulse;
            }
            let mut tick = segment.range.start + pulse_offset;
            while tick < end {
                let is_strong = self.metric_weight(tick) > 0.75;
                if is_strong == strong {
                    positions.push(tick);
                }
                tick += pulse;
            }
        }
        positions
    }
}

#[cfg(test)]
mod rhythmic_context_tests {
    use super::*;
    use crate::context::RhythmicContext;
    use crate::cycle::StrokeClass;
    use crate::ticks::{BAR, EIGHTH, QUARTER};

    #[test]
    fn standard_timeline_weights_downbeat_above_other_positions() {
        let timeline = TimelineMeter::from_segments([TimelineSegment::new(
            TickRange::new(0, BAR),
            Meter::standard(),
            120.0,
        )])
        .unwrap();

        assert!((timeline.metric_weight(0) - 1.0).abs() < f64::EPSILON);
        assert!(timeline.metric_weight(0) > timeline.metric_weight(QUARTER));
        assert!(timeline.metric_weight(QUARTER) > timeline.metric_weight(EIGHTH));
        assert!(timeline.metric_weight(EIGHTH) > timeline.metric_weight(1));
        assert_eq!(timeline.strong_positions(0, BAR), vec![0]);
        assert_eq!(
            timeline.weak_positions(0, BAR),
            vec![QUARTER, 2 * QUARTER, 3 * QUARTER]
        );
    }

    #[test]
    fn grouped_cycle_exposes_inner_pulses_as_weak_positions() {
        let cycle = CycleForm::new(
            EIGHTH,
            vec![2, 2, 3],
            0,
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Unstressed,
            ],
        )
        .unwrap();
        let length = cycle.cycle_ticks();
        let timeline = TimelineMeter::from_segments([TimelineSegment::new(
            TickRange::new(0, length),
            Meter::new(7, 8),
            120.0,
        )
        .with_cycle(cycle)])
        .unwrap();

        assert_eq!(timeline.strong_positions(0, length), vec![0, 2 * EIGHTH]);
        assert_eq!(
            timeline.weak_positions(0, length),
            vec![EIGHTH, 3 * EIGHTH, 4 * EIGHTH, 5 * EIGHTH, 6 * EIGHTH]
        );
    }

    #[test]
    fn context_respects_segment_origins_and_gaps() {
        let timeline = TimelineMeter::from_segments([TimelineSegment::new(
            TickRange::new(2 * BAR, 3 * BAR),
            Meter::standard(),
            90.0,
        )])
        .unwrap();

        assert!(timeline.metric_weight(BAR).abs() < f64::EPSILON);
        assert!((timeline.metric_weight(2 * BAR) - 1.0).abs() < f64::EPSILON);
        assert_eq!(timeline.strong_positions(0, 3 * BAR), vec![2 * BAR]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::{BAR, QUARTER};

    fn seg(s: Ticks, e: Ticks, num: u32, den: u32, bpm: Bpm) -> TimelineSegment {
        TimelineSegment::new(TickRange::new(s, e), Meter::new(num, den), bpm)
    }

    #[test]
    fn tick_range_overlap_respects_half_open_convention() {
        let a = TickRange::new(0, 100);
        let b = TickRange::new(100, 200);
        let c = TickRange::new(50, 150);
        assert!(!a.overlaps(b), "touching ranges are disjoint");
        assert!(a.overlaps(c));
        assert!(b.overlaps(c));
    }

    #[test]
    fn intersect_handles_disjoint_and_nested() {
        let a = TickRange::new(0, 100);
        assert_eq!(a.intersect(TickRange::new(200, 300)), None);
        assert_eq!(
            a.intersect(TickRange::new(50, 150)),
            Some(TickRange::new(50, 100))
        );
        assert_eq!(
            a.intersect(TickRange::new(25, 75)),
            Some(TickRange::new(25, 75))
        );
    }

    #[test]
    fn from_segments_rejects_overlap() {
        let s1 = seg(0, BAR, 4, 4, 120.0);
        let s2 = seg(BAR / 2, 2 * BAR, 6, 8, 96.0);
        let result = TimelineMeter::from_segments([s1, s2]);
        assert!(matches!(result, Err(TimelineError::Overlap { .. })));
    }

    #[test]
    fn from_segments_rejects_empty() {
        let s = TimelineSegment::new(TickRange::new(100, 100), Meter::standard(), 120.0);
        let result = TimelineMeter::from_segments([s]);
        assert!(matches!(result, Err(TimelineError::Empty { at: 100 })));
    }

    #[test]
    fn from_segments_sorts_by_start_tick() {
        let s_late = seg(2 * BAR, 3 * BAR, 4, 4, 120.0);
        let s_early = seg(0, BAR, 4, 4, 120.0);
        let t = TimelineMeter::from_segments([s_late, s_early]).unwrap();
        assert_eq!(t.segments()[0].range.start, 0);
        assert_eq!(t.segments()[1].range.start, 2 * BAR);
    }

    #[test]
    fn at_returns_active_segment_or_none() {
        let t = TimelineMeter::from_segments([
            seg(0, BAR, 4, 4, 120.0),
            seg(BAR, 2 * BAR, 6, 8, 132.0),
            seg(3 * BAR, 4 * BAR, 4, 4, 96.0),
        ])
        .unwrap();
        assert_eq!(t.at(0).map(|s| s.bpm), Some(120.0));
        assert_eq!(t.at(BAR - 1).map(|s| s.bpm), Some(120.0));
        assert_eq!(t.at(BAR).map(|s| s.bpm), Some(132.0));
        assert_eq!(t.at(2 * BAR - 1).map(|s| s.bpm), Some(132.0));
        // Gap between 2*BAR and 3*BAR: no segment.
        assert!(t.at(2 * BAR).is_none());
        assert!(t.at(3 * BAR - 1).is_none());
        // Beyond last segment.
        assert!(t.at(5 * BAR).is_none());
    }

    #[test]
    fn segment_cycle_payload_widens_meter_without_changing_timeline_algebra() {
        use crate::cycle::{CycleForm, StrokeClass};
        use crate::ticks::EIGHTH;

        let cycle = CycleForm::new(
            EIGHTH,
            vec![2, 2, 3],
            0,
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Stressed,
            ],
        )
        .unwrap();
        let segment = TimelineSegment::new(
            TickRange::new(0, cycle.cycle_ticks()),
            Meter::new(7, 8),
            120.0,
        )
        .with_cycle(cycle);
        assert_eq!(segment.cycle_ticks(), 7 * EIGHTH);
        let timeline = TimelineMeter::from_segments([segment]).unwrap();
        assert_eq!(timeline.at(0).unwrap().cycle_ticks(), 7 * EIGHTH);
    }

    #[test]
    fn serialized_segment_requires_explicit_cycle_semantics() {
        let segment = TimelineSegment::new(TickRange::new(0, BAR), Meter::standard(), 120.0);
        let mut value = serde_json::to_value(segment).unwrap();
        value.as_object_mut().unwrap().remove("cycle");
        let error = serde_json::from_value::<TimelineSegment>(value).unwrap_err();
        assert!(
            error.to_string().contains("missing field `cycle`"),
            "{error}"
        );
    }

    #[test]
    fn push_rejects_overlap() {
        let mut t = TimelineMeter::from_segments([seg(0, BAR, 4, 4, 120.0)]).unwrap();
        let result = t.push(seg(BAR / 2, 2 * BAR, 6, 8, 96.0));
        assert!(matches!(result, Err(TimelineError::Overlap { .. })));
    }

    #[test]
    fn shift_translates_every_segment() {
        let t = TimelineMeter::from_segments([seg(0, BAR, 4, 4, 120.0)]).unwrap();
        let shifted = t.shift(QUARTER);
        assert_eq!(shifted.segments()[0].range.start, QUARTER);
        assert_eq!(shifted.segments()[0].range.end, BAR + QUARTER);
    }

    #[test]
    fn restrict_clips_segments_and_drops_disjoint() {
        let t = TimelineMeter::from_segments([
            seg(0, BAR, 4, 4, 120.0),
            seg(2 * BAR, 3 * BAR, 6, 8, 132.0),
        ])
        .unwrap();
        let window = TickRange::new(QUARTER, BAR + QUARTER);
        let clipped = t.restrict(window);
        // Only first segment intersects; clipped to [QUARTER, BAR).
        assert_eq!(clipped.len(), 1);
        assert_eq!(clipped.segments()[0].range, TickRange::new(QUARTER, BAR));
    }

    #[test]
    fn compose_is_associative_for_disjoint_arguments() {
        let a = TimelineMeter::from_segments([seg(0, BAR, 4, 4, 120.0)]).unwrap();
        let b = TimelineMeter::from_segments([seg(BAR, 2 * BAR, 6, 8, 132.0)]).unwrap();
        let c = TimelineMeter::from_segments([seg(2 * BAR, 3 * BAR, 4, 4, 96.0)]).unwrap();
        let ab_then_c = a.compose(&b).unwrap().compose(&c).unwrap();
        let a_then_bc = a.compose(&b.compose(&c).unwrap()).unwrap();
        assert_eq!(ab_then_c, a_then_bc);
    }

    #[test]
    fn compose_fails_on_overlap() {
        let a = TimelineMeter::from_segments([seg(0, 2 * BAR, 4, 4, 120.0)]).unwrap();
        let b = TimelineMeter::from_segments([seg(BAR, 3 * BAR, 6, 8, 96.0)]).unwrap();
        assert!(matches!(a.compose(&b), Err(TimelineError::Overlap { .. })));
    }

    #[test]
    fn covered_ticks_sums_segment_lengths() {
        let t = TimelineMeter::from_segments([
            seg(0, BAR, 4, 4, 120.0),
            seg(2 * BAR, 3 * BAR, 6, 8, 132.0),
        ])
        .unwrap();
        assert_eq!(t.covered_ticks(), 2 * BAR);
    }
}
