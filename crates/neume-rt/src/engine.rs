//! High-level real-time engine: transport + scheduler + sinks.
//!
//! [`Engine`] owns a [`Transport`], a [`Scheduler`], and any number
//! of MIDI / OSC sinks. The engine is driven by an audio callback
//! (or, equivalently, a tick-driver thread for headless setups).
//! Every block:
//!
//! 1. `transport.advance(block_size)` returns `[start_tick,
//!    end_tick)`.
//! 2. `scheduler.dispatch(start, end, block_size, &transport)`
//!    drains events whose tick falls in the block.
//! 3. Each dispatched event is routed to the matching sink type,
//!    stamped with its sub-block frame offset.

use std::sync::Mutex;

use neume_core::ticks::Ticks;
use rosc::OscMessage;

use crate::midi_out::{MidiMessage, MidiSink};
use crate::osc_out::OscSink;
use crate::scheduler::{DispatchedEvent, SchedEvent, Scheduler};
use crate::transport::Transport;

/// One configured engine instance. Cheaply cloneable since the
/// underlying transport, scheduler, and sinks are all shared.
pub struct Engine {
    transport: Transport,
    scheduler: Mutex<Scheduler>,
    midi: Option<MidiSink>,
    osc: Vec<OscSink>,
}

/// Errors raised when constructing the engine.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// MIDI subsystem error.
    #[error(transparent)]
    Midi(#[from] crate::midi_out::MidiError),
    /// OSC subsystem error.
    #[error(transparent)]
    Osc(#[from] crate::osc_out::OscError),
}

impl Engine {
    /// Construct an engine with the given transport. No sinks are
    /// opened yet; use [`with_midi`] / [`with_osc`] to attach them.
    #[must_use]
    pub fn new(transport: Transport) -> Self {
        Self {
            transport,
            scheduler: Mutex::new(Scheduler::new()),
            midi: None,
            osc: Vec::new(),
        }
    }

    /// Attach a MIDI sink to the engine. Replaces any previously
    /// attached sink.
    pub fn with_midi(mut self, sink: MidiSink) -> Self {
        self.midi = Some(sink);
        self
    }

    /// Attach an OSC sink to the engine. Multiple OSC sinks are
    /// fanned out per dispatched event.
    pub fn with_osc(mut self, sink: OscSink) -> Self {
        self.osc.push(sink);
        self
    }

    /// Shared transport handle.
    #[must_use]
    pub fn transport(&self) -> &Transport {
        &self.transport
    }

    /// Schedule an event at the given absolute tick.
    pub fn schedule(&self, tick: Ticks, event: SchedEvent) {
        if let Ok(mut s) = self.scheduler.lock() {
            s.schedule(tick, event);
        }
    }

    /// Pump one audio block worth of events. Returns the dispatched
    /// batch so callers can inspect (useful in tests and for
    /// telemetry). Sink-side I/O is best-effort and silently drops
    /// messages when the sink's buffer is full.
    ///
    /// This convenience advances the transport itself, so do **not**
    /// call it from inside an `AudioSink` callback - the audio
    /// driver already advances the transport once per block. Use
    /// [`pump_block_window`](Self::pump_block_window) there instead.
    pub fn pump_block(&self, block_size: u32) -> Vec<DispatchedEvent> {
        let (start, end) = self.transport.advance(block_size);
        self.pump_block_window(start, end, block_size)
    }

    /// Dispatch every scheduled event whose tick falls in
    /// `[start, end)`, mapping each to a sub-block frame offset
    /// against `block_size`. Used inside audio callbacks where the
    /// surrounding driver advances the transport.
    pub fn pump_block_window(
        &self,
        start: Ticks,
        end: Ticks,
        block_size: u32,
    ) -> Vec<DispatchedEvent> {
        let batch = {
            let mut s = self.scheduler.lock().expect("scheduler mutex poisoned");
            s.dispatch(start, end, block_size, &self.transport)
        };
        for ev in &batch {
            self.dispatch_one(ev);
        }
        batch
    }

    fn dispatch_one(&self, ev: &DispatchedEvent) {
        match &ev.event {
            SchedEvent::NoteOn {
                channel,
                key,
                velocity,
                destination,
            } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::note_on(*channel, *key, *velocity, destination)
                            .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::NoteOff {
                channel,
                key,
                velocity,
                destination,
            } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::note_off(*channel, *key, *velocity, destination)
                            .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::Cc {
                channel,
                cc,
                value,
                destination,
            } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::cc(*channel, *cc, *value, destination)
                            .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::PitchBend { channel, value, destination } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::pitch_bend(*channel, *value, destination)
                            .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::ChannelPressure { channel, value, destination } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::channel_pressure(*channel, *value, destination)
                            .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::PolyAftertouch { channel, key, value, destination } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::poly_aftertouch(*channel, *key, *value, destination)
                            .with_offset(ev.frame_offset),
                    );
                }
            }
            // Parameter automation is consumed by the live runtime's
            // plugin-host dispatch path, not by external MIDI / OSC.
            SchedEvent::ParamValue { .. } => {}
            SchedEvent::Osc { address, value } => {
                for sink in &self.osc {
                    let _ = sink.send(OscMessage {
                        addr: address.clone(),
                        args: vec![rosc::OscType::Float(*value)],
                    });
                }
            }
        }
    }

    /// Schedule a neume_core::Pattern starting at `base_tick`.
    pub fn schedule_pattern(
        &self,
        pattern: &neume_core::Pattern,
        base_tick: Ticks,
        destination: &str,
    ) {
        if let Ok(mut s) = self.scheduler.lock() {
            s.schedule_pattern(pattern, base_tick, destination);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pump_returns_dispatched_batch() {
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.play();
        let engine = Engine::new(t);
        engine.schedule(
            240,
            SchedEvent::NoteOn {
                channel: 9,
                key: 36,
                velocity: 100,
                destination: "drums".into(),
            },
        );
        // One block of 24_000 frames covers 480 ticks at 120 BPM /
        // 480 PPQ; the event at tick 240 falls inside the block.
        let batch = engine.pump_block(24_000);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].tick, 240);
    }

    #[test]
    fn pattern_schedules_note_on_and_off() {
        use neume_core::{Event, Pattern};
        let t = Transport::new();
        t.play();
        let engine = Engine::new(t);
        let p = Pattern::from_events(
            [Event::new(0, 240, 60, 100, 9).unwrap()],
            "kick",
        );
        engine.schedule_pattern(&p, 0, "drums");
        let batch = engine.pump_block(48_000);
        assert!(batch.iter().any(|e| matches!(e.event, SchedEvent::NoteOn { .. })));
        assert!(batch.iter().any(|e| matches!(e.event, SchedEvent::NoteOff { .. })));
    }

    /// Helper: build a 4-event pattern with the given start ticks and a
    /// uniform short duration. Each event has a unique pitch so the
    /// caller can confirm identity is preserved through dispatch.
    fn four_event_pattern() -> neume_core::Pattern {
        use neume_core::{Event, Pattern};
        Pattern::from_events(
            [
                Event::new(0, 120, 60, 100, 0).unwrap(),
                Event::new(480, 120, 62, 100, 0).unwrap(),
                Event::new(960, 120, 64, 100, 0).unwrap(),
                Event::new(1440, 120, 65, 100, 0).unwrap(),
            ],
            "four",
        )
    }

    fn transport_playing() -> Transport {
        let t = Transport::new();
        t.play();
        t
    }

    #[test]
    fn schedule_pattern_round_trip_dispatches_all_note_ons() {
        let engine = Engine::new(transport_playing());
        let p = four_event_pattern();
        engine.schedule_pattern(&p, 0, "synth:default");
        // Pump a wide window covering 0..2000 ticks. The block-frame
        // count just needs to be non-zero; tick math is what matters.
        let batch = engine.pump_block_window(0, 2000, 96_000);
        let mut on_ticks: Vec<Ticks> = batch
            .iter()
            .filter(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
            .map(|e| e.tick)
            .collect();
        on_ticks.sort_unstable();
        assert_eq!(on_ticks, vec![0, 480, 960, 1440]);
        // Every NoteOn carries the destination we supplied.
        for ev in &batch {
            if let SchedEvent::NoteOn { destination, .. } = &ev.event {
                assert_eq!(destination, "synth:default");
            }
        }
    }

    #[test]
    fn schedule_pattern_respects_base_tick_offset() {
        let engine = Engine::new(transport_playing());
        let p = four_event_pattern();
        engine.schedule_pattern(&p, 1000, "synth:default");
        let batch = engine.pump_block_window(0, 4000, 192_000);
        let mut on_ticks: Vec<Ticks> = batch
            .iter()
            .filter(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
            .map(|e| e.tick)
            .collect();
        on_ticks.sort_unstable();
        assert_eq!(on_ticks, vec![1000, 1480, 1960, 2440]);
    }

    #[test]
    fn empty_pattern_schedules_nothing() {
        use neume_core::Pattern;
        let engine = Engine::new(transport_playing());
        let p = Pattern::from_events(std::iter::empty::<neume_core::Event>(), "empty");
        engine.schedule_pattern(&p, 0, "synth:default");
        let batch = engine.pump_block_window(0, 4000, 48_000);
        assert!(batch.is_empty());
    }

    #[test]
    fn multiple_patterns_interleave_in_tick_order() {
        use neume_core::{Event, Pattern};
        let engine = Engine::new(transport_playing());
        let p_a = Pattern::from_events(
            [
                Event::new(0, 100, 60, 100, 0).unwrap(),
                Event::new(480, 100, 61, 100, 0).unwrap(),
            ],
            "a",
        );
        let p_b = Pattern::from_events(
            [
                Event::new(240, 100, 70, 100, 0).unwrap(),
                Event::new(720, 100, 71, 100, 0).unwrap(),
            ],
            "b",
        );
        engine.schedule_pattern(&p_a, 0, "a");
        engine.schedule_pattern(&p_b, 0, "b");
        let batch = engine.pump_block_window(0, 1000, 10_000);
        // Order must be non-decreasing by (tick, frame_offset).
        for pair in batch.windows(2) {
            assert!(
                (pair[0].tick, pair[0].frame_offset) <= (pair[1].tick, pair[1].frame_offset),
                "batch not ordered: {:?} then {:?}",
                pair[0],
                pair[1],
            );
        }
        // NoteOn ticks should be exactly the union of the two patterns'
        // start ticks (NoteOffs interleave separately at +100 ticks).
        let mut on_ticks: Vec<Ticks> = batch
            .iter()
            .filter(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
            .map(|e| e.tick)
            .collect();
        on_ticks.sort_unstable();
        assert_eq!(on_ticks, vec![0, 240, 480, 720]);
    }

    #[test]
    fn pump_block_window_empty_when_start_equals_end() {
        let engine = Engine::new(transport_playing());
        engine.schedule(
            10,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: "x".into(),
            },
        );
        let batch = engine.pump_block_window(0, 0, 1024);
        assert!(batch.is_empty());
    }

    #[test]
    fn pump_block_window_frame_offset_is_proportional() {
        let engine = Engine::new(transport_playing());
        // Place events near the start, middle, and end of the tick
        // window. block_size=1000 over span 100 ticks -> 10 frames/tick.
        engine.schedule(
            0,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: "d".into(),
            },
        );
        engine.schedule(
            50,
            SchedEvent::NoteOn {
                channel: 0,
                key: 61,
                velocity: 100,
                destination: "d".into(),
            },
        );
        engine.schedule(
            99,
            SchedEvent::NoteOn {
                channel: 0,
                key: 62,
                velocity: 100,
                destination: "d".into(),
            },
        );
        let batch = engine.pump_block_window(0, 100, 1000);
        assert_eq!(batch.len(), 3);
        assert_eq!(batch[0].frame_offset, 0);
        assert_eq!(batch[1].frame_offset, 500);
        assert_eq!(batch[2].frame_offset, 990);
        // Every offset stays strictly below the block frame count.
        assert!(batch.iter().all(|e| e.frame_offset < 1000));
    }

    #[test]
    fn engine_new_and_drop_lifecycle() {
        let t = Transport::new();
        let engine = Engine::new(t);
        // Transport accessor is reachable and the engine drops cleanly.
        let _ = engine.transport();
        drop(engine);
    }

    #[test]
    fn with_midi_chains_and_pump_still_works() {
        use crate::midi_out::MidiSink;
        // Empty-port sink: spawns the sender thread, opens no devices.
        let Ok(sink) = MidiSink::open(&[]) else {
            // CI without a MIDI subsystem; skip silently.
            return;
        };
        let engine = Engine::new(transport_playing()).with_midi(sink);
        engine.schedule(
            10,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: "any".into(),
            },
        );
        let batch = engine.pump_block_window(0, 100, 1000);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].tick, 10);
    }

    #[test]
    fn cc_event_round_trips_through_dispatch() {
        let engine = Engine::new(transport_playing());
        engine.schedule(
            42,
            SchedEvent::Cc {
                channel: 7,
                cc: 74,
                value: 96,
                destination: "filter".into(),
            },
        );
        let batch = engine.pump_block_window(0, 100, 1000);
        assert_eq!(batch.len(), 1);
        match &batch[0].event {
            SchedEvent::Cc {
                channel,
                cc,
                value,
                destination,
            } => {
                assert_eq!(*channel, 7);
                assert_eq!(*cc, 74);
                assert_eq!(*value, 96);
                assert_eq!(destination, "filter");
            }
            other => panic!("expected Cc, got {other:?}"),
        }
        assert_eq!(batch[0].tick, 42);
    }
}
