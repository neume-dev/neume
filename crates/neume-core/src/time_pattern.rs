//! Finite and stream-of-events patterns as a sum type.
//!
//! [`crate::Pattern`] is a finite, eagerly-materialised event list — the
//! shape every realisation pipeline currently consumes. Tidal's pattern
//! semantics is denotationally different: a `Pattern a` in Tidal is a
//! function `Time → [a]` that can be queried at any tick, producing
//! events that may be infinite in the time axis (`every 3 rev` over an
//! ostinato never terminates).
//!
//! [`TimePattern`] is the sum of these two: a constructor for the
//! finite case (`FiniteEvents`, wrapping the existing `Pattern<E>`)
//! and a constructor for the stream case (`Stream`, wrapping a
//! coinductive query function). Live-performance kernels lift to
//! the `Stream` constructor; existing tools that consume only
//! the finite case pattern-match on `FiniteEvents` and reject the
//! stream variant explicitly.
//!
//! ## Coalgebraic structure
//!
//! A `Stream` is a coalgebra for the functor `F X = [a] × X`:
//! given a state `s`, the `step` operation produces a list of events
//! active in the next time-slice and a successor state `s'`. The
//! [`TimePattern::take`] operation is the canonical "observe the first
//! N ticks" projection that turns a `Stream` back into a finite event
//! list — the unfold's right inverse on finite prefixes.
//!
//! ## Why a sum type and not a typeclass
//!
//! Tidal's design unifies finite and infinite into one type; Haskell's
//! laziness makes that ergonomic. Rust is eager. Modelling streams as
//! a sum lets the type system enforce, at every consumer site, an
//! explicit choice: "I need the whole list now" (force the finite
//! case) vs. "I'll consume tick-by-tick" (drive the stream). The
//! `Patternable` trait abstracts over the choice for combinators that
//! work on either.

use std::sync::Arc;

use crate::event::Event;
use crate::pattern::Pattern;
use crate::ticks::Ticks;

/// One step of a stream coalgebra: events active in the slice
/// `[cursor, cursor + step_ticks)` plus the next-state cursor.
#[derive(Clone, Debug)]
pub struct StreamStep<E: Event> {
    /// Events whose `start_tick` falls in this slice.
    pub events: Vec<E>,
    /// Width of the slice in ticks (typically the runtime's block
    /// size or one tick).
    pub step_ticks: Ticks,
}

/// A clonable, Send-Sync stream query.
///
/// The closure receives the current tick cursor and returns a
/// [`StreamStep`] holding the events that fire in the next slice and
/// the slice width. Statelessness is not required — the closure is
/// boxed and held by an `Arc`, so callers can wrap a `Mutex` or
/// `RwLock` internally.
pub type StreamQuery<E> = Arc<dyn Fn(Ticks) -> StreamStep<E> + Send + Sync>;

/// Sum type over finite event lists and stream-of-events coalgebras.
#[derive(Clone)]
pub enum TimePattern<E: Event> {
    /// Eager finite pattern: every event materialised in memory.
    Finite(Pattern<E>),
    /// Coalgebraic stream: events produced lazily, possibly
    /// indefinitely, by a query function.
    Stream(StreamQuery<E>),
}

impl<E: Event> std::fmt::Debug for TimePattern<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Finite(p) => f.debug_tuple("Finite").field(p).finish(),
            Self::Stream(_) => f.debug_tuple("Stream").field(&"<closure>").finish(),
        }
    }
}

impl<E: Event> TimePattern<E> {
    /// Lift an eager pattern into the sum.
    #[must_use]
    pub const fn finite(p: Pattern<E>) -> Self {
        Self::Finite(p)
    }

    /// Lift a query function into the sum.
    pub fn stream<F>(query: F) -> Self
    where
        F: Fn(Ticks) -> StreamStep<E> + Send + Sync + 'static,
    {
        Self::Stream(Arc::new(query))
    }

    /// Observe the first `horizon` ticks as a finite event list.
    ///
    /// For [`TimePattern::Finite`], returns the contained pattern's
    /// events with `start_tick < horizon` in source order.
    ///
    /// For [`TimePattern::Stream`], drives the query starting at tick
    /// 0 and accumulates `StreamStep::events` until the cursor reaches
    /// or exceeds `horizon`. The accumulator stops if a step reports
    /// `step_ticks <= 0` to prevent non-progress infinite loops.
    #[must_use]
    pub fn take(&self, horizon: Ticks) -> Vec<E> {
        match self {
            Self::Finite(p) => p
                .events()
                .iter()
                .filter(|e| e.start_tick() < horizon)
                .cloned()
                .collect(),
            Self::Stream(q) => {
                let mut out: Vec<E> = Vec::new();
                let mut cursor: Ticks = 0;
                while cursor < horizon {
                    let step = q(cursor);
                    if step.step_ticks <= 0 {
                        break;
                    }
                    for ev in step.events {
                        if ev.start_tick() < horizon {
                            out.push(ev);
                        }
                    }
                    cursor += step.step_ticks;
                }
                out
            }
        }
    }

    /// Whether this is the finite variant.
    #[must_use]
    pub const fn is_finite(&self) -> bool {
        matches!(self, Self::Finite(_))
    }

    /// Whether this is the stream variant.
    #[must_use]
    pub const fn is_stream(&self) -> bool {
        matches!(self, Self::Stream(_))
    }

    /// Project to the finite case, returning the underlying pattern by
    /// reference. Returns `None` for the stream variant; callers that
    /// need a finite snapshot of a stream should call
    /// [`TimePattern::take`] with a chosen horizon.
    #[must_use]
    pub const fn as_finite(&self) -> Option<&Pattern<E>> {
        match self {
            Self::Finite(p) => Some(p),
            Self::Stream(_) => None,
        }
    }
}

/// Trait for combinators that accept either flavour of pattern.
///
/// Implementors:
///
/// * Return `Some(events)` for the finite case (every event in source
///   order; horizon ignored).
/// * Return `Some(events_up_to_horizon)` for the stream case.
/// * Return `None` only if `horizon < 0` (an ill-formed query).
pub trait Patternable<E: Event> {
    /// Realise the pattern up to `horizon` as a finite event list.
    fn realise(&self, horizon: Ticks) -> Option<Vec<E>>;
}

impl<E: Event> Patternable<E> for TimePattern<E> {
    fn realise(&self, horizon: Ticks) -> Option<Vec<E>> {
        if horizon < 0 {
            return None;
        }
        Some(self.take(horizon))
    }
}

impl<E: Event> Patternable<E> for Pattern<E> {
    fn realise(&self, _horizon: Ticks) -> Option<Vec<E>> {
        Some(self.events().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::MidiEvent;
    use crate::ticks::{BAR, QUARTER};

    #[test]
    fn finite_wraps_pattern_and_take_truncates() {
        let evs = vec![
            MidiEvent::new(0, QUARTER, 60, 100, 0).unwrap(),
            MidiEvent::new(QUARTER, QUARTER, 62, 100, 0).unwrap(),
            MidiEvent::new(2 * QUARTER, QUARTER, 64, 100, 0).unwrap(),
            MidiEvent::new(3 * QUARTER, QUARTER, 65, 100, 0).unwrap(),
        ];
        let pat: Pattern<MidiEvent> = Pattern::from_events(evs, "scale");
        let tp = TimePattern::finite(pat);
        // Take first half-bar: only first two events qualify.
        let observed = tp.take(2 * QUARTER);
        assert_eq!(observed.len(), 2);
        assert_eq!(observed[0].pitch, 60);
        assert_eq!(observed[1].pitch, 62);
    }

    #[test]
    fn stream_unfolds_to_finite_prefix() {
        // A stream that emits a quarter-note C every quarter forever.
        let tp: TimePattern<MidiEvent> = TimePattern::stream(|cursor| StreamStep {
            events: vec![MidiEvent::new(cursor, QUARTER, 60, 100, 0).unwrap()],
            step_ticks: QUARTER,
        });
        let observed = tp.take(BAR);
        assert_eq!(observed.len(), 4);
        for (i, e) in observed.iter().enumerate() {
            assert_eq!(e.pitch, 60);
            assert_eq!(e.start_tick, (i as Ticks) * QUARTER);
        }
    }

    #[test]
    fn take_stops_on_non_progressing_step() {
        // A pathological stream that reports zero step_ticks: the
        // accumulator must stop instead of spinning.
        let tp: TimePattern<MidiEvent> = TimePattern::stream(|_| StreamStep {
            events: vec![],
            step_ticks: 0,
        });
        let observed = tp.take(BAR);
        assert!(observed.is_empty());
    }

    #[test]
    fn is_finite_and_is_stream_are_complementary() {
        let pat: Pattern<MidiEvent> = Pattern::empty("e");
        let f = TimePattern::finite(pat);
        assert!(f.is_finite());
        assert!(!f.is_stream());
        let s: TimePattern<MidiEvent> = TimePattern::stream(|_| StreamStep {
            events: vec![],
            step_ticks: QUARTER,
        });
        assert!(!s.is_finite());
        assert!(s.is_stream());
    }

    #[test]
    fn as_finite_projects_finite_and_none_on_stream() {
        let pat: Pattern<MidiEvent> = Pattern::empty("e");
        let f = TimePattern::finite(pat);
        assert!(f.as_finite().is_some());
        let s: TimePattern<MidiEvent> = TimePattern::stream(|_| StreamStep {
            events: vec![],
            step_ticks: QUARTER,
        });
        assert!(s.as_finite().is_none());
    }

    #[test]
    fn patternable_for_pattern_returns_all_events() {
        let evs = vec![MidiEvent::new(0, QUARTER, 60, 100, 0).unwrap()];
        let pat: Pattern<MidiEvent> = Pattern::from_events(evs, "p");
        let realised = <Pattern<MidiEvent> as Patternable<MidiEvent>>::realise(&pat, BAR).unwrap();
        assert_eq!(realised.len(), 1);
    }

    #[test]
    fn patternable_for_time_pattern_dispatches_correctly() {
        let pat: Pattern<MidiEvent> =
            Pattern::from_events([MidiEvent::new(0, QUARTER, 60, 100, 0).unwrap()], "p");
        let tp = TimePattern::finite(pat);
        let r =
            <TimePattern<MidiEvent> as Patternable<MidiEvent>>::realise(&tp, BAR).unwrap();
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn negative_horizon_rejected_by_patternable() {
        let tp: TimePattern<MidiEvent> = TimePattern::finite(Pattern::empty("x"));
        let r = <TimePattern<MidiEvent> as Patternable<MidiEvent>>::realise(&tp, -1);
        assert!(r.is_none());
    }
}
