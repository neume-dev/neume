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

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::click::{ClickParams, ClickSynth};
use crate::midi_out::{MidiMessage, MidiSink};
use crate::osc_out::OscSink;
use crate::scheduler::{
    Destination, DispatchedEvent, RealtimeScheduler, SchedEvent, ScheduleCommand, Scheduler,
};
use crate::transport::Transport;
use neume_core::MidiEvent;
use neume_core::ticks::Ticks;

const SCHEDULE_FEED_CAPACITY: usize = Scheduler::DEFAULT_CAPACITY;
const DISPATCH_BUFFER_CAPACITY: usize = SCHEDULE_FEED_CAPACITY * 2;

/// One configured engine instance. Cheaply cloneable since the
/// underlying transport, scheduler, and sinks are all shared.
pub struct Engine {
    transport: Transport,
    schedule_tx: crossbeam_channel::Sender<ScheduleCommand>,
    schedule_rx: crossbeam_channel::Receiver<ScheduleCommand>,
    scheduler: RealtimeScheduler,
    dropped_schedule_events: AtomicU64,
    midi: Option<MidiSink>,
    osc: Vec<OscSink>,
    /// Note-destination string -> index into `osc`. Populated by
    /// [`with_osc_bus`](Self::with_osc_bus): a note event whose
    /// destination names an osc bus (for example
    /// `osc:127.0.0.1:57110/note`) is forwarded to the sink at the
    /// mapped index instead of the MIDI sink.
    osc_routes: HashMap<String, usize>,
    click: ClickSynth,
    click_params: Arc<ClickParams>,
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
        let sr = transport.sample_rate().max(1) as f32;
        let (schedule_tx, schedule_rx) = crossbeam_channel::bounded(SCHEDULE_FEED_CAPACITY);
        let click_params = Arc::new(ClickParams::new());
        Self {
            transport,
            schedule_tx,
            schedule_rx,
            scheduler: RealtimeScheduler::new(SCHEDULE_FEED_CAPACITY),
            dropped_schedule_events: AtomicU64::new(0),
            midi: None,
            osc: Vec::new(),
            osc_routes: HashMap::new(),
            click: ClickSynth::with_params(sr, Arc::clone(&click_params)),
            click_params,
        }
    }

    /// Read or update the lock-free click synth.
    pub fn with_click<R>(&self, f: impl FnOnce(&ClickSynth) -> R) -> Option<R> {
        Some(f(&self.click))
    }

    /// Convenience: enable or disable the click track.
    pub fn set_click_enabled(&self, enabled: bool) {
        self.click_params.set_enabled(enabled);
    }

    /// Convenience: set the click volume in dB.
    pub fn set_click_volume_db(&self, db: f32) {
        self.click_params.set_volume_db(db);
    }

    /// Convenience: set the click regular / accent frequencies.
    pub fn set_click_frequencies(&self, regular_hz: f32, accent_hz: f32) {
        self.click_params.set_frequency_hz(regular_hz);
        self.click_params.set_accent_frequency_hz(accent_hz);
    }

    /// Convenience: set the 1-based accent-beat index.
    pub fn set_click_accent_on(&self, beat: u32) {
        self.click_params.set_accent_on(beat);
    }

    /// Attach a MIDI sink to the engine. Replaces any previously
    /// attached sink.
    pub fn with_midi(mut self, sink: MidiSink) -> Self {
        self.midi = Some(sink);
        self
    }

    /// Attach an OSC sink to the engine. Multiple OSC sinks are
    /// fanned out per dispatched [`SchedEvent::Osc`].
    pub fn with_osc(mut self, sink: OscSink) -> Self {
        self.osc.push(sink);
        self
    }

    /// Attach an OSC sink that backs one or more osc buses. Every
    /// `destination` string (a `Track.output` such as
    /// `osc:127.0.0.1:57110/note`) is routed to this sink: a note
    /// event carrying that destination is forwarded as an OSC message
    /// whose address is the trailing OSC path and whose payload is the
    /// note value normalized to `[0, 1]`. The sink is also part of the
    /// [`SchedEvent::Osc`] broadcast set, like [`with_osc`](Self::with_osc).
    pub fn with_osc_bus(mut self, destinations: Vec<String>, sink: OscSink) -> Self {
        let idx = self.osc.len();
        self.osc.push(sink);
        for dest in destinations {
            self.osc_routes.insert(dest, idx);
        }
        self
    }

    /// Shared transport handle.
    #[must_use]
    pub fn transport(&self) -> &Transport {
        &self.transport
    }

    /// Broadcast an all-notes-off panic to every open external MIDI
    /// port. For each channel `0..=15` this posts CC123 (All Notes
    /// Off), CC120 (All Sound Off), and CC64=0 (sustain pedal up) with
    /// an empty destination, which the [`MidiSink`] fans out to every
    /// connected port. Sends go through the sink's non-blocking
    /// `try_send`, so the call performs no blocking I/O and is safe on
    /// stop / quit paths (including from the audio thread). With no MIDI
    /// sink attached this is a no-op.
    pub fn flush_external_notes_off(&self) {
        let Some(midi) = &self.midi else {
            return;
        };
        for channel in 0u8..=15 {
            let _ = midi.send(MidiMessage::cc(channel, 123, 0, ""));
            let _ = midi.send(MidiMessage::cc(channel, 120, 0, ""));
            let _ = midi.send(MidiMessage::cc(channel, 64, 0, ""));
        }
    }

    /// Schedule an event at the given absolute tick.
    pub fn schedule(&self, tick: Ticks, event: SchedEvent) {
        let command = self.scheduler.stamp(tick, event);
        if self.schedule_tx.try_send(command).is_err() {
            self.dropped_schedule_events.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Return the generation stamped onto new schedule submissions.
    ///
    /// The value starts at zero and increases only after successful calls to
    /// [`cut_schedule_generation`](Self::cut_schedule_generation).
    #[must_use]
    pub fn schedule_generation(&self) -> u64 {
        self.scheduler.generation()
    }

    /// Invalidate every queued event from the current schedule generation.
    ///
    /// This is an O(1), allocation-free callback-side commit primitive. The
    /// successful atomic update is the cut point: producer submissions stamped
    /// before it are discarded on the callback even when they reach the feed
    /// afterward, while submissions stamped after it remain eligible. Stale
    /// queue entries are released incrementally by the next bounded scheduler
    /// pump.
    ///
    /// Call this from the same callback execution context that pumps blocks,
    /// before pumping the first block of a replacement session. This ordering
    /// prevents an already-produced dispatch batch from crossing the session
    /// commit. The method returns the new generation, or `None` only if the
    /// `u64` generation space has been exhausted. Exhaustion never wraps and
    /// leaves the active generation unchanged.
    #[must_use]
    pub fn cut_schedule_generation(&self) -> Option<u64> {
        self.scheduler.cut_generation()
    }

    /// Number of schedule submissions that could not dispatch.
    ///
    /// This includes full bounded storage, events made stale by a forward seek,
    /// dispatch scratch overflow, and events invalidated by a schedule
    /// generation cut.
    #[must_use]
    pub fn dropped_schedule_events(&self) -> u64 {
        self.dropped_schedule_events.load(Ordering::Relaxed)
    }

    /// Maximum number of events waiting in the control-to-audio feed.
    #[must_use]
    pub const fn schedule_feed_capacity(&self) -> usize {
        SCHEDULE_FEED_CAPACITY
    }

    /// Required capacity for an allocation-free dispatch scratch
    /// buffer.
    ///
    /// This covers a full deferred queue plus a full incoming feed.
    /// Callers driving an audio callback should allocate a
    /// `Vec<DispatchedEvent>` with at least this capacity before the
    /// stream starts, then reuse it with
    /// [`pump_block_window_into`](Self::pump_block_window_into).
    #[must_use]
    pub const fn dispatch_buffer_capacity(&self) -> usize {
        DISPATCH_BUFFER_CAPACITY
    }

    /// Pump one audio block worth of events. Returns the dispatched
    /// batch so callers can inspect (useful in tests and for
    /// telemetry). Sink-side I/O is best-effort and silently drops
    /// messages when the sink's buffer is full.
    ///
    /// This convenience advances the transport itself. Inside an
    /// `AudioSink` callback the driver has already advanced the
    /// transport and handed you the resulting `BlockWindow`; feed that
    /// window straight to [`pump_block_window`](Self::pump_block_window)
    /// rather than calling this, which would advance the transport a
    /// second time.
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
        // Compatibility surface for control-side callers and tests.
        // Audio callbacks must retain a caller-owned buffer and use
        // `pump_block_window_into` so this allocation happens before
        // entering real-time execution.
        let mut batch = Vec::with_capacity(DISPATCH_BUFFER_CAPACITY);
        self.pump_block_window_into(start, end, block_size, &mut batch);
        batch
    }

    /// Dispatch one audio block into caller-owned, preallocated storage.
    ///
    /// `batch` is cleared and reused without growing. Events that do
    /// not fit in its existing capacity are counted by
    /// [`dropped_schedule_events`](Self::dropped_schedule_events).
    /// Allocate at least [`dispatch_buffer_capacity`](Self::dispatch_buffer_capacity)
    /// entries before starting the audio stream to cover the engine's
    /// complete bounded pending-event set.
    pub fn pump_block_window_into(
        &self,
        start: Ticks,
        end: Ticks,
        block_size: u32,
        batch: &mut Vec<DispatchedEvent>,
    ) {
        let dropped = self.scheduler.dispatch_into(
            &self.schedule_rx,
            start,
            end,
            block_size,
            &self.transport,
            batch,
        );
        self.dropped_schedule_events
            .fetch_add(dropped, Ordering::Relaxed);
        // Beat-boundary click triggers. Compute every beat boundary
        // tick that falls in `[start, end)` and fire the click synth.
        // The count-in click is handled separately by
        // [`pump_count_in_clicks`](Self::pump_count_in_clicks).
        if end > start {
            let ppq = self.transport.ppq().max(1);
            let beat_ticks = Ticks::from(ppq);
            let bpb = self.transport.beats_per_bar().max(1);
            let mut t = start - (start.rem_euclid(beat_ticks));
            if t < start {
                t += beat_ticks;
            }
            while t < end {
                let beat_in_bar = ((t / beat_ticks) as u32).rem_euclid(bpb) + 1;
                self.click.trigger(beat_in_bar);
                t += beat_ticks;
            }
        }
        for ev in batch.iter() {
            self.dispatch_one(ev);
        }
    }

    /// Fire one click trigger. Exposed so callers driving a count-in
    /// (which holds the transport tick at 0) can still produce audible
    /// beats.
    pub fn trigger_click(&self, beat_in_bar_one_based: u32) {
        self.click.trigger(beat_in_bar_one_based);
    }

    /// Render the click synth into `out` (interleaved stereo,
    /// `2 * frames` long). Existing samples are summed, not replaced.
    pub fn process_click_into(&self, out: &mut [f32], frames: u32) -> u32 {
        let sr = self.transport.sample_rate();
        if sr > 0 {
            self.click.set_sample_rate(sr as f32);
        }
        self.click.process_block(out, frames)
    }

    /// Fire the count-in metronome for the block the driver just
    /// advanced. `count_in_elapsed` is how many count-in frames had
    /// elapsed before this block began and `count_in_frames` is how many
    /// this block consumed, both taken from
    /// [`Transport::advance_block`](crate::Transport::advance_block); a
    /// click fires for every beat boundary in the pre-advance span
    /// `[count_in_elapsed, count_in_elapsed + count_in_frames)`, so the
    /// frame-0 downbeat and the final count-in beat both land in the
    /// block that actually covers them. Beats are spaced by the current
    /// BPM / sample rate / meter.
    pub fn pump_count_in_clicks(&self, count_in_elapsed: u64, count_in_frames: u64) {
        if count_in_frames == 0 {
            return;
        }
        let sr = self.transport.sample_rate();
        let bpm = self.transport.bpm();
        let bpb = self.transport.beats_per_bar().max(1);
        if sr == 0 || bpm <= 0.0 {
            return;
        }
        let beat_frames = (60.0 * f64::from(sr) / bpm).round() as u64;
        if beat_frames == 0 {
            return;
        }
        let block_end = count_in_elapsed + count_in_frames;
        // First beat boundary at or after the pre-advance elapsed frame.
        let first_index = count_in_elapsed.div_ceil(beat_frames);
        let mut beat_frame = first_index * beat_frames;
        while beat_frame < block_end {
            let beat_in_bar = (beat_frame / beat_frames) as u32;
            let beat_in_bar = beat_in_bar.rem_euclid(bpb) + 1;
            self.trigger_click(beat_in_bar);
            beat_frame += beat_frames;
        }
    }

    /// Normalize a `SchedEvent` destination into a wire-level MIDI
    /// destination by stripping the `midi:` scheme prefix. The stored
    /// `midi:` tag classifies a bus as MIDI-routed, but a MidiSink
    /// matches against real port names (for example `IAC Driver Bus 1`),
    /// which never contain the scheme prefix. An empty destination and a
    /// bare port name pass through unchanged so the fan-out-to-all match
    /// in MidiSink stays intact.
    fn midi_destination(dest: &str) -> &str {
        dest.strip_prefix("midi:").unwrap_or(dest)
    }

    /// Extract the OSC address from an osc-bus destination string of
    /// the form `osc:<host>:<port><addr>` (for example
    /// `osc:127.0.0.1:57110/note` yields `/note`). The address is the
    /// substring from the first `/`, so it always starts with `/`.
    fn osc_address(destination: &'static str) -> Option<&'static str> {
        let rest = destination.strip_prefix("osc:")?;
        let slash = rest.find('/')?;
        Some(&rest[slash..])
    }

    /// Forward a note event to its osc bus when `destination` is
    /// registered through [`with_osc_bus`](Self::with_osc_bus).
    /// `value` is the note payload normalized to `[0, 1]`. Returns
    /// `true` when an OSC message was posted, so the caller skips the
    /// MIDI branch; `false` leaves the note to the MIDI path.
    fn route_osc_note(&self, destination: Destination, value: f32) -> bool {
        let Some(&idx) = self.osc_routes.get(destination.as_str()) else {
            return false;
        };
        let Some(address) = Self::osc_address(destination.as_str()) else {
            return false;
        };
        if let Some(sink) = self.osc.get(idx) {
            let _ = sink.send_float_interned(address, value);
        }
        true
    }

    fn dispatch_one(&self, ev: &DispatchedEvent) {
        match &ev.event {
            SchedEvent::NoteOn {
                channel,
                key,
                velocity,
                destination,
            } => {
                if !self.route_osc_note(*destination, f32::from(*velocity) / 127.0)
                    && let Some(midi) = &self.midi
                {
                    let _ = midi.send(
                        MidiMessage::note_on(
                            *channel,
                            *key,
                            *velocity,
                            Self::midi_destination(destination.as_str()),
                        )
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
                if !self.route_osc_note(*destination, 0.0)
                    && let Some(midi) = &self.midi
                {
                    let _ = midi.send(
                        MidiMessage::note_off(
                            *channel,
                            *key,
                            *velocity,
                            Self::midi_destination(destination.as_str()),
                        )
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
                        MidiMessage::cc(
                            *channel,
                            *cc,
                            *value,
                            Self::midi_destination(destination.as_str()),
                        )
                        .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::PitchBend {
                channel,
                value,
                destination,
            } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::pitch_bend(
                            *channel,
                            *value,
                            Self::midi_destination(destination.as_str()),
                        )
                        .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::ChannelPressure {
                channel,
                value,
                destination,
            } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::channel_pressure(
                            *channel,
                            *value,
                            Self::midi_destination(destination.as_str()),
                        )
                        .with_offset(ev.frame_offset),
                    );
                }
            }
            SchedEvent::PolyAftertouch {
                channel,
                key,
                value,
                destination,
            } => {
                if let Some(midi) = &self.midi {
                    let _ = midi.send(
                        MidiMessage::poly_aftertouch(
                            *channel,
                            *key,
                            *value,
                            Self::midi_destination(destination.as_str()),
                        )
                        .with_offset(ev.frame_offset),
                    );
                }
            }
            // Parameter automation is consumed by the live runtime's
            // plugin-host dispatch path, not by external MIDI / OSC.
            SchedEvent::ParamValue { .. } => {}
            SchedEvent::Osc { address, value } => {
                for sink in &self.osc {
                    let _ = sink.send_float_interned(address.as_str(), *value);
                }
            }
        }
    }

    /// Schedule a neume_core::Pattern<MidiEvent> starting at `base_tick`.
    pub fn schedule_pattern(
        &self,
        pattern: &neume_core::Pattern<MidiEvent>,
        base_tick: Ticks,
        destination: &str,
    ) {
        let destination = Destination::intern(destination);
        for event in pattern.events() {
            self.schedule(
                base_tick + event.start_tick(),
                SchedEvent::NoteOn {
                    channel: event.channel(),
                    key: event.pitch(),
                    velocity: event.velocity(),
                    destination,
                },
            );
            self.schedule(
                base_tick + event.start_tick() + event.duration_ticks(),
                SchedEvent::NoteOff {
                    channel: event.channel(),
                    key: event.pitch(),
                    velocity: 0,
                    destination,
                },
            );
        }
    }

    /// Submit a pre-realized pitch-bend gesture to the bounded scheduler
    /// feed. Destination interning happens once before any events are pushed.
    pub fn schedule_pitch_bends(
        &self,
        bends: &neume_core::Pattern<neume_core::PitchBendEvent>,
        base_tick: Ticks,
        destination: &str,
    ) {
        let destination = Destination::intern(destination);
        for bend in bends.events() {
            self.schedule(
                base_tick + bend.start_tick(),
                SchedEvent::PitchBend {
                    channel: bend.channel(),
                    value: bend.value(),
                    destination,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc_address_borrows_the_interned_destination() {
        let destination = Destination::intern("osc:127.0.0.1:57110/cutoff");
        let address = Engine::osc_address(destination.as_str()).unwrap();
        assert_eq!(address, "/cutoff");
        assert_eq!(
            address.as_ptr(),
            destination.as_str()[destination.as_str().len() - address.len()..].as_ptr()
        );
    }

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
        use neume_core::Pattern;
        let t = Transport::new();
        t.play();
        let engine = Engine::new(t);
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 9).unwrap()], "kick");
        engine.schedule_pattern(&p, 0, "drums");
        let batch = engine.pump_block(48_000);
        assert!(
            batch
                .iter()
                .any(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
        );
        assert!(
            batch
                .iter()
                .any(|e| matches!(e.event, SchedEvent::NoteOff { .. }))
        );
    }

    /// Helper: build a 4-event pattern with the given start ticks and a
    /// uniform short duration. Each event has a unique pitch so the
    /// caller can confirm identity is preserved through dispatch.
    fn four_event_pattern() -> neume_core::Pattern<MidiEvent> {
        use neume_core::{MidiEvent, Pattern};
        Pattern::from_events(
            [
                MidiEvent::new(0, 120, 60, 100, 0).unwrap(),
                MidiEvent::new(480, 120, 62, 100, 0).unwrap(),
                MidiEvent::new(960, 120, 64, 100, 0).unwrap(),
                MidiEvent::new(1440, 120, 65, 100, 0).unwrap(),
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
        let p = Pattern::from_events(std::iter::empty::<neume_core::MidiEvent>(), "empty");
        engine.schedule_pattern(&p, 0, "synth:default");
        let batch = engine.pump_block_window(0, 4000, 48_000);
        assert!(batch.is_empty());
    }

    #[test]
    fn multiple_patterns_interleave_in_tick_order() {
        use neume_core::{MidiEvent, Pattern};
        let engine = Engine::new(transport_playing());
        let p_a = Pattern::from_events(
            [
                MidiEvent::new(0, 100, 60, 100, 0).unwrap(),
                MidiEvent::new(480, 100, 61, 100, 0).unwrap(),
            ],
            "a",
        );
        let p_b = Pattern::from_events(
            [
                MidiEvent::new(240, 100, 70, 100, 0).unwrap(),
                MidiEvent::new(720, 100, 71, 100, 0).unwrap(),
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
    fn pump_block_window_into_reuses_capacity_and_accounts_for_overflow() {
        let engine = Engine::new(transport_playing());
        for tick in 0..4 {
            engine.schedule(
                tick,
                SchedEvent::NoteOn {
                    channel: 0,
                    key: 60 + tick as u8,
                    velocity: 100,
                    destination: Destination::from_static("d"),
                },
            );
        }
        let mut batch = Vec::with_capacity(2);
        let original_capacity = batch.capacity();

        engine.pump_block_window_into(0, 4, 4, &mut batch);

        assert_eq!(batch.capacity(), original_capacity);
        assert_eq!(batch.len(), original_capacity);
        assert_eq!(engine.dropped_schedule_events(), 2);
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
    fn midi_prefixed_destination_matches_real_port() {
        use crate::midi_out::MidiSink;
        // A bus routed to `midi 'IAC Driver Bus 1'` reaches the engine
        // with the `midi:` scheme still attached. The wire destination
        // handed to the sink must be the bare port name so the MidiSink's
        // substring match against the real port succeeds.
        let (sink, captured) = MidiSink::capturing();
        let engine = Engine::new(transport_playing()).with_midi(sink);
        engine.schedule(
            10,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: "midi:IAC Driver Bus 1".into(),
            },
        );
        let batch = engine.pump_block_window(0, 100, 1000);
        assert_eq!(batch.len(), 1);
        // The scheduled event keeps its scheme tag; only the wire message
        // is normalized.
        if let SchedEvent::NoteOn { destination, .. } = &batch[0].event {
            assert_eq!(destination, "midi:IAC Driver Bus 1");
        } else {
            panic!("expected NoteOn");
        }
        // Drop the engine so the sink's drain thread flushes and joins.
        drop(engine);
        let msgs = captured.lock().expect("capture buffer");
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].destination, "IAC Driver Bus 1");
    }

    #[test]
    fn empty_destination_still_broadcasts_after_normalization() {
        use crate::midi_out::MidiSink;
        // A bus with no explicit port yields an empty destination, which
        // MidiSink fans out to every open port. Stripping the (absent)
        // `midi:` prefix must leave the empty destination intact.
        let (sink, captured) = MidiSink::capturing();
        let engine = Engine::new(transport_playing()).with_midi(sink);
        engine.schedule(
            10,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: String::new().into(),
            },
        );
        engine.pump_block_window(0, 100, 1000);
        drop(engine);
        let msgs = captured.lock().expect("capture buffer");
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].destination.is_empty());
    }

    #[test]
    fn flush_external_notes_off_broadcasts_panic_on_every_channel() {
        use crate::midi_out::MidiSink;
        let (sink, captured) = MidiSink::capturing();
        let engine = Engine::new(transport_playing()).with_midi(sink);
        engine.flush_external_notes_off();
        // Drop the engine so the sink's drain thread flushes and joins;
        // the capture buffer then holds every posted message.
        drop(engine);

        let msgs = captured.lock().expect("capture buffer");
        assert_eq!(
            msgs.len(),
            48,
            "expected 3 CC messages on each of 16 channels",
        );
        // Exact ordered byte set: per channel CC123=0, CC120=0, CC64=0,
        // all broadcast (empty destination).
        let mut expected: Vec<[u8; 3]> = Vec::with_capacity(48);
        for ch in 0u8..=15 {
            expected.push([0xB0 | ch, 123, 0]);
            expected.push([0xB0 | ch, 120, 0]);
            expected.push([0xB0 | ch, 64, 0]);
        }
        for (msg, want) in msgs.iter().zip(expected.iter()) {
            assert_eq!(msg.len, 3);
            assert_eq!(&msg.bytes, want);
            assert!(msg.destination.is_empty(), "flush must broadcast");
        }
        assert_eq!(msgs.iter().map(|m| m.bytes).collect::<Vec<_>>(), expected,);
    }

    #[test]
    fn flush_external_notes_off_is_noop_without_sink() {
        // No MIDI sink attached: the call must not panic and simply
        // does nothing.
        let engine = Engine::new(transport_playing());
        engine.flush_external_notes_off();
    }

    #[test]
    fn click_renders_four_transients_at_60_bpm_4_4() {
        // 4 seconds @ 60 BPM 4/4 / 48 kHz => 4 beat boundaries
        // around frames 0, 48000, 96000, 144000. Per-block tick math
        // rounds to the nearest tick so beat boundaries may drift by
        // up to one block (~10 ms at 512 frames / 48 kHz) - we
        // tolerate that in the energy-window probe.
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(60.0);
        t.set_ppq(480);
        t.set_meter(4, 4);
        t.play();
        let engine = Engine::new(t.clone());
        engine.set_click_enabled(true);
        engine.set_click_accent_on(1);

        let sr = 48_000_u32;
        let total_frames = 4 * sr;
        let block = 512_u32;
        let mut buf = vec![0.0_f32; (total_frames as usize) * 2];
        let mut rendered = 0_u32;
        while rendered < total_frames {
            let f = block.min(total_frames - rendered);
            let (s, e) = t.advance(f);
            engine.pump_block_window(s, e, f);
            let off = (rendered as usize) * 2;
            engine.process_click_into(&mut buf[off..off + (f as usize) * 2], f);
            rendered += f;
        }

        // Walk a sliding window across the buffer and locate every
        // run of contiguous non-quiet windows; each click is one run.
        let win = 256_usize;
        let energy = |start: usize| -> f32 {
            let mut e = 0.0_f32;
            for i in 0..win {
                let f = start + i;
                if 2 * f + 1 >= buf.len() {
                    break;
                }
                e += buf[2 * f].abs();
            }
            e
        };
        let mut peak_starts: Vec<(usize, f32)> = Vec::new();
        let mut prev_e = 0.0_f32;
        let mut last_peak_start: Option<usize> = None;
        let threshold = 1.0_f32;
        let mut f = 0_usize;
        while f + win < (total_frames as usize) {
            let e = energy(f);
            if e > threshold && prev_e <= threshold {
                last_peak_start = Some(f);
            }
            if e <= threshold
                && prev_e > threshold
                && let Some(start) = last_peak_start.take()
            {
                let peak = energy(start);
                peak_starts.push((start, peak));
            }
            prev_e = e;
            f += win;
        }
        assert_eq!(
            peak_starts.len(),
            4,
            "expected exactly 4 click transients; got {peak_starts:?}",
        );
        // Beat-1 (accent) ≈ 6 dB louder than non-accent beats.
        let accent_peak = peak_starts[0].1;
        let regular_peak = peak_starts[1].1;
        let ratio_db = 20.0 * (accent_peak / regular_peak).log10();
        assert!(
            ratio_db > 3.0,
            "accent not louder than regular: {ratio_db} dB"
        );
        // Each click should land near its nominal beat time within a
        // block-rounding tolerance (≈ 50 ms = 2400 frames).
        let nominal = [0_usize, sr as usize, 2 * sr as usize, 3 * sr as usize];
        for (i, (start, _)) in peak_starts.iter().enumerate() {
            let drift = (*start as i64 - nominal[i] as i64).abs();
            assert!(
                drift < 4_800,
                "click {i} drifted {drift} frames from nominal"
            );
        }
    }

    #[test]
    fn count_in_two_bars_120bpm_holds_back_first_event() {
        // 2 bars @ 120 BPM 4/4 @ 48 kHz = 192_000 frames.
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.set_meter(4, 4);
        t.arm_count_in(2);
        assert_eq!(t.count_in_remaining_frames(), 192_000);
        t.play();
        let engine = Engine::new(t.clone());
        // Schedule a NoteOn at tick 0; it must not dispatch until
        // the count-in elapses.
        engine.schedule(
            0,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: "d".into(),
            },
        );
        // Pump exactly 192_000 frames; no event should fire because
        // the play-head stays at tick 0 and the [start, end) window
        // is empty.
        let (s, e) = t.advance(192_000);
        let batch = engine.pump_block_window(s, e, 192_000);
        assert!(batch.is_empty(), "event fired during count-in");
        assert_eq!(t.count_in_remaining_frames(), 0);
        // Next block advances ticks; the event should now fire.
        let (s, e) = t.advance(48_000);
        let batch = engine.pump_block_window(s, e, 48_000);
        assert_eq!(batch.len(), 1);
    }

    #[test]
    fn count_in_clicks_fire_downbeat_on_first_block_and_all_beats() {
        // Reproduces the click_only golden's count-in: 48 kHz, 120 BPM,
        // 4/4, one-bar count-in, 512-frame blocks. beat_frames = 24_000
        // and the count-in is 96_000 frames, so four beat clicks land at
        // count-in frames 0, 24_000, 48_000, 72_000. Under the driver's
        // advance-first ordering the frame-0 downbeat sounds only when the
        // metronome scans the pre-advance count-in span the block window
        // reports; a per-block probe (not a coarse whole-window energy
        // sum) is what catches a dropped downbeat.
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.set_meter(4, 4);
        t.arm_count_in(1);
        t.play();
        let engine = Engine::new(t.clone());
        engine.set_click_enabled(true);
        engine.set_click_accent_on(1);

        let sr = 48_000_usize;
        let block = 512_u32;
        let total = t.count_in_total_frames() as usize;
        assert_eq!(total, 2 * sr, "one bar of count-in at 120 BPM 4/4 = 2 s");
        let mut buf = vec![0.0_f32; total * 2];
        let mut rendered = 0_usize;
        let mut first_block_peak = 0.0_f32;
        let mut block_idx = 0_usize;
        // Mirror the audio driver: advance first, then fire the count-in
        // metronome from the block window's pre-advance count-in span.
        while t.is_in_count_in() {
            let adv = t.advance_block(block);
            if adv.count_in_frames > 0 {
                engine.pump_count_in_clicks(adv.count_in_elapsed, adv.count_in_frames);
            }
            let start = rendered.min(total);
            let end = (rendered + block as usize).min(total);
            if end > start {
                engine.process_click_into(&mut buf[start * 2..end * 2], (end - start) as u32);
                if block_idx == 0 {
                    first_block_peak = buf[start * 2..end * 2]
                        .iter()
                        .copied()
                        .fold(0.0_f32, |a, b| a.max(b.abs()));
                }
            }
            rendered += block as usize;
            block_idx += 1;
        }

        // The very first count-in block must carry the downbeat click at
        // frame 0; a silent first block is the dropped-downbeat regression.
        assert!(
            first_block_peak > 0.1,
            "first count-in block is silent: frame-0 downbeat was dropped (peak {first_block_peak})",
        );

        // Locate every run of contiguous non-quiet windows; each click is
        // one run. Four count-in beats -> exactly four transients, the
        // first starting inside the first block.
        let win = 256_usize;
        let energy = |start: usize| -> f32 {
            let mut e = 0.0_f32;
            for i in 0..win {
                let f = start + i;
                if 2 * f + 1 >= buf.len() {
                    break;
                }
                e += buf[2 * f].abs();
            }
            e
        };
        let mut runs: Vec<usize> = Vec::new();
        let threshold = 1.0_f32;
        let mut prev_e = 0.0_f32;
        let mut f = 0_usize;
        while f + win < total {
            let e = energy(f);
            if e > threshold && prev_e <= threshold {
                runs.push(f);
            }
            prev_e = e;
            f += win;
        }
        assert_eq!(
            runs.len(),
            4,
            "expected four count-in clicks (frames 0/24000/48000/72000); got runs at {runs:?}",
        );
        assert!(
            runs[0] < block as usize,
            "first count-in click must start in the first block; started at frame {}",
            runs[0],
        );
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

    #[test]
    fn osc_note_routes_to_matching_sink() {
        use std::net::UdpSocket;
        // A note event whose destination names an osc bus is forwarded
        // to that bus's OSC sink, not the MIDI sink. Bind a loopback
        // receiver, point a sink at it, register the destination, and
        // confirm the OSC packet lands at the bus's address.
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        let dest = format!("osc:{recv_addr}/cutoff");
        let engine = Engine::new(transport_playing()).with_osc_bus(vec![dest.clone()], sink);
        engine.schedule(
            10,
            SchedEvent::NoteOn {
                channel: 0,
                key: 64,
                velocity: 127,
                destination: dest.clone().into(),
            },
        );
        let batch = engine.pump_block_window(0, 100, 1000);
        assert_eq!(batch.len(), 1);
        let mut buf = [0u8; 1024];
        let (n, _) = recv.recv_from(&mut buf).unwrap();
        let (_rest, pkt) = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(rosc::OscMessage { addr, args }) = pkt else {
            panic!("expected message, got {pkt:?}");
        };
        assert_eq!(addr, "/cutoff");
        match &args[0] {
            rosc::OscType::Float(f) => assert!((*f - 1.0).abs() < f32::EPSILON),
            other => panic!("expected float, got {other:?}"),
        }
    }

    #[test]
    fn osc_route_does_not_reach_midi_sink() {
        use crate::midi_out::MidiSink;
        // With both a MIDI sink and an osc-bus route attached, a note on
        // the osc bus must not be delivered to the MIDI sink. A note on a
        // plain destination still reaches MIDI.
        let recv = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        let osc_sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        let dest = format!("osc:{recv_addr}/note");
        let (midi_sink, captured) = MidiSink::capturing();
        let engine = Engine::new(transport_playing())
            .with_midi(midi_sink)
            .with_osc_bus(vec![dest.clone()], osc_sink);
        engine.schedule(
            10,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination: dest.into(),
            },
        );
        engine.schedule(
            20,
            SchedEvent::NoteOn {
                channel: 0,
                key: 62,
                velocity: 100,
                destination: "midi:Some Port".into(),
            },
        );
        engine.pump_block_window(0, 100, 1000);
        drop(engine);
        let msgs = captured.lock().expect("capture buffer");
        // Only the plain MIDI note reaches the MIDI sink; the osc-routed
        // note does not.
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].destination, "Some Port");
    }

    #[test]
    fn future_event_survives_multiple_audio_windows_with_interned_destination() {
        let engine = Engine::new(transport_playing());
        let destination = Destination::intern("synth:future");
        let interned_ptr = destination.as_str().as_ptr();
        engine.schedule(
            1_000,
            SchedEvent::NoteOn {
                channel: 0,
                key: 72,
                velocity: 100,
                destination,
            },
        );

        assert!(engine.pump_block_window(0, 100, 256).is_empty());
        assert!(engine.pump_block_window(100, 500, 256).is_empty());
        let batch = engine.pump_block_window(500, 1_001, 512);
        assert_eq!(batch.len(), 1);
        let SchedEvent::NoteOn {
            destination: dispatched,
            ..
        } = &batch[0].event
        else {
            panic!("expected future note-on");
        };
        assert_eq!(dispatched, "synth:future");
        assert_eq!(
            dispatched.as_str().as_ptr(),
            interned_ptr,
            "audio dispatch must preserve the interned handle"
        );
    }

    #[test]
    fn generation_cut_invalidates_old_future_note_and_keeps_new_schedule() {
        let engine = Engine::new(transport_playing());
        let destination = Destination::intern("synth:generation");
        engine.schedule(
            100,
            SchedEvent::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
                destination,
            },
        );

        assert!(engine.pump_block_window(0, 10, 64).is_empty());
        assert_eq!(engine.schedule_generation(), 0);
        assert_eq!(engine.cut_schedule_generation(), Some(1));
        assert_eq!(engine.schedule_generation(), 1);

        engine.schedule(
            30,
            SchedEvent::NoteOn {
                channel: 0,
                key: 64,
                velocity: 100,
                destination,
            },
        );
        engine.schedule(
            20,
            SchedEvent::NoteOn {
                channel: 0,
                key: 62,
                velocity: 100,
                destination,
            },
        );
        let batch = engine.pump_block_window(10, 101, 256);

        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].tick, 20);
        assert_eq!(batch[1].tick, 30);
        assert!(matches!(batch[0].event, SchedEvent::NoteOn { key: 62, .. }));
        assert!(matches!(batch[1].event, SchedEvent::NoteOn { key: 64, .. }));
        assert_eq!(engine.dropped_schedule_events(), 1);
    }

    #[test]
    fn concurrent_schedule_feed_accounts_for_every_submission() {
        use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

        const TOTAL: usize = 50_000;
        let engine = Arc::new(Engine::new(transport_playing()));
        let producer_engine = Arc::clone(&engine);
        let producer_done = Arc::new(AtomicBool::new(false));
        let producer_done_thread = Arc::clone(&producer_done);
        let producer = std::thread::spawn(move || {
            let destination = Destination::intern("synth:stress");
            for index in 0..TOTAL {
                producer_engine.schedule(
                    index as Ticks,
                    SchedEvent::NoteOn {
                        channel: 0,
                        key: (index % 128) as u8,
                        velocity: 100,
                        destination,
                    },
                );
            }
            producer_done_thread.store(true, AtomicOrdering::Release);
        });

        let mut dispatched = 0_usize;
        while !producer_done.load(AtomicOrdering::Acquire) {
            dispatched += engine
                .pump_block_window(0, TOTAL as Ticks + 1, TOTAL as u32 + 1)
                .len();
            std::thread::yield_now();
        }
        producer.join().unwrap();
        loop {
            let drained = engine
                .pump_block_window(0, TOTAL as Ticks + 1, TOTAL as u32 + 1)
                .len();
            dispatched += drained;
            if drained == 0 {
                break;
            }
        }

        let dropped = engine.dropped_schedule_events() as usize;
        assert_eq!(dispatched + dropped, TOTAL);
        assert!(dropped <= TOTAL);
    }
}
