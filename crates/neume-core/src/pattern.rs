//! A sequence of events with composable, immutable transformations.
//!
//! `Pattern<E>` is generic over any concrete [`Event`] type. Generic
//! operations (shift, merge, strip, filter, map, repeat, windowing) live on
//! `Pattern<E>`; event-type-specific operations (e.g. MIDI pitch
//! transposition or channel routing) live as inherent methods on
//! `Pattern<MidiEvent>` etc.

use serde::{Deserialize, Serialize};

use crate::event::{Event, MidiEvent};
use crate::ticks::{BAR, Ticks};

/// A sequence of events with composable transformations.
///
/// Every transformation method returns a new [`Pattern`]; the receiver is
/// never mutated. Events are stored sorted by `start_tick`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "E: Event", deserialize = "E: Event"))]
pub struct Pattern<E: Event> {
    events: Vec<E>,
    /// Free-form name; surfaces in MIDI track names and diagnostics.
    pub name: String,
}

impl<E: Event> Default for Pattern<E> {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            name: String::new(),
        }
    }
}

impl<E: Event> Pattern<E> {
    /// Construct an empty pattern with the given name.
    pub fn empty(name: impl Into<String>) -> Self {
        Self {
            events: Vec::new(),
            name: name.into(),
        }
    }

    /// Construct a pattern from an iterator of events; the result is
    /// sorted by `start_tick`.
    pub fn from_events<I>(events: I, name: impl Into<String>) -> Self
    where
        I: IntoIterator<Item = E>,
    {
        let mut v: Vec<E> = events.into_iter().collect();
        v.sort_by_key(Event::start_tick);
        Self {
            events: v,
            name: name.into(),
        }
    }

    /// Read-only view of the events.
    pub fn events(&self) -> &[E] {
        &self.events
    }

    /// Number of events.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// `true` iff the pattern has no events.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Return a new pattern with every event shifted by `ticks`.
    #[must_use]
    pub fn shift(&self, ticks: Ticks) -> Self {
        Self {
            events: self.events.iter().map(|e| e.shift(ticks)).collect(),
            name: self.name.clone(),
        }
    }

    /// Merge with another pattern, keeping events sorted.
    #[must_use]
    pub fn merge(&self, other: &Self) -> Self {
        let mut merged: Vec<E> = Vec::with_capacity(self.events.len() + other.events.len());
        merged.extend(self.events.iter().cloned());
        merged.extend(other.events.iter().cloned());
        merged.sort_by_key(Event::start_tick);
        let name = if self.name.is_empty() {
            other.name.clone()
        } else {
            self.name.clone()
        };
        Self {
            events: merged,
            name,
        }
    }

    /// Return a new pattern with events in `[start_tick, end_tick)` removed.
    #[must_use]
    pub fn strip(&self, start_tick: Ticks, end_tick: Ticks) -> Self {
        Self {
            events: self
                .events
                .iter()
                .cloned()
                .filter(|e| !(start_tick <= e.start_tick() && e.start_tick() < end_tick))
                .collect(),
            name: self.name.clone(),
        }
    }

    /// Return a new pattern containing only events satisfying `predicate`.
    #[must_use]
    pub fn filter<P>(&self, predicate: P) -> Self
    where
        P: Fn(&E) -> bool,
    {
        Self {
            events: self
                .events
                .iter()
                .cloned()
                .filter(|e| predicate(e))
                .collect(),
            name: self.name.clone(),
        }
    }

    /// Return a new pattern after applying `f` to every event; result is sorted.
    #[must_use]
    pub fn map<F>(&self, f: F) -> Self
    where
        F: Fn(E) -> E,
    {
        let mut v: Vec<E> = self.events.iter().cloned().map(f).collect();
        v.sort_by_key(Event::start_tick);
        Self {
            events: v,
            name: self.name.clone(),
        }
    }

    /// Repeat this pattern `times` times spaced by `period_ticks`.
    #[must_use]
    pub fn repeat(&self, times: u32, period_ticks: Ticks) -> Self {
        if times == 0 {
            return Self::empty(self.name.clone());
        }
        let mut out: Vec<E> = Vec::with_capacity(self.events.len() * times as usize);
        for i in 0..times {
            let offset = i64::from(i) * period_ticks;
            out.extend(self.events.iter().map(|e| e.shift(offset)));
        }
        Self {
            events: out,
            name: self.name.clone(),
        }
    }

    /// Tick position immediately after the last event ends; 0 on empty.
    pub fn duration_ticks(&self) -> Ticks {
        self.events.iter().map(Event::end_tick).max().unwrap_or(0)
    }

    /// Approximate length in 4/4 bars.
    pub fn duration_bars(&self) -> f64 {
        self.duration_ticks() as f64 / BAR as f64
    }

    /// Events per bar over the pattern's duration; 0 on empty.
    pub fn density(&self) -> f64 {
        let bars = self.duration_bars();
        if bars == 0.0 {
            0.0
        } else {
            self.events.len() as f64 / bars
        }
    }
}

// ---------------------------------------------------------------------------
// MIDI-specific inherent methods on Pattern<MidiEvent>.
//
// These operations refer to MIDI-specific fields (pitch, channel) and
// therefore live on the specialised inherent impl rather than on the
// generic Pattern<E>.
// ---------------------------------------------------------------------------

impl Pattern<MidiEvent> {
    /// Return a new pattern with every pitch transposed by `semitones`.
    #[must_use]
    pub fn transpose(&self, semitones: i32) -> Self {
        Self {
            events: self.events.iter().map(|e| e.transpose(semitones)).collect(),
            name: self.name.clone(),
        }
    }

    /// Return a new pattern with every event rerouted to `channel`.
    #[must_use]
    pub fn with_channel(&self, channel: u8) -> Self {
        Self {
            events: self
                .events
                .iter()
                .map(|e| e.with_channel(channel))
                .collect(),
            name: self.name.clone(),
        }
    }

    /// Return events whose start lies in `[start_tick, end_tick)`.
    ///
    /// When `loop_length_ticks` is `Some(n)` with `n > 0`, the pattern is
    /// treated as an endlessly repeating loop of length `n` and every
    /// emitted event has its `start_tick` shifted into the absolute
    /// timeline. (MIDI-specific because the absolute-tick rewrite uses
    /// [`MidiEvent::new_unchecked`] to construct events; the generic case
    /// uses [`Pattern::shift`] over a sliding window.)
    pub fn events_in(
        &self,
        start_tick: Ticks,
        end_tick: Ticks,
        loop_length_ticks: Option<Ticks>,
    ) -> Vec<MidiEvent> {
        match loop_length_ticks {
            None | Some(0) | Some(..=-1) => self
                .events
                .iter()
                .copied()
                .filter(|e| start_tick <= e.start_tick && e.start_tick < end_tick)
                .collect(),
            Some(loop_len) => {
                let mut out = Vec::new();
                let mut cur = start_tick;
                while cur < end_tick {
                    let cycle_index = cur.div_euclid(loop_len);
                    let cycle_start = cycle_index * loop_len;
                    let local_start = cur - cycle_start;
                    let local_end = loop_len.min(end_tick - cycle_start);
                    for ev in &self.events {
                        if local_start <= ev.start_tick && ev.start_tick < local_end {
                            out.push(MidiEvent::new_unchecked(
                                ev.start_tick + cycle_start,
                                ev.duration_ticks,
                                ev.pitch,
                                ev.velocity,
                                ev.channel,
                            ));
                        }
                    }
                    cur = cycle_start + loop_len;
                }
                out
            }
        }
    }
}

impl<E: Event> std::ops::Add for Pattern<E> {
    type Output = Pattern<E>;

    /// Parallel overlay via [`Pattern::merge`]: events from both patterns
    /// are kept at their absolute ticks and sorted together. `other` is
    /// not shifted to play after `self`; the two are layered, not joined
    /// end to end.
    fn add(self, other: Pattern<E>) -> Pattern<E> {
        self.merge(&other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: Ticks, p: u8) -> MidiEvent {
        MidiEvent::new(t, 240, p, 100, 0).unwrap()
    }

    #[test]
    fn from_events_sorts_by_start_tick() {
        let p: Pattern<MidiEvent> =
            Pattern::from_events([ev(200, 60), ev(0, 64), ev(100, 62)], "p");
        let starts: Vec<_> = p.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 100, 200]);
    }

    #[test]
    fn shift_translates_uniformly() {
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60), ev(100, 62)], "p").shift(50);
        assert_eq!(p.events()[0].start_tick, 50);
        assert_eq!(p.events()[1].start_tick, 150);
    }

    #[test]
    fn transpose_clamps_each_event() {
        let p: Pattern<MidiEvent> =
            Pattern::from_events([ev(0, 60), ev(100, 120)], "p").transpose(20);
        assert_eq!(p.events()[0].pitch, 80);
        assert_eq!(p.events()[1].pitch, 127);
    }

    #[test]
    fn merge_keeps_sorted_order() {
        let a: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60), ev(200, 62)], "a");
        let b: Pattern<MidiEvent> = Pattern::from_events([ev(100, 64)], "b");
        let m = a.merge(&b);
        let starts: Vec<_> = m.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 100, 200]);
    }

    // Monoid laws for (merge, empty("")). The identity is empty("") and not
    // empty(name), because merge selects the first non-empty name: an empty
    // receiver adopts the other pattern's name, so only an empty-named empty
    // pattern leaves the operand's name untouched.
    #[test]
    fn merge_left_identity() {
        let p: Pattern<MidiEvent> =
            Pattern::from_events([ev(0, 60), ev(100, 62), ev(200, 64)], "p");
        let id: Pattern<MidiEvent> = Pattern::empty("");
        let m = id.merge(&p);
        assert_eq!(m.events(), p.events());
        assert_eq!(m.name, p.name);
    }

    #[test]
    fn merge_right_identity() {
        let p: Pattern<MidiEvent> =
            Pattern::from_events([ev(0, 60), ev(100, 62), ev(200, 64)], "p");
        let id: Pattern<MidiEvent> = Pattern::empty("");
        let m = p.merge(&id);
        assert_eq!(m.events(), p.events());
        assert_eq!(m.name, p.name);
    }

    #[test]
    fn merge_is_associative() {
        // Events at distinct ticks (0, 100, 200) and at a tick coincident
        // across operands (300) so the sort-stability path is exercised.
        let a: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60), ev(300, 70)], "a");
        let b: Pattern<MidiEvent> = Pattern::from_events([ev(100, 62), ev(300, 71)], "b");
        let c: Pattern<MidiEvent> = Pattern::from_events([ev(200, 64), ev(300, 72)], "c");
        let left = a.merge(&b).merge(&c);
        let right = a.merge(&b.merge(&c));
        assert_eq!(left.events(), right.events());
    }

    #[test]
    fn merge_at_coincident_ticks_is_stable() {
        // merge concatenates self then other, then stable-sorts by start_tick,
        // so events sharing a tick keep the self-before-other order.
        let a: Pattern<MidiEvent> = Pattern::from_events([ev(100, 60)], "a");
        let b: Pattern<MidiEvent> = Pattern::from_events([ev(100, 61)], "b");
        let m = a.merge(&b);
        let pitches: Vec<_> = m.events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![60, 61]);
    }

    #[test]
    fn repeat_zero_times_yields_empty() {
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60)], "p").repeat(0, BAR);
        assert!(p.is_empty());
    }

    #[test]
    fn repeat_offsets_each_cycle_by_period() {
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60)], "p").repeat(3, 480);
        let starts: Vec<_> = p.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 480, 960]);
    }

    #[test]
    fn events_in_window_respects_half_open() {
        let p: Pattern<MidiEvent> =
            Pattern::from_events([ev(0, 60), ev(100, 62), ev(200, 64)], "p");
        let win = p.events_in(0, 100, None);
        assert_eq!(win.len(), 1);
        assert_eq!(win[0].start_tick, 0);
    }

    #[test]
    fn events_in_loop_unrolls_into_absolute_time() {
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60), ev(240, 62)], "p");
        let win = p.events_in(0, 960, Some(480));
        let starts: Vec<_> = win.iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 240, 480, 720]);
    }

    #[test]
    fn density_is_zero_on_empty() {
        let d = Pattern::<MidiEvent>::empty("").density();
        assert!(d.abs() < f64::EPSILON);
    }

    use proptest::prelude::*;

    fn events_strategy() -> impl Strategy<Value = Vec<(Ticks, u8)>> {
        // Ticks include coincident values (the 0..600 range with up to
        // eight events makes collisions likely) so the stable-sort tie
        // path in `merge` is exercised, not just the distinct-tick path.
        prop::collection::vec((0_i64..600, 0_u8..=127), 0..8)
    }

    fn pattern_from(raw: &[(Ticks, u8)], name: &str) -> Pattern<MidiEvent> {
        Pattern::from_events(raw.iter().map(|(t, p)| ev(*t, *p)), name)
    }

    proptest! {
        /// `(merge, empty(""))` is a monoid on `Pattern`: `merge` is
        /// associative in event sequence over arbitrary event
        /// multisets, including coincident-tick collisions where the
        /// concatenate-then-stable-sort order must agree on both
        /// bracketings.
        #[test]
        fn merge_is_associative_prop(
            av in events_strategy(),
            bv in events_strategy(),
            cv in events_strategy(),
        ) {
            let a = pattern_from(&av, "a");
            let b = pattern_from(&bv, "b");
            let c = pattern_from(&cv, "c");
            let left = a.merge(&b).merge(&c);
            let right = a.merge(&b.merge(&c));
            prop_assert_eq!(left.events(), right.events());
        }

        /// `empty("")` is a two-sided identity for `merge`: it leaves
        /// both the event sequence and the operand's name untouched.
        #[test]
        fn merge_empty_is_identity_prop(pv in events_strategy()) {
            let p = pattern_from(&pv, "p");
            let id: Pattern<MidiEvent> = Pattern::empty("");
            let left = id.merge(&p);
            let right = p.merge(&id);
            prop_assert_eq!(left.events(), p.events());
            prop_assert_eq!(right.events(), p.events());
            prop_assert_eq!(left.name.as_str(), "p");
            prop_assert_eq!(right.name.as_str(), "p");
        }
    }
}
