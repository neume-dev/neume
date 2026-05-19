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
use neume_core::{MidiEvent, ticks::Ticks};

use crate::scheduler::{SchedEvent, Scheduler};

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
pub struct StreamSource {
    query: StreamQuery<MidiEvent>,
    cursor: Ticks,
    destination: String,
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
                destination: destination.to_owned(),
            }),
            TimePattern::Finite(_) => None,
        }
    }

    /// Construct directly from a stream query closure.
    pub fn from_query<F>(query: F, destination: &str) -> Self
    where
        F: Fn(Ticks) -> neume_core::time_pattern::StreamStep<MidiEvent>
            + Send
            + Sync
            + 'static,
    {
        Self {
            query: std::sync::Arc::new(query),
            cursor: 0,
            destination: destination.to_owned(),
        }
    }

    /// The current tick cursor: the next tick the stream will be
    /// queried at. Monotone non-decreasing across `advance` calls.
    #[must_use]
    pub const fn cursor(&self) -> Ticks {
        self.cursor
    }

    /// Destination tag attached to every scheduled event.
    #[must_use]
    pub fn destination(&self) -> &str {
        &self.destination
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
                    channel: ev.channel,
                    key: ev.pitch,
                    velocity: ev.velocity,
                    destination: self.destination.clone(),
                };
                let off = SchedEvent::NoteOff {
                    channel: ev.channel,
                    key: ev.pitch,
                    velocity: 0,
                    destination: self.destination.clone(),
                };
                scheduler.schedule(ev.start_tick, on);
                scheduler.schedule(ev.start_tick + ev.duration_ticks, off);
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
    use neume_core::ticks::QUARTER;

    /// A stream that emits one C4 quarter-note every QUARTER ticks.
    fn quarter_pulse() -> StreamSource {
        StreamSource::from_query(
            move |cursor: Ticks| -> StreamStep<MidiEvent> {
                let ev = MidiEvent::new(cursor, QUARTER, 60, 100, 0)
                    .expect("valid midi event");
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
        let tp: TimePattern<MidiEvent> = TimePattern::stream(
            move |cursor: Ticks| -> StreamStep<MidiEvent> {
                let ev = MidiEvent::new(cursor, QUARTER, 64, 90, 1).expect("ev");
                StreamStep {
                    events: vec![ev],
                    step_ticks: QUARTER,
                }
            },
        );
        let mut src = StreamSource::from_time_pattern(&tp, "lead")
            .expect("stream variant yields adapter");
        let mut sched = Scheduler::new();
        let n = src.advance(&mut sched, QUARTER * 2);
        assert_eq!(n, 2);
        assert_eq!(src.cursor(), QUARTER * 2);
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
}
