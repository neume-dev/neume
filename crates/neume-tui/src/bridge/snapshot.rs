//! Typed snapshot the UI reads at 30 Hz.
//!
//! The audio thread never blocks the UI thread. The UI retains the
//! owner-defined [`neume_live::RuntimeSnapshot`] as one per-frame
//! value and combines it only with interface-owned display state.

use std::collections::VecDeque;
use std::sync::Arc;

use neume_dsl::{Program, Schedule};
use neume_live::{RuntimeSnapshot, Session};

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

/// UI-owned transport grid used to display runtime ticks.
#[derive(Clone, Copy, Debug)]
pub struct TransportGrid {
    /// Beats per bar (numerator).
    pub beats_per_bar: u32,
    /// Beat unit (denominator).
    pub beat_unit: u32,
    /// Pulses per quarter.
    pub ppq: u32,
}

impl TransportGrid {
    /// Decompose `tick` into `(bar, beat, sub)` under the
    /// current meter and PPQ. Bars and beats are 1-based; sub is a
    /// 0-based tick offset within the beat.
    #[must_use]
    pub fn bars_beats_ticks(&self, tick: neume_core::ticks::Ticks) -> (u64, u32, u32) {
        let ppq = u64::from(self.ppq.max(1));
        let bpb = u64::from(self.beats_per_bar.max(1));
        let total_beats = (tick.max(0) as u64) / ppq;
        let sub = (tick.max(0) as u64) % ppq;
        let bar = total_beats / bpb + 1;
        let beat = (total_beats % bpb) as u32 + 1;
        (bar, beat, sub as u32)
    }
}

impl Default for TransportGrid {
    fn default() -> Self {
        Self {
            beats_per_bar: 4,
            beat_unit: 4,
            ppq: neume_engine::DEFAULT_PPQ,
        }
    }
}

/// UI-owned transport intent awaiting confirmation from the runtime.
///
/// Commands replace these optional values optimistically without
/// modifying the last owner-authored [`RuntimeSnapshot`]. Each value
/// clears when a later owner snapshot reports the requested state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PendingTransportIntent {
    playing: Option<bool>,
    tick: Option<PendingTickIntent>,
    bpm: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingTickIntent {
    target: neume_core::ticks::Ticks,
    owner_tick_at_request: neume_core::ticks::Ticks,
}

impl PendingTickIntent {
    fn confirmed_by(self, owner_tick: neume_core::ticks::Ticks) -> bool {
        use std::cmp::Ordering;
        match self.target.cmp(&self.owner_tick_at_request) {
            Ordering::Greater => owner_tick >= self.target,
            Ordering::Less => owner_tick < self.owner_tick_at_request,
            Ordering::Equal => owner_tick == self.target,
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
    /// Owner-defined runtime telemetry installed atomically at the UI
    /// snapshot boundary on each application tick.
    pub runtime: RuntimeSnapshot,
    /// UI-owned meter and PPQ used to display owner runtime ticks.
    pub transport: TransportGrid,
    /// Optimistic UI intent kept separate from owner runtime telemetry.
    pending_transport: PendingTransportIntent,
    /// Status / log lines (most recent at the back; capped at 64).
    pub messages: VecDeque<StatusMessage>,
    /// Per-track `(playing_scene, pending_scene)` derived from the
    /// launcher. Mirrors `Session.tracks` index order.
    pub track_states: Vec<TrackPlayState>,
    /// Most-recent multiline popup body. Rendered by the
    /// [`crate::widgets::genre_tree`] overlay and other multiline
    /// inspection overlays. `None` hides the overlay.
    pub popup: Option<String>,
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
    /// Install one complete owner-authored runtime value and clear any
    /// optimistic transport intent that it now confirms.
    pub fn install_runtime(&mut self, runtime: RuntimeSnapshot) {
        if self.pending_transport.playing == Some(runtime.playing) {
            self.pending_transport.playing = None;
        }
        if self
            .pending_transport
            .tick
            .is_some_and(|intent| intent.confirmed_by(runtime.transport_tick))
        {
            self.pending_transport.tick = None;
        }
        if self
            .pending_transport
            .bpm
            .is_some_and(|bpm| (bpm - runtime.bpm).abs() < f64::EPSILON)
        {
            self.pending_transport.bpm = None;
        }
        self.runtime = runtime;
    }

    /// Current transport playing state including unconfirmed UI intent.
    #[must_use]
    pub fn effective_playing(&self) -> bool {
        self.pending_transport
            .playing
            .unwrap_or(self.runtime.playing)
    }

    /// Current transport tick including unconfirmed UI intent.
    #[must_use]
    pub fn effective_transport_tick(&self) -> neume_core::ticks::Ticks {
        self.pending_transport
            .tick
            .map_or(self.runtime.transport_tick, |intent| intent.target)
    }

    /// Current BPM including unconfirmed UI intent.
    #[must_use]
    pub fn effective_bpm(&self) -> f64 {
        self.pending_transport.bpm.unwrap_or({
            if self.runtime.bpm > 0.0 {
                self.runtime.bpm
            } else {
                neume_engine::DEFAULT_BPM
            }
        })
    }

    /// Record an optimistic play-state request without editing telemetry.
    pub fn request_playing(&mut self, playing: bool) {
        self.pending_transport.playing = Some(playing);
    }

    /// Record an optimistic transport-position request without editing telemetry.
    pub fn request_transport_tick(&mut self, tick: neume_core::ticks::Ticks) {
        self.pending_transport.tick = Some(PendingTickIntent {
            target: tick,
            owner_tick_at_request: self.runtime.transport_tick,
        });
    }

    /// Record an optimistic tempo request without editing telemetry.
    pub fn request_bpm(&mut self, bpm: f64) {
        self.pending_transport.bpm = Some(bpm);
    }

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
        assert!(!s.runtime.playing);
        assert!(s.runtime.bpm.abs() < f64::EPSILON);
        assert!((s.effective_bpm() - neume_engine::DEFAULT_BPM).abs() < f64::EPSILON);
    }

    #[test]
    fn bars_beats_ticks_at_origin() {
        let grid = TransportGrid::default();
        assert_eq!(grid.bars_beats_ticks(0), (1, 1, 0));
    }

    #[test]
    fn bars_beats_ticks_mid_bar() {
        // 5.5 beats in at 4/4, ppq 480 -> bar 2, beat 2, sub 240.
        let grid = TransportGrid::default();
        let (bar, beat, sub) = grid.bars_beats_ticks(480 * 5 + 240);
        assert_eq!(bar, 2);
        assert_eq!(beat, 2);
        assert_eq!(sub, 240);
    }

    #[test]
    fn transport_intent_never_edits_the_owner_snapshot_and_clears_on_confirmation() {
        let mut snapshot = Snapshot::default();
        let owner_playing = snapshot.runtime.playing;
        let owner_tick = snapshot.runtime.transport_tick;
        let owner_bpm = snapshot.runtime.bpm;

        snapshot.request_playing(true);
        snapshot.request_transport_tick(960);
        snapshot.request_bpm(132.0);

        assert_eq!(snapshot.runtime.playing, owner_playing);
        assert_eq!(snapshot.runtime.transport_tick, owner_tick);
        assert!((snapshot.runtime.bpm - owner_bpm).abs() < f64::EPSILON);
        assert!(snapshot.effective_playing());
        assert_eq!(snapshot.effective_transport_tick(), 960);
        assert!((snapshot.effective_bpm() - 132.0).abs() < f64::EPSILON);

        let owner = RuntimeSnapshot {
            playing: true,
            transport_tick: 960,
            bpm: 132.0,
            peak_l: 0.25,
            schedule_swap_overflow_count: 7,
            ..RuntimeSnapshot::default()
        };
        snapshot.install_runtime(owner);

        assert_eq!(
            snapshot.pending_transport,
            PendingTransportIntent::default()
        );
        assert!(snapshot.runtime.playing);
        assert_eq!(snapshot.runtime.transport_tick, 960);
        assert!((snapshot.runtime.bpm - 132.0).abs() < f64::EPSILON);
        assert!((snapshot.runtime.peak_l - 0.25).abs() < f32::EPSILON);
        assert_eq!(snapshot.runtime.schedule_swap_overflow_count, 7);
    }

    #[test]
    fn forward_tick_intent_ignores_stale_owner_and_clears_after_crossing_target() {
        let mut snapshot = Snapshot::default();
        snapshot.install_runtime(RuntimeSnapshot {
            playing: true,
            transport_tick: 100,
            ..RuntimeSnapshot::default()
        });
        snapshot.request_transport_tick(1_000);

        snapshot.install_runtime(RuntimeSnapshot {
            playing: true,
            transport_tick: 100,
            ..RuntimeSnapshot::default()
        });
        assert_eq!(snapshot.effective_transport_tick(), 1_000);
        assert!(snapshot.pending_transport.tick.is_some());

        snapshot.install_runtime(RuntimeSnapshot {
            playing: true,
            transport_tick: 1_012,
            ..RuntimeSnapshot::default()
        });
        assert_eq!(snapshot.effective_transport_tick(), 1_012);
        assert!(snapshot.pending_transport.tick.is_none());
    }

    #[test]
    fn rewind_tick_intent_ignores_stale_owner_and_clears_after_backward_jump() {
        let mut snapshot = Snapshot::default();
        snapshot.install_runtime(RuntimeSnapshot {
            playing: true,
            transport_tick: 1_000,
            ..RuntimeSnapshot::default()
        });
        snapshot.request_transport_tick(0);

        snapshot.install_runtime(RuntimeSnapshot {
            playing: true,
            transport_tick: 1_000,
            ..RuntimeSnapshot::default()
        });
        assert_eq!(snapshot.effective_transport_tick(), 0);
        assert!(snapshot.pending_transport.tick.is_some());

        snapshot.install_runtime(RuntimeSnapshot {
            playing: true,
            transport_tick: 12,
            ..RuntimeSnapshot::default()
        });
        assert_eq!(snapshot.effective_transport_tick(), 12);
        assert!(snapshot.pending_transport.tick.is_none());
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
