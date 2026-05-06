//! A sequence of events with composable, immutable transformations.

use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::ticks::{BAR, Ticks};

/// A sequence of MIDI events with composable transformations.
///
/// Every transformation method returns a new [`Pattern`]; the receiver
/// is never mutated. Events are stored sorted by `start_tick`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    events: Vec<Event>,
    /// Free-form name; surfaces in MIDI track names and diagnostics.
    pub name: String,
}

impl Pattern {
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
        I: IntoIterator<Item = Event>,
    {
        let mut v: Vec<Event> = events.into_iter().collect();
        v.sort_by_key(|e| e.start_tick);
        Self {
            events: v,
            name: name.into(),
        }
    }

    /// Read-only view of the events.
    pub fn events(&self) -> &[Event] {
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

    /// Merge with another pattern, keeping events sorted.
    #[must_use]
    pub fn merge(&self, other: &Self) -> Self {
        let mut merged: Vec<Event> = Vec::with_capacity(self.events.len() + other.events.len());
        merged.extend(self.events.iter().copied());
        merged.extend(other.events.iter().copied());
        merged.sort_by_key(|e| e.start_tick);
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
                .copied()
                .filter(|e| !(start_tick <= e.start_tick && e.start_tick < end_tick))
                .collect(),
            name: self.name.clone(),
        }
    }

    /// Return a new pattern containing only events satisfying `predicate`.
    #[must_use]
    pub fn filter<P>(&self, predicate: P) -> Self
    where
        P: Fn(&Event) -> bool,
    {
        Self {
            events: self
                .events
                .iter()
                .copied()
                .filter(|e| predicate(e))
                .collect(),
            name: self.name.clone(),
        }
    }

    /// Return a new pattern after applying `f` to every event; result is sorted.
    #[must_use]
    pub fn map<F>(&self, f: F) -> Self
    where
        F: Fn(Event) -> Event,
    {
        let mut v: Vec<Event> = self.events.iter().copied().map(f).collect();
        v.sort_by_key(|e| e.start_tick);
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
        let mut out: Vec<Event> = Vec::with_capacity(self.events.len() * times as usize);
        for i in 0..times {
            let offset = i64::from(i) * period_ticks;
            out.extend(self.events.iter().map(|e| e.shift(offset)));
        }
        Self {
            events: out,
            name: self.name.clone(),
        }
    }

    /// Return events whose start lies in `[start_tick, end_tick)`.
    ///
    /// When `loop_length_ticks` is `Some(n)` with `n > 0`, the pattern
    /// is treated as an endlessly repeating loop of length `n` and
    /// every emitted event has its `start_tick` shifted into the
    /// absolute timeline.
    pub fn events_in(
        &self,
        start_tick: Ticks,
        end_tick: Ticks,
        loop_length_ticks: Option<Ticks>,
    ) -> Vec<Event> {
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
                            out.push(Event::new_unchecked(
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

    /// Tick position immediately after the last event ends; 0 on empty.
    pub fn duration_ticks(&self) -> Ticks {
        self.events.iter().map(|e| e.end_tick()).max().unwrap_or(0)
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

impl std::ops::Add for Pattern {
    type Output = Pattern;

    /// Pattern concatenation; events are interleaved by tick.
    fn add(self, other: Pattern) -> Pattern {
        self.merge(&other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: Ticks, p: u8) -> Event {
        Event::new(t, 240, p, 100, 0).unwrap()
    }

    #[test]
    fn from_events_sorts_by_start_tick() {
        let p = Pattern::from_events([ev(200, 60), ev(0, 64), ev(100, 62)], "p");
        let starts: Vec<_> = p.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 100, 200]);
    }

    #[test]
    fn shift_translates_uniformly() {
        let p = Pattern::from_events([ev(0, 60), ev(100, 62)], "p").shift(50);
        assert_eq!(p.events()[0].start_tick, 50);
        assert_eq!(p.events()[1].start_tick, 150);
    }

    #[test]
    fn transpose_clamps_each_event() {
        let p = Pattern::from_events([ev(0, 60), ev(100, 120)], "p").transpose(20);
        assert_eq!(p.events()[0].pitch, 80);
        assert_eq!(p.events()[1].pitch, 127);
    }

    #[test]
    fn merge_keeps_sorted_order() {
        let a = Pattern::from_events([ev(0, 60), ev(200, 62)], "a");
        let b = Pattern::from_events([ev(100, 64)], "b");
        let m = a.merge(&b);
        let starts: Vec<_> = m.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 100, 200]);
    }

    #[test]
    fn repeat_zero_times_yields_empty() {
        let p = Pattern::from_events([ev(0, 60)], "p").repeat(0, BAR);
        assert!(p.is_empty());
    }

    #[test]
    fn repeat_offsets_each_cycle_by_period() {
        let p = Pattern::from_events([ev(0, 60)], "p").repeat(3, 480);
        let starts: Vec<_> = p.events().iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 480, 960]);
    }

    #[test]
    fn events_in_window_respects_half_open() {
        let p = Pattern::from_events([ev(0, 60), ev(100, 62), ev(200, 64)], "p");
        let win = p.events_in(0, 100, None);
        assert_eq!(win.len(), 1);
        assert_eq!(win[0].start_tick, 0);
    }

    #[test]
    fn events_in_loop_unrolls_into_absolute_time() {
        let p = Pattern::from_events([ev(0, 60), ev(240, 62)], "p");
        let win = p.events_in(0, 960, Some(480));
        let starts: Vec<_> = win.iter().map(|e| e.start_tick).collect();
        assert_eq!(starts, vec![0, 240, 480, 720]);
    }

    #[test]
    fn density_is_zero_on_empty() {
        let d = Pattern::empty("").density();
        assert!(d.abs() < f64::EPSILON);
    }
}
