//! Random-access span-query patterns.
//!
//! A [`QueryPattern`] denotes a function from a half-open tick span to the
//! events beginning in that span. Unlike [`crate::TimePattern::Stream`], the
//! query carries no cursor state: any span can be evaluated directly, which
//! makes transport seeks exact and makes cyclic transformations composable
//! without first materialising an infinite event list.

use std::fmt;
use std::sync::Arc;

use crate::event::{Event, MidiEvent};
use crate::pattern::Pattern;
use crate::ticks::{Ticks, gcd};
use crate::time_pattern::{StreamStep, TimePattern};
use crate::timeline::TickRange;

/// A clonable, thread-safe span query.
pub type SpanQuery<E> = Arc<dyn Fn(TickRange) -> Vec<E> + Send + Sync>;

/// A random-access event pattern with an optional cyclic period.
///
/// The type itself is not restricted to [`Event`] so a
/// `QueryPattern<QueryPattern<E>>` can represent the pattern-of-pattern
/// carrier used by the three join operations. All constructors and
/// combinators that inspect event timing are available only when `E: Event`.
pub struct QueryPattern<E> {
    query: SpanQuery<E>,
    period: Option<Ticks>,
}

impl<E> Clone for QueryPattern<E> {
    fn clone(&self) -> Self {
        Self {
            query: Arc::clone(&self.query),
            period: self.period,
        }
    }
}

impl<E> fmt::Debug for QueryPattern<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryPattern")
            .field("query", &"<closure>")
            .field("period", &self.period)
            .finish()
    }
}

impl<E> QueryPattern<E> {
    /// Construct directly from a span-query denotation.
    ///
    /// Non-positive periods are normalised to `None`.
    pub fn from_query<F>(query: F, period: Option<Ticks>) -> Self
    where
        F: Fn(TickRange) -> Vec<E> + Send + Sync + 'static,
    {
        Self {
            query: Arc::new(query),
            period: positive_period(period),
        }
    }

    /// The declared cycle length, or `None` for an aperiodic query.
    #[must_use]
    pub const fn period(&self) -> Option<Ticks> {
        self.period
    }

    /// Evaluate the underlying query without imposing event ordering.
    ///
    /// This is primarily useful for the outer carrier of a
    /// `QueryPattern<QueryPattern<E>>`; ordinary event queries should use
    /// [`QueryPattern::query`], which returns events in time order.
    #[must_use]
    pub fn query_raw(&self, span: TickRange) -> Vec<E> {
        (self.query)(span)
    }
}

impl<E: Event> QueryPattern<E> {
    /// Lift an eager pattern into a random-access query.
    ///
    /// When `period` is positive, the eager pattern repeats on that period
    /// and returned events are shifted onto the absolute time line.
    #[must_use]
    pub fn from_pattern(pattern: &Pattern<E>, period: Option<Ticks>) -> Self {
        let pattern = pattern.clone();
        let period = positive_period(period);
        Self::from_query(
            move |span| events_from_pattern(&pattern, span, period),
            period,
        )
    }

    /// The empty query.
    #[must_use]
    pub fn silence() -> Self {
        Self::from_query(|_| Vec::new(), None)
    }

    /// Repeat one event every `period` ticks.
    #[must_use]
    pub fn pure(event: E, period: Ticks) -> Self {
        Self::from_pattern(
            &Pattern::from_events(std::iter::once(event), ""),
            Some(period),
        )
    }

    /// Evaluate a span and return events sorted by their absolute start tick.
    #[must_use]
    pub fn query(&self, span: TickRange) -> Vec<E> {
        let mut events = (self.query)(span);
        events.sort_by_key(Event::start_tick);
        events
    }

    /// Apply `op` on every `n`th cycle, counting the first cycle as one.
    #[must_use]
    pub fn every<F>(self, n: u64, op: F) -> Self
    where
        F: Fn(QueryPattern<E>) -> QueryPattern<E> + Send + Sync + 'static,
    {
        let Some(period) = self.period else {
            return self;
        };
        if n == 0 {
            return self;
        }
        let cycle_count = i64::try_from(n).unwrap_or(i64::MAX);
        let transformed = op(self.clone());
        let base = self;
        Self::from_query(
            move |span| {
                query_cycle_fragments(span, period, |cycle_index, fragment| {
                    if cycle_index.saturating_add(1).rem_euclid(cycle_count) == 0 {
                        transformed.query(fragment)
                    } else {
                        base.query(fragment)
                    }
                })
            },
            Some(period.saturating_mul(cycle_count)),
        )
    }

    /// Overlay a copy shifted by `delta` and transformed by `op`.
    #[must_use]
    pub fn off<F>(self, delta: Ticks, op: F) -> Self
    where
        F: Fn(QueryPattern<E>) -> QueryPattern<E> + Send + Sync + 'static,
    {
        let period = self.period;
        let transformed = op(self.clone()).shifted(delta);
        let base = self;
        Self::from_query(
            move |span| {
                let mut out = base.query(span);
                out.extend(transformed.query(span));
                sort_events(&mut out);
                out
            },
            period,
        )
    }

    /// Deterministically discard each event with probability `prob`.
    ///
    /// The decision is a stable function of `seed` and the absolute event
    /// tick, so overlapping or repeated queries never disagree.
    #[must_use]
    pub fn degrade_by(self, prob: f64, seed: u64) -> Self {
        let probability = prob.clamp(0.0, 1.0);
        let period = self.period;
        Self::from_query(
            move |span| {
                self.query(span)
                    .into_iter()
                    .filter(|event| stable_unit(seed, event.start_tick()) >= probability)
                    .collect()
            },
            period,
        )
    }

    /// Reverse event timing inside every `cycle`-tick window.
    #[must_use]
    pub fn rev_within(self, cycle: Ticks) -> Self {
        if cycle <= 0 {
            return self;
        }
        let period = self.period.map_or(Some(cycle), |p| {
            if p.rem_euclid(cycle) == 0 {
                Some(p)
            } else {
                None
            }
        });
        Self::from_query(
            move |span| {
                query_complete_cycles(span, cycle, |cycle_start, window| {
                    self.query(window)
                        .into_iter()
                        .map(|event| {
                            let local = event.start_tick() - cycle_start;
                            let reversed = cycle_start
                                .saturating_add(cycle)
                                .saturating_sub(local)
                                .saturating_sub(event.duration_ticks());
                            event.with_timing(reversed, event.duration_ticks())
                        })
                        .filter(|event| span.contains(event.start_tick()))
                        .collect()
                })
            },
            period,
        )
    }

    /// Slow time by the positive rational factor `num / den`.
    ///
    /// Each absolute onset and end is rounded down to a tick after scaling.
    /// Durations are their difference, so a transformed end remains on the
    /// same boundary as any onset at that original tick. A declared period
    /// is scaled over enough source cycles to give an integral repeat
    /// interval, or is cleared if that interval exceeds the tick range.
    #[must_use]
    pub fn slow(self, num: i64, den: i64) -> Self {
        self.scale_time(num, den)
    }

    /// Speed time by the positive rational factor `num / den`.
    ///
    /// See [`Self::slow`] for endpoint rounding and declared periods.
    #[must_use]
    pub fn fast(self, num: i64, den: i64) -> Self {
        self.scale_time(den, num)
    }

    /// Overlay several queries in parallel.
    #[must_use]
    pub fn stack(patterns: Vec<Self>) -> Self {
        if patterns.is_empty() {
            return Self::silence();
        }
        let period = common_period(&patterns);
        Self::from_query(
            move |span| {
                let mut out = Vec::new();
                for pattern in &patterns {
                    out.extend(pattern.query(span));
                }
                sort_events(&mut out);
                out
            },
            period,
        )
    }

    /// Select one member per successive cycle.
    #[must_use]
    pub fn cat(patterns: Vec<Self>) -> Self {
        if patterns.is_empty() {
            return Self::silence();
        }
        let Some(cycle) = common_period(&patterns) else {
            return Self::stack(patterns);
        };
        let count = patterns.len() as i64;
        Self::from_query(
            move |span| {
                query_cycle_fragments(span, cycle, |cycle_index, fragment| {
                    let index = cycle_index.rem_euclid(count) as usize;
                    patterns[index].query(fragment)
                })
            },
            Some(cycle.saturating_mul(count)),
        )
    }

    /// Apply `op` only at local cycle ticks contained by `range`.
    #[must_use]
    pub fn within<F>(self, range: TickRange, op: F) -> Self
    where
        F: Fn(QueryPattern<E>) -> QueryPattern<E> + Send + Sync + 'static,
    {
        let Some(period) = self.period else {
            return self;
        };
        let transformed = op(self.clone());
        let base = self;
        Self::from_query(
            move |span| {
                let mut out = base
                    .query(span)
                    .into_iter()
                    .filter(|event| {
                        let local = event.start_tick().rem_euclid(period);
                        !range.contains(local)
                    })
                    .collect::<Vec<_>>();
                out.extend(transformed.query(span).into_iter().filter(|event| {
                    let local = event.start_tick().rem_euclid(period);
                    range.contains(local)
                }));
                sort_events(&mut out);
                out
            },
            Some(period),
        )
    }

    /// Lower this random-access query to the existing stream abstraction.
    #[must_use]
    pub fn into_stream(&self, step: Ticks) -> TimePattern<E> {
        let query = self.clone();
        TimePattern::stream(move |cursor| {
            if step <= 0 {
                return StreamStep {
                    events: Vec::new(),
                    step_ticks: step,
                };
            }
            StreamStep {
                events: query.query(TickRange::new(cursor, cursor.saturating_add(step))),
                step_ticks: step,
            }
        })
    }

    /// Materialise each queried span, apply a finite-pattern transform, and
    /// re-embed its events in the query calculus.
    #[must_use]
    pub fn map_span<T>(self, transform: T) -> Self
    where
        T: Fn(Pattern<E>) -> Pattern<E> + Send + Sync + 'static,
    {
        let period = self.period;
        Self::from_query(
            move |span| {
                transform(Pattern::from_events(self.query(span), "query-span"))
                    .events()
                    .to_vec()
            },
            period,
        )
    }

    fn shifted(self, delta: Ticks) -> Self {
        let period = self.period;
        Self::from_query(
            move |span| {
                let source = shifted_range(span, delta.saturating_neg());
                self.query(source)
                    .into_iter()
                    .map(|event| event.shift(delta))
                    .filter(|event| span.contains(event.start_tick()))
                    .collect()
            },
            period,
        )
    }

    fn scale_time(self, num: i64, den: i64) -> Self {
        if num <= 0 || den <= 0 {
            return self;
        }
        let divisor = gcd(num, den);
        let (num, den) = (num / divisor, den / divisor);
        let period = self
            .period
            .and_then(|period| (period / gcd(period, den)).checked_mul(num));
        Self::from_query(
            move |span| {
                let source = TickRange::new(
                    inverse_ceil(span.start, num, den),
                    inverse_ceil(span.end, num, den),
                );
                self.query(source)
                    .into_iter()
                    .filter_map(|event| {
                        let original_start = i128::from(event.start_tick());
                        let start = scale_tick(original_start, num, den);
                        if !span.contains(start) {
                            return None;
                        }
                        let original_end = original_start + i128::from(event.duration_ticks());
                        let end = scale_tick(original_end, num, den);
                        let retimed = event.with_timing(start, end.saturating_sub(start).max(0));
                        (retimed.start_tick() == start).then_some(retimed)
                    })
                    .collect()
            },
            period,
        )
    }
}

impl QueryPattern<MidiEvent> {
    /// Stack the original on MIDI channel 0 and the transformed copy on
    /// channel 1, the MIDI analogue of a left/right juxtaposition.
    #[must_use]
    pub fn jux<F>(self, op: F) -> Self
    where
        F: Fn(QueryPattern<MidiEvent>) -> QueryPattern<MidiEvent> + Send + Sync + 'static,
    {
        let period = self.period;
        let left = self.clone().map_span(|pattern| pattern.with_channel(0));
        let right = op(self).map_span(|pattern| pattern.with_channel(1));
        Self::from_query(
            move |span| {
                let mut out = left.query(span);
                out.extend(right.query(span));
                sort_events(&mut out);
                out
            },
            period,
        )
    }
}

impl<E: Event> QueryPattern<QueryPattern<E>> {
    /// Flatten a pattern-of-patterns, preserving the inner denotation.
    #[must_use]
    pub fn inner_join(self) -> QueryPattern<E> {
        flatten_nested(self, JoinPeriod::Inner)
    }

    /// Flatten a pattern-of-patterns, preserving the outer period.
    #[must_use]
    pub fn outer_join(self) -> QueryPattern<E> {
        flatten_nested(self, JoinPeriod::Outer)
    }

    /// Flatten a pattern-of-patterns into the outer query's cycle window.
    ///
    /// Query carriers do not attach an occurrence span to an inner value,
    /// so squeezing has the same event denotation as `outer_join`; the
    /// distinction is retained explicitly for DSL and theory wiring.
    #[must_use]
    pub fn squeeze_bind(self) -> QueryPattern<E> {
        flatten_nested(self, JoinPeriod::Outer)
    }
}

#[derive(Copy, Clone)]
enum JoinPeriod {
    Inner,
    Outer,
}

fn flatten_nested<E: Event>(
    outer: QueryPattern<QueryPattern<E>>,
    period_mode: JoinPeriod,
) -> QueryPattern<E> {
    let period = match period_mode {
        JoinPeriod::Inner => None,
        JoinPeriod::Outer => outer.period(),
    };
    QueryPattern::from_query(
        move |span| {
            let mut out = Vec::new();
            for inner in outer.query_raw(span) {
                out.extend(inner.query(span));
            }
            sort_events(&mut out);
            out
        },
        period,
    )
}

fn positive_period(period: Option<Ticks>) -> Option<Ticks> {
    period.filter(|period| *period > 0)
}

fn events_from_pattern<E: Event>(
    pattern: &Pattern<E>,
    span: TickRange,
    period: Option<Ticks>,
) -> Vec<E> {
    if span.start >= span.end {
        return Vec::new();
    }
    let Some(period) = period else {
        return pattern
            .events()
            .iter()
            .filter(|event| span.contains(event.start_tick()))
            .cloned()
            .collect();
    };
    query_cycle_fragments(span, period, |cycle_index, fragment| {
        let cycle_start = cycle_index.saturating_mul(period);
        pattern
            .events()
            .iter()
            .filter_map(|event| {
                let absolute = event.start_tick().saturating_add(cycle_start);
                if !fragment.contains(absolute) {
                    return None;
                }
                let shifted = event.shift(cycle_start);
                // Events whose type clamps negative ticks must not appear at zero.
                (shifted.start_tick() == absolute).then_some(shifted)
            })
            .collect()
    })
}

fn query_cycle_fragments<E, F>(span: TickRange, cycle: Ticks, mut query: F) -> Vec<E>
where
    F: FnMut(i64, TickRange) -> Vec<E>,
{
    if span.start >= span.end || cycle <= 0 {
        return Vec::new();
    }
    let first = span.start.div_euclid(cycle);
    let last = (span.end - 1).div_euclid(cycle);
    let mut out = Vec::new();
    for index in first..=last {
        let cycle_start = index.saturating_mul(cycle);
        let cycle_end = cycle_start.saturating_add(cycle);
        let fragment = TickRange::new(span.start.max(cycle_start), span.end.min(cycle_end));
        out.extend(query(index, fragment));
    }
    out
}

fn query_complete_cycles<E, F>(span: TickRange, cycle: Ticks, mut query: F) -> Vec<E>
where
    F: FnMut(Ticks, TickRange) -> Vec<E>,
{
    query_cycle_fragments(span, cycle, |index, _| {
        let start = index.saturating_mul(cycle);
        query(start, TickRange::new(start, start.saturating_add(cycle)))
    })
}

fn common_period<E>(patterns: &[QueryPattern<E>]) -> Option<Ticks> {
    let period = patterns.first()?.period;
    if period.is_some() && patterns.iter().all(|pattern| pattern.period == period) {
        period
    } else {
        None
    }
}

fn sort_events<E: Event>(events: &mut [E]) {
    events.sort_by_key(Event::start_tick);
}

fn shifted_range(span: TickRange, delta: Ticks) -> TickRange {
    TickRange::new(
        span.start.saturating_add(delta),
        span.end.saturating_add(delta),
    )
}

fn scale_tick(value: i128, num: i64, den: i64) -> Ticks {
    clamp_i128((value * i128::from(num)).div_euclid(i128::from(den)))
}

fn inverse_ceil(value: Ticks, num: i64, den: i64) -> Ticks {
    let scaled = i128::from(value) * i128::from(den);
    let divisor = i128::from(num);
    clamp_i128(-(-scaled).div_euclid(divisor))
}

fn clamp_i128(value: i128) -> i64 {
    value.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

fn stable_unit(seed: u64, tick: Ticks) -> f64 {
    let mut value = seed ^ (tick as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    (value as f64) / (u64::MAX as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::QUARTER;
    use proptest::prelude::*;

    fn event(tick: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, 60, pitch, 100, 5).expect("valid event")
    }

    fn ostinato() -> QueryPattern<MidiEvent> {
        QueryPattern::from_pattern(
            &Pattern::from_events([event(0, 60), event(120, 62)], "ostinato"),
            Some(QUARTER),
        )
    }

    fn signature(pattern: &QueryPattern<MidiEvent>, span: TickRange) -> Vec<(Ticks, u8, u8)> {
        pattern
            .query(span)
            .into_iter()
            .map(|event| (event.start_tick(), event.pitch(), event.channel()))
            .collect()
    }

    #[test]
    fn from_pattern_agrees_with_midi_events_in() {
        let finite = Pattern::from_events([event(0, 60), event(120, 62)], "loop");
        let query = QueryPattern::from_pattern(&finite, Some(QUARTER));
        let span = TickRange::new(120, QUARTER * 4 + 120);
        assert_eq!(
            query.query(span),
            finite.events_in(span.start, span.end, Some(QUARTER))
        );
    }

    proptest! {
        #[test]
        fn periodic_pattern_is_local(start in 0_i64..2_000, left in 0_i64..700, right in 0_i64..700) {
            let query = ostinato();
            let middle = start + left;
            let end = middle + right;
            let mut split = query.query(TickRange::new(start, middle));
            split.extend(query.query(TickRange::new(middle, end)));
            prop_assert_eq!(split, query.query(TickRange::new(start, end)));
        }

        #[test]
        fn fractional_scaling_is_local_across_rounded_boundaries(
            period in 1_i64..30,
            numerator in 1_i64..8,
            denominator in 1_i64..8,
            start in -20_i64..90,
            left in 0_i64..80,
            right in 0_i64..80,
        ) {
            let query = QueryPattern::pure(event(period / 2, 60), period)
                .slow(numerator, denominator);
            let middle = start + left;
            let end = middle + right;
            let mut split = query.query(TickRange::new(start, middle));
            split.extend(query.query(TickRange::new(middle, end)));
            prop_assert_eq!(split, query.query(TickRange::new(start, end)));
        }
    }

    #[test]
    fn repeating_midi_does_not_clamp_pre_zero_occurrences_into_the_query() {
        let query = QueryPattern::pure(event(2, 60), 3);
        assert!(query.query(TickRange::new(-2, 1)).is_empty());
        assert_eq!(signature(&query, TickRange::new(-2, 3)), [(2, 60, 5)]);
    }

    #[test]
    fn periodic_query_translates_with_its_span() {
        let query = ostinato();
        let span = TickRange::new(0, QUARTER);
        for k in 0..5 {
            let delta = k * QUARTER;
            let shifted: Vec<_> = query
                .query(span)
                .into_iter()
                .map(|event| event.shift(delta))
                .collect();
            assert_eq!(query.query(shifted_range(span, delta)), shifted);
        }
    }

    #[test]
    fn silence_and_pure_are_queries() {
        assert!(
            QueryPattern::<MidiEvent>::silence()
                .query(TickRange::new(0, 999))
                .is_empty()
        );
        assert_eq!(
            QueryPattern::pure(event(0, 70), QUARTER)
                .query(TickRange::new(0, QUARTER * 3))
                .len(),
            3
        );
    }

    #[test]
    fn every_transforms_only_each_nth_cycle() {
        let every = ostinato().every(3, |pattern| pattern.rev_within(QUARTER));
        assert_eq!(
            signature(&every, TickRange::new(0, QUARTER * 3)),
            vec![
                (0, 60, 5),
                (120, 62, 5),
                (480, 60, 5),
                (600, 62, 5),
                (1_260, 62, 5),
                (1_380, 60, 5),
            ]
        );
    }

    #[test]
    fn off_overlays_a_shifted_transformed_copy() {
        let result = ostinato().off(240, |pattern| {
            pattern.map_span(|pattern| pattern.transpose(12))
        });
        assert_eq!(
            signature(&result, TickRange::new(0, QUARTER)),
            vec![(0, 60, 5), (120, 62, 5), (240, 72, 5), (360, 74, 5)]
        );
    }

    #[test]
    fn jux_routes_the_two_sides_to_distinct_channels() {
        let result = ostinato().jux(|pattern| pattern.map_span(|pattern| pattern.transpose(12)));
        assert_eq!(
            signature(&result, TickRange::new(0, 121)),
            vec![(0, 60, 0), (0, 72, 1), (120, 62, 0), (120, 74, 1)]
        );
    }

    #[test]
    fn degrade_is_seeded_and_span_stable() {
        let a = ostinato().degrade_by(0.5, 42);
        let b = ostinato().degrade_by(0.5, 42);
        assert_eq!(
            a.query(TickRange::new(0, QUARTER * 8)),
            b.query(TickRange::new(0, QUARTER * 8))
        );
        assert!(
            ostinato()
                .degrade_by(1.0, 42)
                .query(TickRange::new(0, QUARTER))
                .is_empty()
        );
    }

    #[test]
    fn reverse_retimes_inside_the_cycle() {
        assert_eq!(
            signature(&ostinato().rev_within(QUARTER), TickRange::new(0, QUARTER)),
            vec![(300, 62, 5), (420, 60, 5)]
        );
    }

    #[test]
    fn slow_and_fast_apply_rational_time_scaling() {
        assert_eq!(
            signature(&ostinato().slow(2, 1), TickRange::new(0, 960)),
            vec![(0, 60, 5), (240, 62, 5)]
        );
        assert_eq!(
            signature(&ostinato().fast(2, 1), TickRange::new(0, 240)),
            vec![(0, 60, 5), (60, 62, 5)]
        );
    }

    #[test]
    fn fractional_scaling_rounds_absolute_ends_and_onsets_together() {
        let finite = Pattern::from_events(
            [
                MidiEvent::new(1, 1, 60, 100, 0).unwrap(),
                MidiEvent::new(2, 2, 62, 100, 0).unwrap(),
            ],
            "adjacent",
        );
        let scaled = QueryPattern::from_pattern(&finite, None).fast(2, 1);
        let notes = scaled.query(TickRange::new(0, 2));
        assert_eq!(notes.len(), 2);
        assert_eq!((notes[0].start_tick(), notes[0].end_tick()), (0, 1));
        assert_eq!((notes[1].start_tick(), notes[1].end_tick()), (1, 2));
        assert_eq!(scaled.query(TickRange::new(1, 2)), notes[1..]);
    }

    #[test]
    fn fractional_scaling_preserves_the_integral_repeat_interval() {
        let scaled = QueryPattern::pure(event(0, 60), 3).slow(2, 4);
        assert_eq!(scaled.period(), Some(3));
        assert_eq!(
            signature(&scaled, TickRange::new(0, 6)),
            [(0, 60, 5), (1, 60, 5), (3, 60, 5), (4, 60, 5)]
        );
        assert_eq!(ostinato().slow(Ticks::MAX, 1).period(), None);
    }

    #[test]
    fn stack_and_cat_have_parallel_and_serial_semantics() {
        let high = ostinato().map_span(|pattern| pattern.transpose(12));
        assert_eq!(
            QueryPattern::stack(vec![ostinato(), high.clone()])
                .query(TickRange::new(0, QUARTER))
                .len(),
            4
        );
        assert_eq!(
            signature(
                &QueryPattern::cat(vec![ostinato(), high]),
                TickRange::new(0, QUARTER * 2)
            ),
            vec![(0, 60, 5), (120, 62, 5), (480, 72, 5), (600, 74, 5)]
        );
    }

    #[test]
    fn within_transforms_only_the_selected_local_range() {
        let result = ostinato().within(TickRange::new(0, 100), |pattern| {
            pattern.map_span(|pattern| pattern.transpose(12))
        });
        assert_eq!(
            signature(&result, TickRange::new(0, QUARTER)),
            vec![(0, 72, 5), (120, 62, 5)]
        );
    }

    #[test]
    fn all_three_pattern_joins_collapse_the_nested_carrier() {
        let nested = || {
            let inner = ostinato();
            QueryPattern::from_query(move |_| vec![inner.clone()], Some(QUARTER))
        };
        let span = TickRange::new(0, QUARTER);
        assert_eq!(nested().inner_join().query(span).len(), 2);
        assert_eq!(nested().outer_join().query(span).len(), 2);
        assert_eq!(nested().squeeze_bind().query(span).len(), 2);
    }

    #[test]
    fn into_stream_and_map_span_reuse_existing_abstractions() {
        let query = ostinato().map_span(|pattern| pattern.transpose(7));
        assert_eq!(query.into_stream(QUARTER).take(QUARTER).len(), 2);
        assert_eq!(query.query(TickRange::new(0, 1))[0].pitch(), 67);
    }
}
