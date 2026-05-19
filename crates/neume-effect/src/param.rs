//! Time-range-keyed `param` Effect: piecewise-constant automation
//! over `Tick` ranges.
//!
//! Where the prior `param` Effect carried a single evaluator
//! (constant for the whole piece), this module generalises it to a
//! list of [`ParamSegment`]s, each pinning a value on a tick range.
//! Outside any segment the parameter holds its most recent value
//! (Ableton / Logic mid-piece-automation semantics): the function
//! is a piecewise-constant total function `Tick → f64` parameterised
//! by an `ambient` default for the empty-segments case.
//!
//! ## Algebra
//!
//! [`ParamAutomation`] is a finite list of [`ParamSegment`]s whose
//! `range` fields are pairwise disjoint. Operations:
//!
//! * [`ParamAutomation::at`] — point query, total function
//!   `Tick → f64` returning the segment's value when one covers
//!   the tick, the most-recently-active segment's value when not
//!   (hold-last semantics), or the ambient default if no segment
//!   has yet fired.
//! * [`ParamAutomation::push`] — extend with a non-overlapping
//!   segment.
//! * [`ParamAutomation::shift`] — translate every segment by a
//!   tick offset.
//! * [`ParamAutomation::restrict`] — intersect every segment with
//!   a window, dropping empties.
//! * [`ParamAutomation::compose`] — left-biased disjoint union;
//!   the right argument's segments must not overlap any segment in
//!   the left. Forms a partial monoid (identity = empty,
//!   associative on disjoint arguments).
//!
//! ## Theory
//!
//! [`param_theory`] declares the panproto-gat Theory with one sort
//! `Param` and the monoid operations on it. Same algebraic shape as
//! the existing TimelineMeter theory; the difference is the value
//! domain (here `f64`, there `(Meter, BPM)`).

use panproto_gat::{Equation, Operation, Sort, SortExpr, Term, Theory};

/// Local alias for `neume_core::ticks::Ticks`. Mirrored to keep
/// `neume-effect` independent of `neume-core` at the dep-graph
/// level — every concrete tick type in the workspace is `i64`.
pub type Ticks = i64;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use thiserror::Error;

/// A half-open tick range `[start, end)`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TickRange {
    /// Inclusive start tick.
    pub start: Ticks,
    /// Exclusive end tick.
    pub end: Ticks,
}

impl TickRange {
    /// Construct a range, normalising swapped endpoints.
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
    /// Length of the range in ticks.
    #[must_use]
    pub const fn length(self) -> Ticks {
        self.end - self.start
    }
    /// Half-open containment: `start <= tick < end`.
    #[must_use]
    pub const fn contains(self, tick: Ticks) -> bool {
        self.start <= tick && tick < self.end
    }
    /// Whether two ranges share any tick. Touching ranges
    /// (`a.end == b.start`) do *not* overlap.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
    /// Intersection; `None` if disjoint.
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

/// One labelled segment: a tick range with an attached `f64` value.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamSegment {
    /// Tick range the segment covers.
    pub range: TickRange,
    /// Value the parameter holds during the segment.
    pub value: f64,
}

impl ParamSegment {
    /// Construct a segment.
    #[must_use]
    pub const fn new(range: TickRange, value: f64) -> Self {
        Self { range, value }
    }
}

/// Errors raised by `ParamAutomation` operations.
#[derive(Debug, Error, PartialEq)]
pub enum ParamError {
    /// Two segments overlap.
    #[error("param segments overlap: [{a_start}..{a_end}) and [{b_start}..{b_end})")]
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
    /// A segment has zero or negative length.
    #[error("empty param segment at tick {at}")]
    Empty {
        /// Offending tick.
        at: Ticks,
    },
}

/// Piecewise-constant parameter automation over `Tick`.
///
/// Invariant: `segments` is sorted by `range.start` and every pair
/// of segments is range-disjoint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParamAutomation {
    segments: Vec<ParamSegment>,
    /// Default value returned by `at(tick)` when no preceding segment
    /// has fired (the value before time begins). Defaults to 0.0.
    ambient: f64,
}

impl ParamAutomation {
    /// Empty automation with default ambient = 0.0.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            segments: Vec::new(),
            ambient: 0.0,
        }
    }

    /// Set the ambient default value (returned by `at` before the
    /// first segment fires).
    #[must_use]
    pub fn with_ambient(mut self, ambient: f64) -> Self {
        self.ambient = ambient;
        self
    }

    /// Read-only ambient default.
    #[must_use]
    pub const fn ambient(&self) -> f64 {
        self.ambient
    }

    /// Construct a `ParamAutomation` from a sorted `(tick, value)`
    /// sample sequence: each consecutive pair `(t_i, v_i), (t_{i+1},
    /// v_{i+1})` becomes one segment `[t_i, t_{i+1}) ↦ v_i`. The last
    /// sample becomes a segment `[t_last, end_tick) ↦ v_last`.
    ///
    /// This is the canonical lift from the time-keyed numeric
    /// streams produced by `tidal_controls::parse_control_pattern`,
    /// `random_walk`, and similar generators. The resulting
    /// automation satisfies:
    ///
    /// * **Sample preservation**: `auto.at(t_i) == v_i` for every
    ///   sample in the input, provided ticks are strictly
    ///   increasing and `0 ≤ t_i < end_tick`.
    /// * **Hold-last semantics**: between samples, the automation
    ///   holds the most-recent sample's value (Ableton-style).
    /// * **Empty input** maps to `ParamAutomation::empty()`.
    ///
    /// Witnessed by `from_samples_preserves_values_at_sample_ticks`.
    ///
    /// # Errors
    ///
    /// * [`ParamError::Overlap`] if the input contains duplicate
    ///   ticks (the resulting segments would overlap).
    /// * [`ParamError::Empty`] if `end_tick <= last_sample_tick`
    ///   (the final segment would have non-positive length).
    pub fn from_samples(
        samples: &[(Ticks, f64)],
        end_tick: Ticks,
    ) -> Result<Self, ParamError> {
        if samples.is_empty() {
            return Ok(Self::empty());
        }
        // Sort defensively in case the caller passes unsorted samples.
        let mut sorted: Vec<(Ticks, f64)> = samples.to_vec();
        sorted.sort_by_key(|(t, _)| *t);
        let mut segments: Vec<ParamSegment> = Vec::with_capacity(sorted.len());
        for win in sorted.windows(2) {
            let (t0, v0) = win[0];
            let (t1, _) = win[1];
            if t1 == t0 {
                return Err(ParamError::Overlap {
                    a_start: t0,
                    a_end: t1,
                    b_start: t0,
                    b_end: t1,
                });
            }
            segments.push(ParamSegment::new(TickRange::new(t0, t1), v0));
        }
        // Final sample: extend to end_tick.
        let (last_t, last_v) = *sorted.last().unwrap();
        if end_tick <= last_t {
            return Err(ParamError::Empty { at: last_t });
        }
        segments.push(ParamSegment::new(TickRange::new(last_t, end_tick), last_v));
        Ok(Self {
            segments,
            ambient: 0.0,
        })
    }

    /// Build from an iterable of segments, validating the partition
    /// invariant.
    ///
    /// # Errors
    ///
    /// [`ParamError::Overlap`] / [`ParamError::Empty`].
    pub fn from_segments<I>(segments: I) -> Result<Self, ParamError>
    where
        I: IntoIterator<Item = ParamSegment>,
    {
        let mut sorted: Vec<ParamSegment> = segments.into_iter().collect();
        for s in &sorted {
            if s.range.length() <= 0 {
                return Err(ParamError::Empty {
                    at: s.range.start,
                });
            }
        }
        sorted.sort_by(|a, b| a.range.start.cmp(&b.range.start));
        for win in sorted.windows(2) {
            if win[0].range.overlaps(win[1].range) {
                return Err(ParamError::Overlap {
                    a_start: win[0].range.start,
                    a_end: win[0].range.end,
                    b_start: win[1].range.start,
                    b_end: win[1].range.end,
                });
            }
        }
        Ok(Self {
            segments: sorted,
            ambient: 0.0,
        })
    }

    /// Read-only view of the segments, in tick order.
    #[must_use]
    pub fn segments(&self) -> &[ParamSegment] {
        &self.segments
    }

    /// Point query with hold-last-value semantics.
    ///
    /// * If a segment covers `tick`, return its value.
    /// * Otherwise, return the most-recently-fired segment's value
    ///   (the segment whose `range.end <= tick` is largest).
    /// * If no segment has yet fired (tick precedes every segment),
    ///   return the ambient default.
    #[must_use]
    pub fn at(&self, tick: Ticks) -> f64 {
        if self.segments.is_empty() {
            return self.ambient;
        }
        // Binary search: insertion point gives us the next segment
        // *strictly after* `tick`.
        let idx = self
            .segments
            .binary_search_by(|s| {
                if s.range.start <= tick {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            })
            .err()
            .unwrap_or(self.segments.len());
        if idx == 0 {
            return self.ambient;
        }
        let prev = &self.segments[idx - 1];
        // Inside the previous segment: its value. Past its end: hold.
        prev.value
    }

    /// Push a new segment, preserving the partition invariant.
    ///
    /// # Errors
    ///
    /// [`ParamError::Overlap`] / [`ParamError::Empty`].
    pub fn push(&mut self, seg: ParamSegment) -> Result<(), ParamError> {
        if seg.range.length() <= 0 {
            return Err(ParamError::Empty {
                at: seg.range.start,
            });
        }
        for existing in &self.segments {
            if existing.range.overlaps(seg.range) {
                return Err(ParamError::Overlap {
                    a_start: existing.range.start,
                    a_end: existing.range.end,
                    b_start: seg.range.start,
                    b_end: seg.range.end,
                });
            }
        }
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
            .map(|s| ParamSegment {
                range: TickRange::new(s.range.start + delta, s.range.end + delta),
                value: s.value,
            })
            .collect();
        Self {
            segments,
            ambient: self.ambient,
        }
    }

    /// Clip every segment to `window`. Segments with empty
    /// intersection are dropped.
    #[must_use]
    pub fn restrict(&self, window: TickRange) -> Self {
        let segments = self
            .segments
            .iter()
            .filter_map(|s| {
                s.range.intersect(window).map(|r| ParamSegment {
                    range: r,
                    value: s.value,
                })
            })
            .collect();
        Self {
            segments,
            ambient: self.ambient,
        }
    }

    /// Left-biased disjoint composition: `self ⊕ other`. The right
    /// argument's segments must not overlap any segment in `self`.
    ///
    /// # Errors
    ///
    /// [`ParamError::Overlap`] on any cross-argument overlap.
    pub fn compose(&self, other: &Self) -> Result<Self, ParamError> {
        let mut out = self.clone();
        for s in &other.segments {
            out.push(*s)?;
        }
        Ok(out)
    }

    /// Total tick coverage (sum of individual segment lengths since
    /// segments are disjoint).
    #[must_use]
    pub fn covered_ticks(&self) -> Ticks {
        self.segments.iter().map(|s| s.range.length()).sum()
    }

    /// Number of segments.
    #[must_use]
    pub fn len(&self) -> usize {
        self.segments.len()
    }

    /// Whether the automation has no segments.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

// ────────────────────────────────────────────────────────────────────
// panproto-schema Schema
// ────────────────────────────────────────────────────────────────────

/// The canonical `neume_effect` Protocol shared by every Schema in
/// this module.
#[must_use]
pub fn neume_effect_protocol() -> panproto_schema::Protocol {
    panproto_schema::Protocol {
        name: "neume_effect".into(),
        schema_theory: "ThNeumeEffect".into(),
        instance_theory: "ThNeumeEffectInstance".into(),
        ..panproto_schema::Protocol::default()
    }
}

/// `TickRange` Schema: half-open `[start, end)` tick interval.
///
/// # Errors
///
/// Returns [`panproto_schema::SchemaError`] if any vertex or edge
/// fails the builder's validation (should not happen).
pub fn tick_range_schema() -> Result<panproto_schema::Schema, panproto_schema::SchemaError> {
    let proto = neume_effect_protocol();
    panproto_schema::SchemaBuilder::new(&proto)
        .vertex("tick_range", "record", None)?
        .vertex("tick_range.start", "primitive", None)?
        .vertex("tick_range.end", "primitive", None)?
        .edge("tick_range", "tick_range.start", "prop", Some("start"))?
        .edge("tick_range", "tick_range.end", "prop", Some("end"))?
        .build()
}

/// `ParamSegment` Schema: one labelled segment of a parameter
/// automation.
///
/// # Errors
///
/// As [`tick_range_schema`].
pub fn param_segment_schema() -> Result<panproto_schema::Schema, panproto_schema::SchemaError> {
    let proto = neume_effect_protocol();
    panproto_schema::SchemaBuilder::new(&proto)
        .vertex("param_segment", "record", None)?
        .vertex("param_segment.range", "primitive", None)?
        .vertex("param_segment.value", "primitive", None)?
        .vertex("tick_range", "record", None)?
        .edge(
            "param_segment",
            "param_segment.range",
            "prop",
            Some("range"),
        )?
        .edge(
            "param_segment.range",
            "tick_range",
            "type",
            Some("range_type"),
        )?
        .edge(
            "param_segment",
            "param_segment.value",
            "prop",
            Some("value"),
        )?
        .build()
}

/// `ParamAutomation` Schema: list of segments + ambient default.
///
/// # Errors
///
/// As [`tick_range_schema`].
pub fn param_automation_schema() -> Result<panproto_schema::Schema, panproto_schema::SchemaError> {
    let proto = neume_effect_protocol();
    panproto_schema::SchemaBuilder::new(&proto)
        .vertex("param_automation", "record", None)?
        .vertex("param_automation.segments", "primitive", None)?
        .vertex("param_automation.ambient", "primitive", None)?
        .vertex("param_segment", "record", None)?
        .edge(
            "param_automation",
            "param_automation.segments",
            "prop",
            Some("segments"),
        )?
        .edge(
            "param_automation.segments",
            "param_segment",
            "type",
            Some("element_type"),
        )?
        .edge(
            "param_automation",
            "param_automation.ambient",
            "prop",
            Some("ambient"),
        )?
        .build()
}

// ────────────────────────────────────────────────────────────────────
// panproto-gat Theory
// ────────────────────────────────────────────────────────────────────

/// Sort name for the parameter-automation carrier.
pub const PARAM_SORT: &str = "Param";
/// Operation name for the empty automation (identity).
pub const EMPTY_OP: &str = "empty";
/// Operation name for the disjoint compose (monoid binary).
pub const COMPOSE_OP: &str = "compose";

/// Build the canonical Param-automation Theory.
///
/// Sorts: `Param`.
/// Operations: `empty : Param`, `compose : (Param, Param) -> Param`.
/// Equations: monoid laws (left identity, right identity,
/// associativity). The disjoint-segment partial-monoid restriction is
/// enforced on the model side, not as a Theory equation.
#[must_use]
pub fn param_theory() -> Theory {
    let param = SortExpr::app(PARAM_SORT, Vec::new());
    let sorts = vec![Sort::simple(PARAM_SORT)];
    let ops = vec![
        Operation::nullary(EMPTY_OP, param.clone()),
        Operation::new(
            COMPOSE_OP,
            vec![
                ("a".into(), param.clone()),
                ("b".into(), param.clone()),
            ],
            param.clone(),
        ),
    ];

    let empty = || Term::app(EMPTY_OP, vec![]);
    let cmp = |a: Term, b: Term| Term::app(COMPOSE_OP, vec![a, b]);
    let x = || Term::var("x");
    let y = || Term::var("y");
    let z = || Term::var("z");

    let eqs = vec![
        Equation::new("left_identity", cmp(empty(), x()), x()),
        Equation::new("right_identity", cmp(x(), empty()), x()),
        Equation::new(
            "associativity",
            cmp(cmp(x(), y()), z()),
            cmp(x(), cmp(y(), z())),
        ),
    ];

    Theory::new("ParamAutomation", sorts, ops, eqs)
}

#[cfg(test)]
mod tests {
    use super::*;
    const QUARTER: Ticks = 480;
    const BAR: Ticks = QUARTER * 4;

    fn seg(s: Ticks, e: Ticks, v: f64) -> ParamSegment {
        ParamSegment::new(TickRange::new(s, e), v)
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
    }

    #[test]
    fn from_segments_rejects_overlap() {
        let r = ParamAutomation::from_segments([seg(0, BAR, 0.5), seg(BAR / 2, BAR + 100, 1.0)]);
        assert!(matches!(r, Err(ParamError::Overlap { .. })));
    }

    #[test]
    fn from_segments_rejects_empty() {
        let r = ParamAutomation::from_segments([seg(100, 100, 0.5)]);
        assert!(matches!(r, Err(ParamError::Empty { at: 100 })));
    }

    #[test]
    fn from_segments_sorts_by_start_tick() {
        let late = seg(2 * BAR, 3 * BAR, 1.0);
        let early = seg(0, BAR, 0.0);
        let auto = ParamAutomation::from_segments([late, early]).unwrap();
        assert_eq!(auto.segments()[0].range.start, 0);
        assert_eq!(auto.segments()[1].range.start, 2 * BAR);
    }

    #[test]
    fn at_returns_ambient_before_first_segment() {
        let auto = ParamAutomation::from_segments([seg(BAR, 2 * BAR, 0.7)])
            .unwrap()
            .with_ambient(0.1);
        assert_eq!(auto.at(0), 0.1);
        assert_eq!(auto.at(BAR - 1), 0.1);
    }

    #[test]
    fn at_returns_segment_value_inside() {
        let auto = ParamAutomation::from_segments([seg(BAR, 2 * BAR, 0.7)]).unwrap();
        assert_eq!(auto.at(BAR), 0.7);
        assert_eq!(auto.at(BAR + QUARTER), 0.7);
        assert_eq!(auto.at(2 * BAR - 1), 0.7);
    }

    #[test]
    fn at_holds_last_value_outside_segment() {
        // Ableton-style: outside any segment, hold the last value.
        let auto = ParamAutomation::from_segments([
            seg(0, BAR, 0.3),
            seg(2 * BAR, 3 * BAR, 0.9),
        ])
        .unwrap();
        // Gap [BAR, 2*BAR): hold 0.3.
        assert_eq!(auto.at(BAR), 0.3);
        assert_eq!(auto.at(BAR + QUARTER), 0.3);
        // After the last segment ends: hold 0.9.
        assert_eq!(auto.at(3 * BAR), 0.9);
        assert_eq!(auto.at(10 * BAR), 0.9);
    }

    #[test]
    fn empty_automation_returns_ambient_everywhere() {
        let auto = ParamAutomation::empty().with_ambient(0.42);
        for t in [0, 100, BAR, BAR * 1000] {
            assert_eq!(auto.at(t), 0.42);
        }
    }

    #[test]
    fn push_rejects_overlap() {
        let mut a = ParamAutomation::from_segments([seg(0, BAR, 0.5)]).unwrap();
        assert!(matches!(
            a.push(seg(BAR / 2, BAR + 100, 1.0)),
            Err(ParamError::Overlap { .. })
        ));
    }

    #[test]
    fn shift_translates_every_segment() {
        let a = ParamAutomation::from_segments([seg(0, BAR, 0.5)]).unwrap();
        let s = a.shift(QUARTER);
        assert_eq!(s.segments()[0].range.start, QUARTER);
        assert_eq!(s.segments()[0].range.end, BAR + QUARTER);
    }

    #[test]
    fn restrict_clips_segments_and_drops_disjoint() {
        let a = ParamAutomation::from_segments([
            seg(0, BAR, 0.3),
            seg(2 * BAR, 3 * BAR, 0.9),
        ])
        .unwrap();
        let win = TickRange::new(QUARTER, BAR + QUARTER);
        let c = a.restrict(win);
        assert_eq!(c.len(), 1);
        assert_eq!(c.segments()[0].range, TickRange::new(QUARTER, BAR));
    }

    #[test]
    fn compose_is_associative_on_disjoint_arguments() {
        let a = ParamAutomation::from_segments([seg(0, BAR, 0.1)]).unwrap();
        let b = ParamAutomation::from_segments([seg(BAR, 2 * BAR, 0.5)]).unwrap();
        let c = ParamAutomation::from_segments([seg(2 * BAR, 3 * BAR, 0.9)]).unwrap();
        let abc1 = a.compose(&b).unwrap().compose(&c).unwrap();
        let abc2 = a.compose(&b.compose(&c).unwrap()).unwrap();
        assert_eq!(abc1, abc2);
    }

    #[test]
    fn compose_fails_on_overlap() {
        let a = ParamAutomation::from_segments([seg(0, 2 * BAR, 0.5)]).unwrap();
        let b = ParamAutomation::from_segments([seg(BAR, 3 * BAR, 1.0)]).unwrap();
        assert!(matches!(a.compose(&b), Err(ParamError::Overlap { .. })));
    }

    #[test]
    fn covered_ticks_sums_segment_lengths() {
        let a = ParamAutomation::from_segments([
            seg(0, BAR, 0.1),
            seg(2 * BAR, 3 * BAR, 0.5),
        ])
        .unwrap();
        assert_eq!(a.covered_ticks(), 2 * BAR);
    }

    // ──────────────────────────────────────────────────────────────
    // panproto-schema Schemas
    // ──────────────────────────────────────────────────────────────

    #[test]
    fn every_param_schema_constructs() {
        tick_range_schema().expect("tick_range");
        param_segment_schema().expect("param_segment");
        param_automation_schema().expect("param_automation");
    }

    #[test]
    fn neume_effect_protocol_identifiers_are_canonical() {
        let p = neume_effect_protocol();
        assert_eq!(&*p.name, "neume_effect");
        assert_eq!(&*p.schema_theory, "ThNeumeEffect");
        assert_eq!(&*p.instance_theory, "ThNeumeEffectInstance");
    }

    #[test]
    fn param_automation_schema_includes_segments_and_ambient() {
        let schema = param_automation_schema().unwrap();
        for field in ["param_automation.segments", "param_automation.ambient"] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    id == field
                }),
                "param_automation schema missing field `{field}`"
            );
        }
    }

    // ──────────────────────────────────────────────────────────────

    #[test]
    fn param_theory_has_expected_shape() {
        let th = param_theory();
        assert_eq!(&*th.name, "ParamAutomation");
        assert!(th.has_sort(PARAM_SORT));
        assert!(th.has_op(EMPTY_OP));
        assert!(th.has_op(COMPOSE_OP));
        let names: Vec<&str> = th.eqs.iter().map(|e| e.name.as_ref()).collect();
        for ax in ["left_identity", "right_identity", "associativity"] {
            assert!(names.contains(&ax), "missing axiom: {ax}");
        }
    }

    /// Round-trip through serde so a `param` Effect payload can ship
    /// across the schedule/handler boundary.
    #[test]
    fn round_trip_through_serde_json() {
        let a = ParamAutomation::from_segments([seg(0, BAR, 0.3)])
            .unwrap()
            .with_ambient(0.1);
        let j = serde_json::to_string(&a).unwrap();
        let b: ParamAutomation = serde_json::from_str(&j).unwrap();
        assert_eq!(a, b);
    }

    // ──────────────────────────────────────────────────────────────
    // from_samples (the time-keyed numeric stream lift)
    // ──────────────────────────────────────────────────────────────

    #[test]
    fn from_samples_empty_is_empty_automation() {
        let auto = ParamAutomation::from_samples(&[], 4 * BAR).unwrap();
        assert!(auto.is_empty());
    }

    /// Canonical law: sample preservation. For every sample `(t_i,
    /// v_i)` in the input, the resulting automation returns `v_i`
    /// at tick `t_i`.
    #[test]
    fn from_samples_preserves_values_at_sample_ticks() {
        let samples = vec![
            (0, 0.1),
            (BAR / 4, 0.5),
            (BAR / 2, 0.9),
            (3 * BAR / 4, 0.3),
        ];
        let auto = ParamAutomation::from_samples(&samples, BAR).unwrap();
        for (t, v) in &samples {
            assert!(
                (auto.at(*t) - *v).abs() < 1e-12,
                "sample at {t} = {v}; got {}",
                auto.at(*t)
            );
        }
    }

    #[test]
    fn from_samples_holds_last_value_between_samples() {
        let samples = vec![(0, 0.1), (BAR / 2, 0.9)];
        let auto = ParamAutomation::from_samples(&samples, BAR).unwrap();
        // Between samples: hold 0.1 from [0, BAR/2), then 0.9 from
        // [BAR/2, BAR).
        assert_eq!(auto.at(BAR / 4), 0.1);
        assert_eq!(auto.at(3 * BAR / 4), 0.9);
    }

    #[test]
    fn from_samples_final_segment_runs_to_end_tick() {
        let samples = vec![(0, 0.5)];
        let auto = ParamAutomation::from_samples(&samples, BAR).unwrap();
        // Single sample yields a single segment [0, BAR).
        assert_eq!(auto.segments().len(), 1);
        assert_eq!(auto.segments()[0].range.end, BAR);
    }

    #[test]
    fn from_samples_rejects_duplicate_ticks() {
        let samples = vec![(0, 0.1), (BAR / 4, 0.5), (BAR / 4, 0.9)];
        let result = ParamAutomation::from_samples(&samples, BAR);
        assert!(matches!(result, Err(ParamError::Overlap { .. })));
    }

    #[test]
    fn from_samples_rejects_end_tick_at_or_before_last_sample() {
        let samples = vec![(0, 0.1), (BAR / 4, 0.5)];
        let result = ParamAutomation::from_samples(&samples, BAR / 4);
        assert!(matches!(result, Err(ParamError::Empty { .. })));
    }

    #[test]
    fn from_samples_sorts_unsorted_input() {
        let samples = vec![(BAR / 2, 0.9), (0, 0.1), (BAR / 4, 0.5)];
        let auto = ParamAutomation::from_samples(&samples, BAR).unwrap();
        // Sorted internally: segments are [0, BAR/4) | [BAR/4, BAR/2) | [BAR/2, BAR).
        assert_eq!(auto.segments()[0].range.start, 0);
        assert_eq!(auto.segments()[1].range.start, BAR / 4);
        assert_eq!(auto.segments()[2].range.start, BAR / 2);
    }

    /// Integration with the canonical `at` semantics: every tick in
    /// the bar maps to a well-defined value, monotone in the sample
    /// sequence's hold-last interpretation.
    #[test]
    fn from_samples_at_total_over_bar_tick_grid() {
        let samples = vec![(0, 0.2), (BAR / 4, 0.6), (BAR / 2, 1.0)];
        let auto = ParamAutomation::from_samples(&samples, BAR).unwrap();
        // Walk the bar at QUARTER/8 resolution and verify every
        // value lies in {0.2, 0.6, 1.0}.
        for t in (0..BAR).step_by((QUARTER / 8) as usize) {
            let v = auto.at(t);
            assert!(
                [0.2, 0.6, 1.0].iter().any(|x| (v - x).abs() < 1e-12),
                "at tick {t} = {v}, not in sample set"
            );
        }
    }

    // ──────────────────────────────────────────────────────────────

    /// At-query is monotonically determined by segment list — no
    /// random observation. Two `ParamAutomation`s built from the same
    /// inputs give identical at-curves.
    #[test]
    fn at_is_deterministic_for_identical_inputs() {
        let a = ParamAutomation::from_segments([
            seg(0, BAR, 0.1),
            seg(2 * BAR, 3 * BAR, 0.5),
        ])
        .unwrap();
        let b = ParamAutomation::from_segments([
            seg(0, BAR, 0.1),
            seg(2 * BAR, 3 * BAR, 0.5),
        ])
        .unwrap();
        for t in [0, BAR / 2, BAR, 3 * BAR / 2, 2 * BAR, 5 * BAR] {
            assert_eq!(a.at(t), b.at(t));
        }
    }
}
