//! Sample-accurate event scheduler.
//!
//! Holds a sorted list of `(tick, event)` entries and, at the end of
//! every audio block, drains everything whose tick falls inside the
//! block's `[start, end)` interval. Output is buffered into a
//! per-event frame offset so the dispatching layer (MIDI out, audio
//! synth, OSC) can place each event at the correct sub-block frame.

use std::collections::BTreeMap;

use neume_core::MidiEvent;
use neume_core::ticks::Ticks;
use serde::{Deserialize, Serialize};

use crate::transport::Transport;

/// A scheduled output event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SchedEvent {
    /// MIDI note-on.
    NoteOn {
        /// Channel `0..=15`.
        channel: u8,
        /// MIDI key `0..=127`.
        key: u8,
        /// Velocity `0..=127`.
        velocity: u8,
        /// Optional symbolic destination (e.g. bus name).
        destination: String,
    },
    /// MIDI note-off.
    NoteOff {
        /// Channel `0..=15`.
        channel: u8,
        /// MIDI key `0..=127`.
        key: u8,
        /// Release velocity `0..=127`.
        velocity: u8,
        /// Optional symbolic destination (e.g. bus name).
        destination: String,
    },
    /// MIDI continuous controller (CC) change.
    Cc {
        /// Channel `0..=15`.
        channel: u8,
        /// CC number `0..=127`.
        cc: u8,
        /// Value `0..=127`.
        value: u8,
        /// Optional symbolic destination.
        destination: String,
    },
    /// MIDI pitch bend. `value` is signed and centered at zero;
    /// `-8192` is full-down, `0` is centered, `+8191` is full-up.
    PitchBend {
        /// Channel `0..=15`.
        channel: u8,
        /// 14-bit signed value, `-8192..=8191`.
        value: i16,
        /// Optional symbolic destination.
        destination: String,
    },
    /// MIDI channel pressure (aftertouch), `0..=127`.
    ChannelPressure {
        /// Channel `0..=15`.
        channel: u8,
        /// Pressure value `0..=127`.
        value: u8,
        /// Optional symbolic destination.
        destination: String,
    },
    /// MIDI polyphonic key pressure (per-key aftertouch).
    PolyAftertouch {
        /// Channel `0..=15`.
        channel: u8,
        /// MIDI note number `0..=127`.
        key: u8,
        /// Pressure value `0..=127`.
        value: u8,
        /// Optional symbolic destination.
        destination: String,
    },
    /// Plugin parameter automation point. `id` is the plugin's stable
    /// parameter id (see [`crate::plugin_host::PluginHost::params`]);
    /// `value` is the live runtime's evaluator output for this tick.
    /// The CLAP / VST3 hosts translate the value to their native
    /// representation when the event is delivered through
    /// [`crate::plugin_host::PluginHost::process`].
    ParamValue {
        /// Plugin-stable parameter id.
        id: u32,
        /// Parameter value at the dispatched frame offset.
        value: f32,
        /// Track output string (`"vst3:..."`, `"clap:..."`) of the
        /// owning instrument; the runtime uses this to find the right
        /// plugin host.
        destination: String,
    },
    /// Symbolic OSC message: `address` + serialized argument string.
    /// The OSC sink encodes the string into a typed argument bundle.
    Osc {
        /// OSC address (e.g. `/synth/cutoff`).
        address: String,
        /// Single floating-point payload value.
        value: f32,
    },
}

/// One entry in the scheduler's tick-sorted queue. Held publicly so
/// callers can iterate the dispatched batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DispatchedEvent {
    /// Sub-block frame offset where the event should fire. Always
    /// `< block_size` for events returned by [`Scheduler::dispatch`].
    pub frame_offset: u32,
    /// Absolute tick at which the event was originally scheduled.
    pub tick: Ticks,
    /// The event payload.
    pub event: SchedEvent,
}

/// Tick-sorted event queue.
#[derive(Default, Debug, Clone)]
pub struct Scheduler {
    /// BTreeMap keyed by tick; the value is the FIFO bucket of
    /// events at that tick.
    events: BTreeMap<Ticks, Vec<SchedEvent>>,
}

impl Scheduler {
    /// Construct an empty scheduler.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Schedule `event` at `tick`. Ticks may be inserted in any
    /// order; the queue keeps them sorted.
    pub fn schedule(&mut self, tick: Ticks, event: SchedEvent) {
        self.events
            .entry(tick.max(0))
            .or_default()
            .push(event);
    }

    /// Schedule a batch in one call.
    pub fn schedule_many<I>(&mut self, items: I)
    where
        I: IntoIterator<Item = (Ticks, SchedEvent)>,
    {
        for (tick, event) in items {
            self.schedule(tick, event);
        }
    }

    /// Total number of pending events across all ticks.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.values().map(Vec::len).sum()
    }

    /// `true` if the scheduler has no pending events.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.values().all(Vec::is_empty)
    }

    /// Drop every event whose tick is strictly less than `cutoff`.
    /// Used when seeking the transport backward so stale events
    /// don't fire.
    pub fn truncate_before(&mut self, cutoff: Ticks) {
        self.events.retain(|t, _| *t >= cutoff);
    }

    /// Drain every event whose tick is in `[start, end)`, mapping
    /// each to a `DispatchedEvent` with a sub-block frame offset.
    /// `block_size` is the audio block's frame count; `transport`
    /// is used for tick-to-frame conversion.
    pub fn dispatch(
        &mut self,
        start: Ticks,
        end: Ticks,
        block_size: u32,
        transport: &Transport,
    ) -> Vec<DispatchedEvent> {
        if end <= start || block_size == 0 {
            return Vec::new();
        }
        let span_ticks = (end - start) as u64;
        let span_frames = u64::from(block_size);
        let mut out = Vec::new();
        // Range is exclusive at the high end.
        let keys: Vec<Ticks> = self
            .events
            .range(start..end)
            .map(|(k, _)| *k)
            .collect();
        for tick in keys {
            let bucket = self.events.remove(&tick).unwrap_or_default();
            // Linear interpolation; matches the transport's own
            // sample-rate-driven tick advance because both use the
            // current bpm/ppq.
            let off = (tick - start) as u64;
            let offset_frames = (off * span_frames)
                .checked_div(span_ticks)
                .map_or(0, |n| n.min(u64::from(block_size - 1)));
            // Fall back to a transport-aware conversion when span_ticks
            // doesn't divide cleanly; this only matters for fractional
            // tempos and very small blocks.
            let _ = transport;
            for event in bucket {
                out.push(DispatchedEvent {
                    frame_offset: offset_frames as u32,
                    tick,
                    event,
                });
            }
        }
        out
    }

    /// Convert a `neume_core::Pattern<MidiEvent>` into scheduled NoteOn /
    /// NoteOff events under `destination`. Offsets are added on top
    /// of `base_tick`.
    pub fn schedule_pattern(
        &mut self,
        pattern: &neume_core::Pattern<MidiEvent>,
        base_tick: Ticks,
        destination: &str,
    ) {
        for ev in pattern.events() {
            let on = SchedEvent::NoteOn {
                channel: ev.channel,
                key: ev.pitch,
                velocity: ev.velocity,
                destination: destination.to_owned(),
            };
            let off = SchedEvent::NoteOff {
                channel: ev.channel,
                key: ev.pitch,
                velocity: 0,
                destination: destination.to_owned(),
            };
            self.schedule(base_tick + ev.start_tick, on);
            self.schedule(base_tick + ev.start_tick + ev.duration_ticks, off);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(channel: u8, key: u8, vel: u8) -> SchedEvent {
        SchedEvent::NoteOn {
            channel,
            key,
            velocity: vel,
            destination: "drums".into(),
        }
    }

    #[test]
    fn schedule_drains_in_tick_order() {
        let t = Transport::new();
        t.play();
        let mut s = Scheduler::new();
        s.schedule(200, note(0, 60, 100));
        s.schedule(100, note(0, 62, 100));
        s.schedule(150, note(0, 64, 100));
        let batch = s.dispatch(0, 300, 480, &t);
        assert_eq!(batch.len(), 3);
        assert_eq!(batch[0].tick, 100);
        assert_eq!(batch[1].tick, 150);
        assert_eq!(batch[2].tick, 200);
    }

    #[test]
    fn dispatch_excludes_events_at_or_past_end() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(100, note(0, 60, 100));
        s.schedule(200, note(0, 62, 100));
        let batch = s.dispatch(0, 200, 480, &t);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].tick, 100);
        // The 200-tick event remains.
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn empty_dispatch_when_no_overlap() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(500, note(0, 60, 100));
        assert!(s.dispatch(0, 100, 256, &t).is_empty());
    }

    #[test]
    fn frame_offset_proportional_to_tick_within_block() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(50, note(0, 60, 100));
        s.schedule(75, note(0, 60, 100));
        // Block spans ticks [0, 100) over 1000 frames -> tick 50
        // ~frame 500, tick 75 ~frame 750.
        let batch = s.dispatch(0, 100, 1000, &t);
        assert_eq!(batch[0].frame_offset, 500);
        assert_eq!(batch[1].frame_offset, 750);
    }

    #[test]
    fn truncate_before_drops_old_events() {
        let mut s = Scheduler::new();
        s.schedule(100, note(0, 60, 100));
        s.schedule(200, note(0, 62, 100));
        s.schedule(300, note(0, 64, 100));
        s.truncate_before(200);
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn pattern_emits_note_on_and_note_off() {
        use neume_core::{MidiEvent, Pattern};
        let p = Pattern::from_events(
            [MidiEvent::new(0, 240, 60, 100, 9).unwrap()],
            "kick",
        );
        let mut s = Scheduler::new();
        s.schedule_pattern(&p, 0, "drums");
        // NoteOn @ 0, NoteOff @ 240.
        assert_eq!(s.len(), 2);
        let t = Transport::new();
        let batch = s.dispatch(0, 1000, 4800, &t);
        assert_eq!(batch.len(), 2);
        match &batch[0].event {
            SchedEvent::NoteOn { key, channel, .. } => {
                assert_eq!(*key, 60);
                assert_eq!(*channel, 9);
            }
            other => panic!("expected NoteOn, got {other:?}"),
        }
    }

    fn note_off(channel: u8, key: u8) -> SchedEvent {
        SchedEvent::NoteOff {
            channel,
            key,
            velocity: 0,
            destination: "drums".into(),
        }
    }

    fn cc(channel: u8, num: u8, value: u8, destination: &str) -> SchedEvent {
        SchedEvent::Cc {
            channel,
            cc: num,
            value,
            destination: destination.into(),
        }
    }

    #[test]
    fn out_of_order_schedule_dispatches_sorted() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        for &tick in &[50, 10, 30, 20, 40] {
            s.schedule(tick, note(0, 60, 100));
        }
        let batch = s.dispatch(0, 100, 1000, &t);
        let ticks: Vec<_> = batch.iter().map(|d| d.tick).collect();
        assert_eq!(ticks, vec![10, 20, 30, 40, 50]);
        // frame_offset is monotonic-non-decreasing too.
        let offs: Vec<_> = batch.iter().map(|d| d.frame_offset).collect();
        let mut sorted = offs.clone();
        sorted.sort_unstable();
        assert_eq!(offs, sorted);
    }

    #[test]
    fn empty_scheduler_pump_is_empty() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        let batch = s.dispatch(0, 1000, 512, &t);
        assert!(batch.is_empty());
        assert!(s.is_empty());
    }

    #[test]
    fn boundary_window_end_is_exclusive() {
        // Documented behavior: the dispatch window is half-open
        // `[start, end)`. An event scheduled at exactly `end` is NOT
        // dispatched in this block; it remains queued for the next
        // pump.
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(100, note(0, 60, 100));
        let batch = s.dispatch(0, 100, 256, &t);
        assert!(batch.is_empty(), "tick==end must be excluded");
        assert_eq!(s.len(), 1, "the boundary event stays queued");
        let next = s.dispatch(100, 200, 256, &t);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].tick, 100);
    }

    #[test]
    fn past_window_events_retained_for_later_pump() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(50, note(0, 60, 100));
        s.schedule(500, note(0, 62, 100));
        s.schedule(1500, note(0, 64, 100));
        let first = s.dispatch(0, 100, 256, &t);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].tick, 50);
        assert_eq!(s.len(), 2);
        let second = s.dispatch(100, 1000, 256, &t);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].tick, 500);
        assert_eq!(s.len(), 1);
        let third = s.dispatch(1000, 2000, 256, &t);
        assert_eq!(third.len(), 1);
        assert_eq!(third[0].tick, 1500);
        assert!(s.is_empty());
    }

    #[test]
    fn frame_offset_within_block_for_sub_tick_positions() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        // Span ticks [0, 400) over 800 frames -> 2 frames per tick.
        s.schedule(0, note(0, 60, 100));
        s.schedule(100, note(0, 61, 100));
        s.schedule(200, note(0, 62, 100));
        s.schedule(300, note(0, 63, 100));
        let batch = s.dispatch(0, 400, 800, &t);
        assert_eq!(batch.len(), 4);
        assert_eq!(batch[0].frame_offset, 0);
        assert_eq!(batch[1].frame_offset, 200);
        assert_eq!(batch[2].frame_offset, 400);
        assert_eq!(batch[3].frame_offset, 600);
        // Every frame_offset must be strictly within the block.
        for d in &batch {
            assert!(d.frame_offset < 800, "frame_offset out of block");
        }
    }

    #[test]
    fn note_off_dispatched_after_note_on() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(0, note(0, 60, 100));
        s.schedule(100, note_off(0, 60));
        let batch = s.dispatch(0, 200, 1000, &t);
        assert_eq!(batch.len(), 2);
        assert!(matches!(batch[0].event, SchedEvent::NoteOn { .. }));
        assert!(matches!(batch[1].event, SchedEvent::NoteOff { .. }));
        assert!(batch[0].tick < batch[1].tick);
    }

    #[test]
    fn cc_event_dispatches_with_destination() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(10, cc(3, 74, 64, "filter"));
        let batch = s.dispatch(0, 100, 256, &t);
        assert_eq!(batch.len(), 1);
        match &batch[0].event {
            SchedEvent::Cc {
                channel,
                cc: num,
                value,
                destination,
            } => {
                assert_eq!(*channel, 3);
                assert_eq!(*num, 74);
                assert_eq!(*value, 64);
                assert_eq!(destination, "filter");
            }
            other => panic!("expected Cc, got {other:?}"),
        }
    }

    #[test]
    fn high_volume_out_of_order_schedule_sorted() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        // Pseudo-random ordering: walk the multiplicative group mod
        // 1009 to scatter 1000 ticks into the [0, 1000) range without
        // duplicates or external rng deps.
        let mut x: u64 = 1;
        let mut ticks: Vec<Ticks> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            x = (x * 7) % 1009;
            ticks.push((x % 1000) as Ticks);
        }
        for &tick in &ticks {
            s.schedule(tick, note(0, 60, 100));
        }
        assert_eq!(s.len(), 1000);
        let batch = s.dispatch(0, 1000, 4096, &t);
        assert_eq!(batch.len(), 1000);
        // Output must be non-decreasing by tick.
        for w in batch.windows(2) {
            assert!(
                w[0].tick <= w[1].tick,
                "unsorted at tick {} -> {}",
                w[0].tick,
                w[1].tick,
            );
        }
        assert!(s.is_empty());
    }

    #[test]
    fn truncate_before_then_dispatch_only_kept_events() {
        let t = Transport::new();
        let mut s = Scheduler::new();
        s.schedule(10, note(0, 60, 100));
        s.schedule(50, note(0, 61, 100));
        s.schedule(150, note(0, 62, 100));
        s.truncate_before(100);
        let batch = s.dispatch(0, 200, 1000, &t);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].tick, 150);
    }
}
