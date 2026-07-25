//! Coalgebraic stream source: drives a `TimePattern::Stream` into the
//! realtime [`Scheduler`].
//!
//! A `TimePattern::Stream` is a coalgebra for the functor
//! `F X = [E] x X` (events × successor state). The runtime version
//! of "unfold" is the audio block loop: each block, advance the
//! stream's cursor by the block's tick width, schedule the events
//! the stream produces over that slice into the [`Scheduler`], and
//! keep the new cursor for the next block.
//!
//! [`StreamSource`] owns the stream query and the cursor; calling
//! [`StreamSource::advance`] once per block (or once per any tick
//! range the caller picks) folds the next slice's events into a
//! supplied scheduler. The adapter never emits more than one
//! `StreamStep` per call when the step covers the entire requested
//! horizon; for narrower steps it iterates until the cursor reaches
//! `until` or the stream signals non-progress.
//!
//! ## Termination
//!
//! `StreamStep::step_ticks <= 0` is treated as a non-progress
//! signal (matching `TimePattern::take`); the adapter stops advancing
//! and leaves the cursor where it is. This guards against infinite
//! loops when a misconfigured query function fails to advance.

use neume_core::time_pattern::{StreamQuery, TimePattern};
use neume_core::{MidiEvent, QueryPattern, ticks::Ticks};

use crate::engine::Engine;
use crate::scheduler::{Destination, SchedEvent, Scheduler};

/// Maximum number of `step_ticks > 0` iterations per `advance`. Acts
/// as a defence against pathological queries returning very small
/// positive `step_ticks` indefinitely. The bound is well above any
/// realistic block-vs-block-fragment ratio (a 4096-frame audio block
/// at 48kHz with PPQ=480 spans ~80 ticks; a 1-tick step would yield
/// 80 iterations).
const MAX_STEPS_PER_ADVANCE: usize = 65_536;

/// A coalgebraic stream wired to the runtime scheduler.
///
/// Each [`Self::advance`] call reads steps off the underlying
/// `TimePattern::Stream` until the cursor reaches `until`, scheduling
/// emitted events into the supplied [`Scheduler`] under
/// `destination` as NoteOn / NoteOff pairs (matching the convention
/// of [`Scheduler::schedule_pattern`]).
#[derive(Clone)]
pub struct StreamSource {
    query: StreamQuery<MidiEvent>,
    cursor: Ticks,
    destination: Destination,
}

impl StreamSource {
    /// Construct from any `TimePattern::Stream`. Returns `None` when
    /// the input is the finite variant, since finite patterns have
    /// no coalgebraic step semantics.
    #[must_use]
    pub fn from_time_pattern(tp: &TimePattern<MidiEvent>, destination: &str) -> Option<Self> {
        match tp {
            TimePattern::Stream(q) => Some(Self {
                query: q.clone(),
                cursor: 0,
                destination: Destination::intern(destination),
            }),
            TimePattern::Finite(_) => None,
        }
    }

    /// Construct from a random-access [`QueryPattern`].
    ///
    /// The query is lowered through [`QueryPattern::into_stream`], preserving
    /// its stateless span denotation. Consequently [`Self::seek`] can move
    /// backward or forward without replaying any intermediate stream state.
    #[must_use]
    pub fn from_query_pattern(
        pattern: &QueryPattern<MidiEvent>,
        step: Ticks,
        destination: &str,
    ) -> Self {
        Self::from_time_pattern(&pattern.into_stream(step), destination)
            .expect("QueryPattern::into_stream always returns the stream variant")
    }

    /// Construct directly from a stream query closure.
    pub fn from_query<F>(query: F, destination: &str) -> Self
    where
        F: Fn(Ticks) -> neume_core::time_pattern::StreamStep<MidiEvent> + Send + Sync + 'static,
    {
        Self {
            query: std::sync::Arc::new(query),
            cursor: 0,
            destination: Destination::intern(destination),
        }
    }

    /// The current tick cursor used for the next stream query.
    /// Monotone non-decreasing across `advance` calls.
    #[must_use]
    pub const fn cursor(&self) -> Ticks {
        self.cursor
    }

    /// Destination tag attached to every scheduled event.
    #[must_use]
    pub fn destination(&self) -> &str {
        self.destination.as_str()
    }

    /// Reset the cursor to a specific tick. Used when the transport
    /// seeks backward (the caller is responsible for also calling
    /// `Scheduler::truncate_before` if stale events must be dropped).
    pub const fn seek(&mut self, to: Ticks) {
        self.cursor = to;
    }

    /// Drive the stream forward until its cursor reaches or exceeds
    /// `until`, scheduling every emitted MidiEvent into `scheduler`.
    ///
    /// Returns the number of events scheduled.
    ///
    /// # Behaviour
    ///
    /// At each iteration the stream's query is invoked at the
    /// current cursor; its `StreamStep::events` are scheduled into
    /// the scheduler using the event's `start_tick` directly (the
    /// query is expected to produce events with absolute tick
    /// positions, in line with [`Scheduler::schedule_pattern`]),
    /// and the cursor advances by `step_ticks`. If `step_ticks <= 0`,
    /// the advance stops immediately (non-progress sentinel). If the
    /// loop runs `MAX_STEPS_PER_ADVANCE` times without reaching
    /// `until`, the advance also stops (the query is producing very
    /// small steps and is treated as effectively non-progress).
    pub fn advance(&mut self, scheduler: &mut Scheduler, until: Ticks) -> usize {
        self.advance_with(until, |tick, event| scheduler.schedule(tick, event))
    }

    /// Drive this stream into the lock-free scheduling feed owned by
    /// [`Engine`].
    ///
    /// This is the live-runtime counterpart to [`Self::advance`]. It
    /// preserves the same cursor, non-progress, and NoteOff-tail
    /// semantics while using [`Engine::schedule`] so callers do not need
    /// access to the engine's audio-thread-owned scheduler.
    pub fn advance_into_engine(&mut self, engine: &Engine, until: Ticks) -> usize {
        self.advance_with(until, |tick, event| engine.schedule(tick, event))
    }

    fn advance_with(&mut self, until: Ticks, mut schedule: impl FnMut(Ticks, SchedEvent)) -> usize {
        if until <= self.cursor {
            return 0;
        }
        let mut scheduled = 0usize;
        let mut steps = 0usize;
        while self.cursor < until {
            if steps == MAX_STEPS_PER_ADVANCE {
                break;
            }
            steps += 1;
            let step = (self.query)(self.cursor);
            if step.step_ticks <= 0 {
                break;
            }
            for ev in &step.events {
                let on = SchedEvent::NoteOn {
                    channel: ev.channel(),
                    key: ev.pitch(),
                    velocity: ev.velocity(),
                    destination: self.destination,
                };
                let off = SchedEvent::NoteOff {
                    channel: ev.channel(),
                    key: ev.pitch(),
                    velocity: 0,
                    destination: self.destination,
                };
                schedule(ev.start_tick(), on);
                schedule(ev.start_tick() + ev.duration_ticks(), off);
                scheduled += 1;
            }
            self.cursor += step.step_ticks;
        }
        scheduled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::time_pattern::StreamStep;
    use neume_core::{Event, Pattern, TickRange, ticks::QUARTER};

    use crate::transport::Transport;

    /// A stream that emits one C4 quarter-note every QUARTER ticks.
    fn quarter_pulse() -> StreamSource {
        StreamSource::from_query(
            move |cursor: Ticks| -> StreamStep<MidiEvent> {
                let ev = MidiEvent::new(cursor, QUARTER, 60, 100, 0).expect("valid midi event");
                StreamStep {
                    events: vec![ev],
                    step_ticks: QUARTER,
                }
            },
            "drums",
        )
    }

    #[test]
    fn advance_schedules_events_in_the_requested_window() {
        let mut src = quarter_pulse();
        let mut sched = Scheduler::new();
        let n = src.advance(&mut sched, QUARTER * 4);
        // Four steps, each producing one event -> four NoteOn + four NoteOff.
        assert_eq!(n, 4);
        assert_eq!(sched.len(), 8);
        assert_eq!(src.cursor(), QUARTER * 4);
    }

    #[test]
    fn cursor_is_monotone_across_calls() {
        let mut src = quarter_pulse();
        let mut sched = Scheduler::new();
        let c0 = src.cursor();
        src.advance(&mut sched, QUARTER);
        let c1 = src.cursor();
        src.advance(&mut sched, QUARTER * 2);
        let c2 = src.cursor();
        src.advance(&mut sched, QUARTER * 3);
        let c3 = src.cursor();
        assert!(c0 <= c1 && c1 <= c2 && c2 <= c3);
        assert_eq!(c3, QUARTER * 3);
    }

    #[test]
    fn advance_to_or_before_cursor_is_a_noop() {
        let mut src = quarter_pulse();
        let mut sched = Scheduler::new();
        src.advance(&mut sched, QUARTER * 2);
        let before = sched.len();
        let cursor_before = src.cursor();
        let n = src.advance(&mut sched, QUARTER * 2);
        assert_eq!(n, 0);
        assert_eq!(sched.len(), before);
        assert_eq!(src.cursor(), cursor_before);
        let n = src.advance(&mut sched, 0);
        assert_eq!(n, 0);
    }

    #[test]
    fn step_ticks_zero_terminates_advance() {
        // A stream that always reports step_ticks=0 must not spin.
        let mut src = StreamSource::from_query(
            move |_cursor: Ticks| -> StreamStep<MidiEvent> {
                StreamStep {
                    events: Vec::new(),
                    step_ticks: 0,
                }
            },
            "drums",
        );
        let mut sched = Scheduler::new();
        let n = src.advance(&mut sched, QUARTER * 16);
        assert_eq!(n, 0);
        assert_eq!(src.cursor(), 0);
    }

    #[test]
    fn negative_step_ticks_also_terminates() {
        let mut src = StreamSource::from_query(
            move |_cursor: Ticks| -> StreamStep<MidiEvent> {
                StreamStep {
                    events: Vec::new(),
                    step_ticks: -1,
                }
            },
            "drums",
        );
        let mut sched = Scheduler::new();
        let n = src.advance(&mut sched, QUARTER);
        assert_eq!(n, 0);
        assert_eq!(src.cursor(), 0);
    }

    #[test]
    fn from_time_pattern_finite_returns_none() {
        let p = neume_core::Pattern::<MidiEvent>::empty("test");
        let tp = TimePattern::Finite(p);
        assert!(StreamSource::from_time_pattern(&tp, "drums").is_none());
    }

    #[test]
    fn from_time_pattern_stream_round_trips_advance() {
        let tp: TimePattern<MidiEvent> =
            TimePattern::stream(move |cursor: Ticks| -> StreamStep<MidiEvent> {
                let ev = MidiEvent::new(cursor, QUARTER, 64, 90, 1).expect("ev");
                StreamStep {
                    events: vec![ev],
                    step_ticks: QUARTER,
                }
            });
        let mut src =
            StreamSource::from_time_pattern(&tp, "lead").expect("stream variant yields adapter");
        let mut sched = Scheduler::new();
        let n = src.advance(&mut sched, QUARTER * 2);
        assert_eq!(n, 2);
        assert_eq!(src.cursor(), QUARTER * 2);
    }

    #[test]
    fn advance_into_engine_feeds_the_realtime_scheduler() {
        let transport = Transport::new();
        transport.play();
        let engine = crate::Engine::new(transport);
        let mut source = quarter_pulse();

        assert_eq!(source.advance_into_engine(&engine, QUARTER), 1);
        let batch = engine.pump_block(48_000);
        assert!(
            batch
                .iter()
                .any(|event| matches!(event.event, SchedEvent::NoteOn { key: 60, .. }))
        );
        assert!(
            batch
                .iter()
                .any(|event| matches!(event.event, SchedEvent::NoteOff { key: 60, .. }))
        );
    }

    #[test]
    fn markov_stream_drives_the_runtime_adapter() {
        use std::collections::BTreeMap;

        use neume_stoch::{MarkovChain, Mass, SeedPath, StochKernel};

        let kernel = StochKernel::new(
            BTreeMap::from([
                (vec![60_u8], Mass::point(64_u8)),
                (vec![64_u8], Mass::point(60_u8)),
            ]),
            Mass::point(60_u8),
        );
        let chain = MarkovChain::new(1, kernel).expect("valid order");
        let pattern = chain
            .stream(vec![60], SeedPath::root(7), |pitch| {
                MidiEvent::new(0, QUARTER, *pitch, 96, 0).expect("valid event")
            })
            .expect("valid initial state");
        let mut source =
            StreamSource::from_time_pattern(&pattern, "markov").expect("stream adapter");
        let mut scheduler = Scheduler::new();
        assert_eq!(source.advance(&mut scheduler, QUARTER * 4), 4);
        assert_eq!(scheduler.len(), 8);
        assert_eq!(source.cursor(), QUARTER * 4);
    }

    #[test]
    fn typed_gis_walk_composes_into_markov_stream_source_deterministically() {
        use std::collections::BTreeMap;

        use neume_cat::instances::zn::Zn;
        use neume_cat::{Gis, GroupAction};
        use neume_stoch::{Boundary, GisWalk, MarkovChain, SeedPath, StochKernel};

        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
        struct OrderedPitch(u8);

        impl GroupAction<Zn<12>> for OrderedPitch {
            fn act(&self, interval: &Zn<12>) -> Self {
                Self(((u32::from(self.0) + interval.value()) % 12) as u8)
            }
        }

        impl Gis for OrderedPitch {
            type G = Zn<12>;

            fn interval(left: &Self, right: &Self) -> Self::G {
                Zn::from_i64(i64::from(right.0) - i64::from(left.0))
            }
        }

        // The GIS walk supplies the typed action kernel. Present that same
        // kernel as a first-order Markov chain, then use the existing
        // Markov coalgebra to realize its trajectory as MIDI.
        let walk =
            GisWalk::weighted(OrderedPitch(0), [(1, Zn::<12>::new(1))], Boundary::Wrap).unwrap();
        let carrier = (0..12).map(OrderedPitch).collect::<Vec<_>>();
        let walk_kernel = walk.kernel_on(carrier.clone()).unwrap();
        let markov_kernel = StochKernel::new(
            carrier
                .iter()
                .cloned()
                .map(|state| (vec![state.clone()], walk_kernel.apply(&state).clone()))
                .collect::<BTreeMap<_, _>>(),
            walk_kernel.apply(&OrderedPitch(0)).clone(),
        );
        let chain = MarkovChain::new(1, markov_kernel).unwrap();
        let stream = chain
            .stream(vec![OrderedPitch(0)], SeedPath::root(23), |pitch| {
                MidiEvent::new(0, QUARTER, 60 + pitch.0, 100, 0).unwrap()
            })
            .unwrap();

        let mut source = StreamSource::from_time_pattern(&stream, "gis-walk").unwrap();
        let mut scheduler = Scheduler::new();
        assert_eq!(source.advance(&mut scheduler, QUARTER * 4), 4);
        let transport = Transport::new();
        let notes = scheduler
            .dispatch(0, QUARTER * 5, QUARTER as u32, &transport)
            .into_iter()
            .filter_map(|event| match event.event {
                SchedEvent::NoteOn { key, .. } => Some(key),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(notes, vec![61, 62, 63, 64]);
    }

    #[test]
    fn seek_resets_cursor_without_touching_scheduler() {
        let mut src = quarter_pulse();
        let mut sched = Scheduler::new();
        src.advance(&mut sched, QUARTER * 4);
        let scheduled = sched.len();
        src.seek(0);
        assert_eq!(src.cursor(), 0);
        // Scheduler events were not removed; seek is local to the
        // stream cursor.
        assert_eq!(sched.len(), scheduled);
    }

    #[test]
    fn query_pattern_seek_requeries_the_exact_span() {
        let finite = Pattern::from_events(
            [
                MidiEvent::new(0, 60, 60, 100, 0).expect("event"),
                MidiEvent::new(120, 60, 62, 100, 0).expect("event"),
            ],
            "ostinato",
        );
        let query = QueryPattern::from_pattern(&finite, Some(QUARTER));
        let mut source = StreamSource::from_query_pattern(&query, 120, "query");

        let mut first_pass = Scheduler::new();
        source.seek(QUARTER);
        assert_eq!(source.advance(&mut first_pass, QUARTER * 2), 2);

        let mut after_backward_seek = Scheduler::new();
        source.seek(QUARTER);
        assert_eq!(source.advance(&mut after_backward_seek, QUARTER * 2), 2);

        let expected = query.query(TickRange::new(QUARTER, QUARTER * 2));
        assert_eq!(
            expected.iter().map(Event::start_tick).collect::<Vec<_>>(),
            vec![QUARTER, QUARTER + 120]
        );
        assert_eq!(first_pass.len(), after_backward_seek.len());
        assert_eq!(first_pass.len(), expected.len() * 2);
        let transport = Transport::new();
        assert_eq!(
            first_pass.dispatch(QUARTER, QUARTER * 2, QUARTER as u32, &transport),
            after_backward_seek.dispatch(QUARTER, QUARTER * 2, QUARTER as u32, &transport)
        );
        assert_eq!(source.cursor(), QUARTER * 2);
    }

    #[test]
    fn query_pattern_every_three_reverse_golden() {
        let finite = Pattern::from_events(
            [
                MidiEvent::new(0, 60, 60, 100, 0).expect("event"),
                MidiEvent::new(120, 60, 62, 100, 0).expect("event"),
                MidiEvent::new(240, 60, 64, 100, 0).expect("event"),
                MidiEvent::new(360, 60, 65, 100, 0).expect("event"),
            ],
            "four-note ostinato",
        );
        let query = QueryPattern::from_pattern(&finite, Some(QUARTER))
            .every(3, |pattern| pattern.rev_within(QUARTER));
        let mut source = StreamSource::from_query_pattern(&query, QUARTER, "golden");
        let mut scheduler = Scheduler::new();
        assert_eq!(source.advance(&mut scheduler, QUARTER * 3), 12);

        let signatures = query
            .query(TickRange::new(0, QUARTER * 3))
            .into_iter()
            .map(|event| (event.start_tick(), event.pitch()))
            .collect::<Vec<_>>();
        assert_eq!(
            signatures,
            vec![
                (0, 60),
                (120, 62),
                (240, 64),
                (360, 65),
                (480, 60),
                (600, 62),
                (720, 64),
                (840, 65),
                (1_020, 65),
                (1_140, 64),
                (1_260, 62),
                (1_380, 60),
            ]
        );
    }
}
