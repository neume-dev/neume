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
    /// call it from inside an `AudioSink` callback — the audio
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
}
