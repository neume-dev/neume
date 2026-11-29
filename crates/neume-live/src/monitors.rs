//! Lock-free monitor taps for the audio thread.
//!
//! The runtime owns one [`MonitorTaps`] bundle and writes into it from
//! the audio thread once per block (after the mix-down + dispatch
//! steps). The control / UI side holds the matching [`MonitorReaders`]
//! and pulls without ever blocking the audio path.
//!
//! Two streams are tapped:
//!
//! - The interleaved-stereo master output, plus an optional per-track
//!   stereo output enrolled on demand.
//! - Every [`neume_engine::scheduler::SchedEvent`] that was dispatched in
//!   the current block, wrapped in a [`MonitorEvent`] that carries
//!   the resolving track index, the resolving track name, the
//!   destination string, the source tick, and a wall-clock timestamp
//!   stamped on the audio thread.
//!
//! Both halves use [`ringbuf::HeapRb`] so no allocation or locking
//! happens on the audio path. When a consumer falls behind, the oldest
//! samples / events are dropped first; the producer never blocks.

use std::time::SystemTime;

use neume_core::ticks::Ticks;
use neume_engine::scheduler::SchedEvent;
use ringbuf::traits::{Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

/// One dispatched event annotated for the MIDI monitor widget.
#[derive(Clone, Debug)]
pub struct MonitorEvent {
    /// Absolute scheduler tick when the event was queued.
    pub tick: Ticks,
    /// Sub-block frame offset where the event was dispatched.
    pub frame_offset: u32,
    /// Wall-clock timestamp stamped on the audio thread when the event
    /// was tapped. Used by the UI's `HH:MM:SS.mmm` column.
    pub wall_clock: SystemTime,
    /// Index of the source track if the destination resolved to one
    /// of `Session.tracks`, otherwise `None`.
    pub source_track: Option<usize>,
    /// Display name of the source track, or `"master"` for events
    /// (clicks, OSC, etc.) that do not belong to a track.
    pub source_name: String,
    /// Destination string copied from the event payload (`"synth:..."`,
    /// `"vst3:..."`, `"clap:..."`, `"midi:..."`, OSC address, etc.).
    pub destination: String,
    /// The dispatched event payload.
    pub event: SchedEvent,
}

/// Default sample capacity for the master / per-track audio rings.
/// Sized for ~0.5 s at 96 kHz stereo (96000 * 2 * 0.5 = 96000 samples)
/// so the UI can drop into a deep window without seeing tears.
pub const DEFAULT_AUDIO_RING_SAMPLES: usize = 96_000;

/// Default capacity for the MIDI event ring; ~1 s of dense playback
/// (16 tracks fire ~64 events per second comfortably below this).
pub const DEFAULT_MIDI_RING_EVENTS: usize = 4_096;

/// Producer side of the monitor taps. Owned by the audio thread.
pub struct MonitorTaps {
    audio_prod: HeapProd<f32>,
    midi_prod: HeapProd<MonitorEvent>,
    /// Per-track stereo taps. `None` when the track is not being
    /// monitored. Resized lazily by the audio thread when the session
    /// changes.
    track_prods: Vec<Option<HeapProd<f32>>>,
    /// Mirror of `track_prods` length so we can size lazily without
    /// reallocating the outer `Vec` more than once.
    track_count: usize,
}

/// Consumer side of the monitor taps. Owned by the UI / control thread.
pub struct MonitorReaders {
    /// Drains interleaved-stereo master samples.
    pub master_audio: HeapCons<f32>,
    /// Drains dispatched MIDI / OSC / parameter events.
    pub midi_events: HeapCons<MonitorEvent>,
    /// Optional per-track stereo audio drains. `track_audio[idx]` is
    /// `Some` iff a track was enrolled via [`MonitorTaps::enroll_track`].
    pub track_audio: Vec<Option<HeapCons<f32>>>,
}

/// Construct a paired producer + consumer bundle with the default
/// capacities.
#[must_use]
pub fn pair(track_count: usize) -> (MonitorTaps, MonitorReaders) {
    pair_with_capacity(
        track_count,
        DEFAULT_AUDIO_RING_SAMPLES,
        DEFAULT_MIDI_RING_EVENTS,
    )
}

/// Construct a paired producer + consumer bundle with caller-chosen
/// capacities. `audio_samples` is the master ring's sample capacity;
/// `midi_events` is the event ring's slot count.
#[must_use]
pub fn pair_with_capacity(
    track_count: usize,
    audio_samples: usize,
    midi_events: usize,
) -> (MonitorTaps, MonitorReaders) {
    let (audio_prod, audio_cons) = HeapRb::<f32>::new(audio_samples.max(1)).split();
    let (midi_prod, midi_cons) = HeapRb::<MonitorEvent>::new(midi_events.max(1)).split();
    let taps = MonitorTaps {
        audio_prod,
        midi_prod,
        track_prods: (0..track_count).map(|_| None).collect(),
        track_count,
    };
    let readers = MonitorReaders {
        master_audio: audio_cons,
        midi_events: midi_cons,
        track_audio: (0..track_count).map(|_| None).collect(),
    };
    (taps, readers)
}

impl MonitorTaps {
    /// Push the master interleaved-stereo output for one audio block.
    /// New samples that do not fit are dropped (the UI sees the
    /// monitor stall rather than the audio thread blocking); the
    /// consumer is expected to drain at 30 Hz, which keeps the ring
    /// nearly empty under normal load.
    pub fn push_master(&mut self, samples: &[f32]) {
        push_drop_newest(&mut self.audio_prod, samples);
    }

    /// Push one dispatched event into the MIDI ring. Drops the event
    /// when the ring is full so the audio thread never blocks.
    pub fn push_event(&mut self, ev: MonitorEvent) {
        let _ = self.midi_prod.try_push(ev);
    }

    /// Push interleaved-stereo output for `track_idx`. Silently
    /// ignored when the track is not currently enrolled.
    pub fn push_track(&mut self, track_idx: usize, samples: &[f32]) {
        if let Some(Some(prod)) = self.track_prods.get_mut(track_idx) {
            push_drop_newest(prod, samples);
        }
    }

    /// Returns `true` when at least one consumer of the per-track
    /// streams is enrolled. The audio thread skips the per-track copy
    /// path entirely otherwise.
    #[must_use]
    pub fn any_track_enrolled(&self) -> bool {
        self.track_prods.iter().any(Option::is_some)
    }

    /// Resize the per-track tap vector when the session's track count
    /// changes. Existing enrolments survive when their index is still
    /// in range.
    pub fn resize_tracks(&mut self, new_count: usize) {
        if new_count == self.track_count {
            return;
        }
        self.track_prods.resize_with(new_count, || None);
        self.track_count = new_count;
    }

    /// Number of per-track tap slots currently provisioned.
    #[must_use]
    pub fn track_count(&self) -> usize {
        self.track_count
    }

    /// Enrol a per-track audio tap. Returns the consumer side for the
    /// UI to drain. Replaces any existing enrolment for the same
    /// track. Returns `None` when `track_idx` is out of range.
    pub fn enroll_track(
        &mut self,
        track_idx: usize,
        sample_capacity: usize,
    ) -> Option<HeapCons<f32>> {
        if track_idx >= self.track_count {
            return None;
        }
        let (prod, cons) = HeapRb::<f32>::new(sample_capacity.max(1)).split();
        self.track_prods[track_idx] = Some(prod);
        Some(cons)
    }

    /// Drop the per-track tap, freeing the ring buffer.
    pub fn drop_track(&mut self, track_idx: usize) {
        if let Some(slot) = self.track_prods.get_mut(track_idx) {
            *slot = None;
        }
    }
}

/// Push every sample, dropping new samples that do not fit. The
/// audio path never blocks; the UI consumer is expected to drain
/// often enough that the ring stays well below capacity.
fn push_drop_newest(prod: &mut HeapProd<f32>, samples: &[f32]) {
    for &s in samples {
        if prod.try_push(s).is_err() {
            break;
        }
    }
}

/// Resolve the destination string + symbolic track index for a
/// dispatched event. The track resolution falls back to a name lookup
/// on the session.
#[must_use]
pub fn resolve_event_source(
    event: &SchedEvent,
    session: &crate::Session,
) -> (Option<usize>, String, String) {
    let dest = sched_event_destination(event).to_owned();
    let track_idx = if dest.is_empty() {
        None
    } else {
        session.tracks.iter().position(|t| t.output == dest)
    };
    let name = match track_idx {
        Some(i) => session.tracks[i].name.clone(),
        None => "master".to_owned(),
    };
    (track_idx, name, dest)
}

/// Destination extractor. Mirrors the private helper inside
/// `runtime.rs` but lives here so the monitor module is self-contained.
/// Returns the OSC address for `Osc` events and the destination string
/// for every other variant; both are always populated.
fn sched_event_destination(event: &SchedEvent) -> &str {
    match event {
        SchedEvent::NoteOn { destination, .. }
        | SchedEvent::NoteOff { destination, .. }
        | SchedEvent::Cc { destination, .. }
        | SchedEvent::PitchBend { destination, .. }
        | SchedEvent::ChannelPressure { destination, .. }
        | SchedEvent::PolyAftertouch { destination, .. }
        | SchedEvent::ParamValue { destination, .. } => destination.as_str(),
        SchedEvent::Osc { address, .. } => address.as_str(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ringbuf::traits::Consumer;

    fn note(dest: &str) -> SchedEvent {
        SchedEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            destination: dest.to_owned().into(),
        }
    }

    #[test]
    fn pair_provisions_zero_tracks_by_default() {
        let (taps, readers) = pair(0);
        assert_eq!(taps.track_count(), 0);
        assert!(readers.track_audio.is_empty());
    }

    #[test]
    fn push_master_round_trips() {
        let (mut taps, mut readers) = pair_with_capacity(0, 16, 4);
        taps.push_master(&[0.1, 0.2, 0.3, 0.4]);
        let mut buf = Vec::new();
        while let Some(v) = readers.master_audio.try_pop() {
            buf.push(v);
        }
        assert_eq!(buf, vec![0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn push_master_drops_newest_on_overrun() {
        let (mut taps, mut readers) = pair_with_capacity(0, 4, 4);
        // Push 8 samples through a 4-slot ring: only the first 4
        // make it; subsequent pushes are dropped so the audio thread
        // never blocks.
        for i in 0..8 {
            taps.push_master(&[i as f32]);
        }
        let mut buf = Vec::new();
        while let Some(v) = readers.master_audio.try_pop() {
            buf.push(v);
        }
        assert_eq!(buf, vec![0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn push_event_round_trips() {
        let (mut taps, mut readers) = pair_with_capacity(0, 16, 4);
        taps.push_event(MonitorEvent {
            tick: Ticks::from(0_i64),
            frame_offset: 0,
            wall_clock: SystemTime::now(),
            source_track: None,
            source_name: "master".into(),
            destination: "synth:default".into(),
            event: note("synth:default"),
        });
        let drained = readers.midi_events.try_pop();
        assert!(drained.is_some());
    }

    #[test]
    fn push_event_drops_newest_on_overrun() {
        let (mut taps, mut readers) = pair_with_capacity(0, 4, 2);
        for i in 0_i64..4 {
            taps.push_event(MonitorEvent {
                tick: Ticks::from(i),
                frame_offset: 0,
                wall_clock: SystemTime::now(),
                source_track: None,
                source_name: "master".into(),
                destination: "synth:default".into(),
                event: note("synth:default"),
            });
        }
        let mut ticks: Vec<i64> = Vec::new();
        while let Some(e) = readers.midi_events.try_pop() {
            ticks.push(e.tick);
        }
        // The first two land; later pushes are dropped because the
        // audio thread is non-blocking.
        assert_eq!(ticks, vec![0, 1]);
    }

    #[test]
    fn enroll_track_creates_per_track_ring() {
        let (mut taps, _readers) = pair(4);
        assert!(!taps.any_track_enrolled());
        let mut cons = taps.enroll_track(2, 16).expect("track exists");
        assert!(taps.any_track_enrolled());
        taps.push_track(2, &[1.0, 2.0]);
        taps.push_track(0, &[9.0, 9.0]);
        let mut buf = Vec::new();
        while let Some(v) = cons.try_pop() {
            buf.push(v);
        }
        assert_eq!(buf, vec![1.0, 2.0]);
    }

    #[test]
    fn enroll_track_out_of_range_returns_none() {
        let (mut taps, _r) = pair(1);
        assert!(taps.enroll_track(5, 16).is_none());
    }

    #[test]
    fn resize_tracks_preserves_existing_enrolment() {
        let (mut taps, _r) = pair(2);
        let _ = taps.enroll_track(0, 8);
        taps.resize_tracks(4);
        assert_eq!(taps.track_count(), 4);
        assert!(taps.any_track_enrolled());
    }
}
