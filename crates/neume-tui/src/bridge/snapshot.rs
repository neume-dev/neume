//! Typed snapshot the UI reads at 30 Hz.
//!
//! The audio thread never blocks the UI thread; instead the UI pulls
//! a fresh [`Snapshot`] each tick. Every field on the snapshot is a
//! defensive copy: the audio thread may grow [`neume_rt::Engine`] /
//! [`neume_live::Session`] over time, but the snapshot's interface
//! is a stable per-frame value the renderer can lean on without
//! reaching into engine internals.

use std::collections::VecDeque;
use std::sync::Arc;

use neume_dsl::{Program, Schedule};
use neume_live::Session;
use neume_rt::DispatchedEvent;

use crate::bridge::dsl::LoadedProgram;

/// Whether the UI is in composition or improv mode.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    /// Editing the `.neu` source offline.
    #[default]
    Composition,
    /// Driving a live session.
    Improv,
}

/// Snapshot of an active tempo ramp - target BPM and bars until the
/// ramp completes - displayed by the transport bar.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RampSnapshot {
    /// BPM at the ramp endpoint.
    pub target_bpm: f64,
    /// Bars (under the current meter) until the ramp completes.
    pub bars_remaining: f64,
}

/// Transport telemetry copied each frame.
#[derive(Clone, Debug)]
pub struct TransportSnapshot {
    /// Tempo in BPM.
    pub bpm: f64,
    /// Beats per bar (numerator).
    pub beats_per_bar: u32,
    /// Beat unit (denominator).
    pub beat_unit: u32,
    /// Pulses per quarter.
    pub ppq: u32,
    /// Current play-head tick.
    pub tick: i64,
    /// Absolute audio frame counter.
    pub frame: u64,
    /// Sample rate in frames per second.
    pub sample_rate: u32,
    /// `true` when the transport is rolling.
    pub playing: bool,
    /// Active tempo ramp, if any.
    pub active_ramp: Option<RampSnapshot>,
}

impl TransportSnapshot {
    /// Decompose the current `tick` into `(bar, beat, sub)` under the
    /// current meter and PPQ. Bars and beats are 1-based; sub is a
    /// 0-based tick offset within the beat.
    #[must_use]
    pub fn bars_beats_ticks(&self) -> (u64, u32, u32) {
        let ppq = u64::from(self.ppq.max(1));
        let bpb = u64::from(self.beats_per_bar.max(1));
        let total_beats = (self.tick.max(0) as u64) / ppq;
        let sub = (self.tick.max(0) as u64) % ppq;
        let bar = total_beats / bpb + 1;
        let beat = (total_beats % bpb) as u32 + 1;
        (bar, beat, sub as u32)
    }
}

impl Default for TransportSnapshot {
    fn default() -> Self {
        Self {
            bpm: neume_rt::DEFAULT_BPM,
            beats_per_bar: 4,
            beat_unit: 4,
            ppq: neume_rt::DEFAULT_PPQ,
            tick: 0,
            frame: 0,
            sample_rate: neume_rt::DEFAULT_SAMPLE_RATE,
            playing: false,
            active_ramp: None,
        }
    }
}

/// One status message in the rolling buffer.
#[derive(Clone, Debug)]
pub struct StatusMessage {
    /// Human-readable text.
    pub text: String,
    /// `true` if the message represents an error condition (the
    /// status bar then renders it in the alert palette).
    pub error: bool,
}

/// A pull of UI-relevant state.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Active mode.
    pub mode: Mode,
    /// Currently-loaded program, if any. `None` when the user hasn't
    /// opened a file yet.
    pub loaded: Option<LoadedProgram>,
    /// Convenience alias for `loaded.as_ref().map(|l| Arc::clone(&l.program))`.
    pub program: Option<Arc<Program>>,
    /// Convenience alias for the schedule.
    pub schedule: Option<Arc<Schedule>>,
    /// Materialised live session, if the program has been lifted into
    /// one. `None` when the user is still authoring.
    pub session: Option<Arc<Session>>,
    /// Transport state.
    pub transport: TransportSnapshot,
    /// Pending events in the scheduler.
    pub queued_events: usize,
    /// Recently-dispatched events (capped at 256).
    pub recent_dispatched: VecDeque<DispatchedEvent>,
    /// Per-track stereo peak meters `(left, right)`. Mirrors
    /// `Session.tracks` index order.
    /// TODO: requires engine support for per-track peak metering.
    pub mixer_peaks: Vec<(f32, f32)>,
    /// MIDI output ports discovered at startup.
    pub midi_ports: Vec<String>,
    /// Audio-dropout counter; the engine increments and the snapshot
    /// observes.
    /// TODO: requires engine support for dropout reporting.
    pub audio_dropouts: u32,
    /// Audio thread CPU percentage `[0.0, 1.0]`.
    /// TODO: requires engine support for CPU telemetry.
    pub cpu_pct: f32,
    /// Status / log lines (most recent at the back; capped at 64).
    pub messages: VecDeque<StatusMessage>,
    /// Per-track `(playing_scene, pending_scene)` derived from the
    /// launcher. Mirrors `Session.tracks` index order.
    pub track_states: Vec<TrackPlayState>,
    /// Most-recent multiline popup body. Rendered by the
    /// [`crate::widgets::genre_tree`] overlay (and any future
    /// JSON-dump overlays). `None` hides the overlay.
    pub popup: Option<String>,
    /// Active synth voices reported by the live runtime.
    pub voice_count: usize,
    /// Master EBU R128 momentary loudness, in LUFS.
    pub master_lufs_momentary: f32,
    /// Master EBU R128 short-term loudness (3 s), in LUFS.
    pub master_lufs_short_term: f32,
    /// Master EBU R128 gated integrated loudness, in LUFS.
    pub master_lufs_integrated: f32,
    /// Master true-peak on the left channel, in dBTP.
    pub master_true_peak_l: f32,
    /// Master true-peak on the right channel, in dBTP.
    pub master_true_peak_r: f32,
    /// Most-recent master spectrum frame.
    pub master_spectrum: Option<Arc<neume_dsp::SpectrumFrame>>,
    /// Per-track short-term LUFS, indexed by track position.
    pub track_lufs_short_term: Vec<f32>,
    /// Per-track true-peak `(left_dbtp, right_dbtp)`.
    pub track_true_peak: Vec<(f32, f32)>,
    /// Per-track latest spectrum frame.
    pub track_spectrum: Vec<Option<Arc<neume_dsp::SpectrumFrame>>>,
    /// Recent master short-term LUFS values for the LUFS-widget
    /// histogram (newest at the back).
    pub master_lufs_history: VecDeque<f32>,
    /// `true` while the click track is enabled. Mirrored on the UI
    /// thread from the most recent `:click on / off` command so the
    /// status-bar indicator stays in sync without polling the runtime.
    pub click_enabled: bool,
    /// Count-in bars armed for the next play. Mirrored on the UI thread
    /// from the most recent `:count-in` command (or its key binding) so
    /// the transport bar can show the pending count-in without polling
    /// the runtime. `0` means no count-in is armed.
    pub count_in_bars: u32,
}

/// What a track is doing right now in launch terms.
///
/// The mixer fields (`volume_db`, `pan`, `mute`, `solo`, `armed`) are
/// an optimistic UI-side mirror of the runtime's authoritative per-track
/// state. Nudge and toggle handlers update them immediately so repeated
/// presses accumulate and every mixer widget reflects the change before
/// any runtime round-trip. They are seeded from `Session.tracks` whenever
/// the vector is sized.
#[derive(Clone, Debug, Default)]
pub struct TrackPlayState {
    /// Scene index of the currently playing clip on this track.
    pub playing: Option<usize>,
    /// Scene index of a launch waiting for its grid boundary.
    pub pending: Option<usize>,
    /// Track fader in dB; `0.0` is unity.
    pub volume_db: f32,
    /// Track pan in `[-1.0, 1.0]`.
    pub pan: f32,
    /// `true` if currently muted.
    pub mute: bool,
    /// `true` if currently soloed.
    pub solo: bool,
    /// `true` if armed for recording.
    pub armed: bool,
}

impl Snapshot {
    /// Push a status message, capping the buffer at 64 entries.
    pub fn push_message(&mut self, text: impl Into<String>, error: bool) {
        if self.messages.len() >= 64 {
            self.messages.pop_front();
        }
        self.messages.push_back(StatusMessage {
            text: text.into(),
            error,
        });
    }

    /// Most-recent status line, if any.
    #[must_use]
    pub fn last_message(&self) -> Option<&StatusMessage> {
        self.messages.back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_is_composition_mode() {
        let s = Snapshot::default();
        assert_eq!(s.mode, Mode::Composition);
        assert!(!s.transport.playing);
    }

    #[test]
    fn bars_beats_ticks_at_origin() {
        let t = TransportSnapshot::default();
        assert_eq!(t.bars_beats_ticks(), (1, 1, 0));
    }

    #[test]
    fn bars_beats_ticks_mid_bar() {
        // 5.5 beats in at 4/4, ppq 480 -> bar 2, beat 2, sub 240.
        let t = TransportSnapshot {
            tick: 480 * 5 + 240,
            ..TransportSnapshot::default()
        };
        let (bar, beat, sub) = t.bars_beats_ticks();
        assert_eq!(bar, 2);
        assert_eq!(beat, 2);
        assert_eq!(sub, 240);
    }

    #[test]
    fn push_message_caps_at_64() {
        let mut s = Snapshot::default();
        for i in 0..100 {
            s.push_message(format!("m{i}"), false);
        }
        assert_eq!(s.messages.len(), 64);
        assert_eq!(s.last_message().unwrap().text, "m99");
    }
}
