//! Clip / scene launching: convert user "play this clip" requests
//! into transport-aligned event schedules.
//!
//! `Launcher` holds a session reference, the current transport
//! state, and a queue of pending launches. Each tick advance flushes
//! launches whose grid boundary has passed.

use std::collections::HashMap;
use std::sync::Arc;

use neume_core::MidiEvent;
use neume_core::ticks::Ticks;
use neume_rt::Engine;
use neume_rt::PulseSource;
use neume_rt::SchedEvent;
use neume_solve::Edit;

use crate::anytime_runtime::AnytimeRuntimeError;
use crate::clip::Clip;
use crate::session::Session;
use crate::track::Track;

/// Reason a launch could not be queued.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    /// Track index out of bounds.
    #[error("no track at index {0}")]
    NoTrack(usize),
    /// Scene index out of bounds.
    #[error("no scene at index {0}")]
    NoScene(usize),
    /// Slot empty.
    #[error("clip slot ({track}, {scene}) is empty")]
    EmptySlot {
        /// Track index.
        track: usize,
        /// Scene index.
        scene: usize,
    },
    /// The slot holds an audio clip with no resolvable audio (empty
    /// samples and no loaded asset), so launching it would schedule
    /// nothing playable. Surfaced instead of a dead marker.
    #[error("audio clip ({track}, {scene}) has no playable samples")]
    EmptyAudioClip {
        /// Track index.
        track: usize,
        /// Scene index.
        scene: usize,
    },
}

/// An audio-clip playback edit produced by the launcher and drained by
/// the audio renderer after each [`Launcher::flush`]. The renderer
/// installs or drops the per-track [`neume_rt::clip_player::ClipPlayer`]
/// voice these describe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioClipEvent {
    /// An audio clip fired on `track` from `scene` at `fire_at`; the
    /// renderer installs and starts a voice for it.
    Activate {
        /// Track whose audio clip fired.
        track: usize,
        /// Scene column the clip lives in.
        scene: usize,
        /// Absolute tick the launch fired at.
        fire_at: Ticks,
    },
    /// Playback on `track` was stopped or superseded by a non-audio
    /// clip; the renderer drops any voice for it.
    Stop {
        /// Track whose voice should stop.
        track: usize,
    },
    /// Every track was cleared (transport seek / rewind); the renderer
    /// drops all voices.
    StopAll,
}

/// Result of a single-clip launch request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    /// The launch was queued and will fire at this absolute tick.
    Queued(Ticks),
    /// The track is muted, so nothing was queued. Distinguishable
    /// from a real launch queued at `now`.
    SkippedMuted,
}

impl LaunchOutcome {
    /// The absolute tick the launch will fire at, or `None` when the
    /// launch was skipped because the track is muted.
    #[must_use]
    pub fn queued_tick(self) -> Option<Ticks> {
        match self {
            LaunchOutcome::Queued(tick) => Some(tick),
            LaunchOutcome::SkippedMuted => None,
        }
    }
}

/// A pending launch waiting for its grid boundary.
#[derive(Clone, Debug)]
struct PendingLaunch {
    track: usize,
    scene: usize,
    /// Absolute tick at which the launch should fire.
    fire_at: Ticks,
    /// Arrangement intensity carried from the section that fired this
    /// launch. Session-view launches (clip / scene loops) set this to
    /// `None` so they play at their nominal velocity, independent of
    /// any arrangement section that happens to reference the same
    /// scene index.
    intensity: Option<f64>,
}

/// Launch queue + scheduler-bridge.
pub struct Launcher {
    /// Active beat authority. `None` retains the explicit `now` tick
    /// behavior used by isolated callers and test harnesses.
    pulse: Option<Arc<dyn PulseSource>>,
    /// Per-track "currently-playing scene index" map.
    playing: HashMap<usize, usize>,
    /// Pending launches sorted by `fire_at`.
    queue: Vec<PendingLaunch>,
    /// Audio-clip playback edits accumulated since the last
    /// [`Self::take_audio_events`] drain, in emission order. The audio
    /// renderer consumes these to install / drop clip-player voices.
    audio_events: Vec<AudioClipEvent>,
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Launcher {
    /// Construct an empty launcher.
    #[must_use]
    pub fn new() -> Self {
        Self {
            pulse: None,
            playing: HashMap::new(),
            queue: Vec::new(),
            audio_events: Vec::new(),
        }
    }

    /// Construct a launcher whose quantization follows `pulse`.
    #[must_use]
    pub fn with_pulse(pulse: Arc<dyn PulseSource>) -> Self {
        Self {
            pulse: Some(pulse),
            ..Self::new()
        }
    }

    /// Clear all launch state while retaining the wired pulse source.
    pub fn reset(&mut self) {
        self.playing.clear();
        self.queue.clear();
        self.audio_events.clear();
    }

    /// Resolve a launch-grid boundary through the wired pulse authority.
    #[must_use]
    pub fn next_boundary(
        &self,
        quantize: crate::session::LaunchQuantize,
        meter: neume_core::Meter,
        ppq: u32,
        now: Ticks,
    ) -> Ticks {
        let Some(pulse) = self.pulse.as_ref() else {
            return quantize.next_boundary(now, ppq, meter);
        };
        if matches!(quantize, crate::session::LaunchQuantize::None) {
            return now;
        }

        let frame = pulse.sample();
        let step = match quantize {
            crate::session::LaunchQuantize::None => return now,
            crate::session::LaunchQuantize::Bar => frame.quantum,
            crate::session::LaunchQuantize::HalfBar => frame.quantum / 2.0,
            crate::session::LaunchQuantize::Beat => 1.0,
            crate::session::LaunchQuantize::Sixteenth => 0.25,
        }
        .max(1.0 / f64::from(ppq.max(1)));
        let phase = if matches!(
            quantize,
            crate::session::LaunchQuantize::Bar | crate::session::LaunchQuantize::HalfBar
        ) {
            frame.phase.rem_euclid(step)
        } else {
            frame.beat.rem_euclid(step)
        };
        let epsilon = 1e-7;
        let beats_until = if phase <= epsilon || step - phase <= epsilon {
            0.0
        } else {
            step - phase
        };
        now.saturating_add((beats_until * f64::from(ppq)).ceil().max(0.0) as Ticks)
    }

    fn quantized_tick(&self, session: &Session, now: Ticks) -> Ticks {
        self.next_boundary(
            session.launch_quantize,
            session.meter,
            default_ppq(session),
            now,
        )
    }

    /// Schedule an edit on a live solver at the same musical boundary
    /// used for clip and scene launches.
    ///
    /// The returned tick is the exact commit boundary stamped onto the
    /// worker command.
    pub fn edit_anytime_solver(
        &self,
        session: &Session,
        voice: &str,
        now: Ticks,
        edit: Edit,
    ) -> Result<Ticks, AnytimeRuntimeError> {
        let fire_at = self.quantized_tick(session, now);
        session.edit_anytime_solver_at(voice, fire_at, edit)?;
        Ok(fire_at)
    }

    /// Drain the audio-clip playback edits accumulated since the last
    /// call, in emission order. The audio renderer applies each one to
    /// its per-track clip-player voices.
    pub fn take_audio_events(&mut self) -> Vec<AudioClipEvent> {
        std::mem::take(&mut self.audio_events)
    }

    /// Queue a single-clip launch. Muted tracks are gated here so a
    /// direct caller (test harness, scripted automation) cannot bypass
    /// `apply_command`'s mute check and accidentally queue a clip
    /// that the mixer would silence anyway. Returns
    /// [`LaunchOutcome::SkippedMuted`] with no enqueue when the track
    /// is muted (the caller observes `pending_count()` unchanged), and
    /// [`LaunchOutcome::Queued`] carrying the fire tick otherwise.
    /// Session-view launches carry no arrangement intensity, so the
    /// clip plays at its nominal velocity.
    pub fn launch_clip(
        &mut self,
        session: &Session,
        track: usize,
        scene: usize,
        now: Ticks,
    ) -> Result<LaunchOutcome, LaunchError> {
        let t = session
            .tracks
            .get(track)
            .ok_or(LaunchError::NoTrack(track))?;
        if scene >= session.scenes.len() {
            return Err(LaunchError::NoScene(scene));
        }
        if !t.has_clip(scene) {
            return Err(LaunchError::EmptySlot { track, scene });
        }
        // Reject an audio clip with no resolvable audio up front rather
        // than queuing a launch the renderer could only turn into
        // silence.
        if is_unplayable_audio(t, scene) {
            return Err(LaunchError::EmptyAudioClip { track, scene });
        }
        if t.mute {
            // Muted tracks: no-op, reported explicitly so a caller can
            // tell a skipped launch from one queued at `now`.
            return Ok(LaunchOutcome::SkippedMuted);
        }
        let fire_at = self.quantized_tick(session, now);
        self.enqueue_clip(track, scene, fire_at);
        Ok(LaunchOutcome::Queued(fire_at))
    }

    /// Queue one clip at an exact tick, bypassing launch quantization.
    ///
    /// Used by schedule swaps after their policy has already resolved the
    /// shared musical boundary.
    pub fn launch_clip_at(
        &mut self,
        session: &Session,
        track: usize,
        scene: usize,
        fire_at: Ticks,
    ) -> Result<LaunchOutcome, LaunchError> {
        let t = session
            .tracks
            .get(track)
            .ok_or(LaunchError::NoTrack(track))?;
        if scene >= session.scenes.len() {
            return Err(LaunchError::NoScene(scene));
        }
        if !t.has_clip(scene) {
            return Err(LaunchError::EmptySlot { track, scene });
        }
        if is_unplayable_audio(t, scene) {
            return Err(LaunchError::EmptyAudioClip { track, scene });
        }
        if t.mute {
            return Ok(LaunchOutcome::SkippedMuted);
        }
        self.enqueue_clip(track, scene, fire_at);
        Ok(LaunchOutcome::Queued(fire_at))
    }

    fn enqueue_clip(&mut self, track: usize, scene: usize, fire_at: Ticks) {
        // Single-clip-per-track: the new clip fully replaces whatever
        // this track was doing. Drop any pending launch for the track
        // (including a looping clip's self-requeue) and clear its
        // currently-playing entry so the old scene cannot resurrect
        // itself on the next flush.
        self.queue.retain(|p| p.track != track);
        self.playing.remove(&track);
        // The replacement supersedes any audio voice on the track; a
        // fresh audio clip re-activates on the next flush, a MIDI clip
        // leaves the track silent.
        self.audio_events.push(AudioClipEvent::Stop { track });
        self.queue.push(PendingLaunch {
            track,
            scene,
            fire_at,
            intensity: None,
        });
        self.queue.sort_by_key(|p| p.fire_at);
    }

    /// Queue a full-scene launch: fire every non-empty slot in
    /// `scene`'s column. Returns the absolute tick the launches will
    /// fire at.
    pub fn launch_scene(
        &mut self,
        session: &Session,
        scene: usize,
        now: Ticks,
    ) -> Result<Ticks, LaunchError> {
        if scene >= session.scenes.len() {
            return Err(LaunchError::NoScene(scene));
        }
        let fire_at = self.quantized_tick(session, now);
        for (track_idx, t) in session.tracks.iter().enumerate() {
            if t.has_clip(scene) && !t.mute && !is_unplayable_audio(t, scene) {
                // Single-clip-per-track: evict this track's prior
                // pending launch before enqueuing the scene's clip.
                self.queue.retain(|p| p.track != track_idx);
                self.playing.remove(&track_idx);
                self.audio_events
                    .push(AudioClipEvent::Stop { track: track_idx });
                self.queue.push(PendingLaunch {
                    track: track_idx,
                    scene,
                    fire_at,
                    intensity: None,
                });
            }
        }
        self.queue.sort_by_key(|p| p.fire_at);
        Ok(fire_at)
    }

    /// Queue a full-scene launch at an exact tick, bypassing
    /// `LaunchQuantize`. Used by the arrangement scheduler so a
    /// section declared `bars 16..24` fires at tick `16 * BAR` no
    /// matter what the launch quantize grid says. `intensity` is the
    /// fired section's intensity (`None` for a session-view scene
    /// launch); it is carried on each pending launch so a scene that
    /// appears in several arrangement sections fires at each section's
    /// own intensity.
    pub fn launch_scene_at(
        &mut self,
        session: &Session,
        scene: usize,
        fire_at: Ticks,
        intensity: Option<f64>,
    ) -> Result<Ticks, LaunchError> {
        if scene >= session.scenes.len() {
            return Err(LaunchError::NoScene(scene));
        }
        for (track_idx, t) in session.tracks.iter().enumerate() {
            if t.has_clip(scene) && !t.mute {
                // Arrangement sections are all enqueued up front at
                // distinct future fire times, so a prior pending launch
                // for this track belongs to an earlier section that
                // fires strictly before this one; it must not be
                // evicted here. Single-clip-per-track supersession is
                // instead enforced in flush, which stops a superseded
                // clip from requeuing once a later launch owns the track.
                self.queue.push(PendingLaunch {
                    track: track_idx,
                    scene,
                    fire_at,
                    intensity,
                });
            }
        }
        self.queue.sort_by_key(|p| p.fire_at);
        Ok(fire_at)
    }

    /// Flush every queued launch whose `fire_at` is <= `now`.
    /// Schedules the clip's events into the engine starting at
    /// `fire_at` and updates `playing`. Clips with a positive
    /// `loop_ticks` re-queue themselves so the pattern repeats
    /// until [`stop_track`](Self::stop_track) is called.
    pub fn flush(&mut self, session: &Session, engine: &Engine, now: Ticks) {
        let ppq = default_ppq(session);
        // Sample the tempo at the launch instant so loop lengths
        // computed in beats from an audio clip stay accurate even when
        // tempo automation is in flight.
        let bpm = engine.transport().bpm_at(now);
        let mut still_pending = Vec::with_capacity(self.queue.len());
        let mut fired = Vec::new();
        for launch in self.queue.drain(..) {
            if launch.fire_at > now {
                still_pending.push(launch);
                continue;
            }
            self.playing.insert(launch.track, launch.scene);
            schedule_clip(
                session,
                engine,
                launch.track,
                launch.scene,
                launch.fire_at,
                launch.intensity,
                ppq,
            );
            // Audio clips carry no scheduler events; instead the
            // renderer installs a clip-player voice. Emit the activation
            // so the audio thread starts (or restarts) the voice at this
            // fire tick. Emitted in fire order, so a supersession within
            // one flush is the last activation the renderer applies.
            if clip_is_playable_audio(session, launch.track, launch.scene) {
                self.audio_events.push(AudioClipEvent::Activate {
                    track: launch.track,
                    scene: launch.scene,
                    fire_at: launch.fire_at,
                });
            }
            fired.push(launch);
        }
        // Clips with a positive `loop_ticks` self-requeue at
        // `fire_at + loop_ticks` (session-view behaviour). Clips with
        // `None` play once (arrangement behaviour). Requeue only the
        // clip that still owns its track: if a later launch in this
        // same flush superseded an earlier one, the earlier clip's
        // `playing` entry no longer matches and it does not resurrect
        // itself.
        for launch in fired {
            if self.playing.get(&launch.track) != Some(&launch.scene) {
                continue;
            }
            // Audio clips loop inside their clip-player voice (driven by
            // `Clip::Audio.looping`), so the launcher does not re-queue
            // them; re-firing would restart the voice each period and
            // fight the internal loop. MIDI / automation clips re-queue
            // to re-dispatch their events every period.
            if clip_is_audio(session, launch.track, launch.scene) {
                continue;
            }
            if let Some(loop_len) = clip_loop_ticks(session, launch.track, launch.scene, bpm, ppq) {
                if loop_len > 0 {
                    still_pending.push(PendingLaunch {
                        track: launch.track,
                        scene: launch.scene,
                        fire_at: launch.fire_at + loop_len,
                        intensity: launch.intensity,
                    });
                }
            }
        }
        still_pending.sort_by_key(|p| p.fire_at);
        self.queue = still_pending;
    }

    /// Stop playback on a track immediately by clearing any future
    /// launches for it. Existing scheduled note-offs in the engine
    /// still fire to release held notes.
    pub fn stop_track(&mut self, track: usize) {
        self.playing.remove(&track);
        self.queue.retain(|p| p.track != track);
        self.audio_events.push(AudioClipEvent::Stop { track });
    }

    /// Number of pending (un-fired) launches.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.queue.len()
    }

    /// Earliest queued launch tick, if any.
    ///
    /// Headless replay uses this to advance directly between musical
    /// boundaries without scanning every intervening tick.
    #[must_use]
    pub fn next_pending_tick(&self) -> Option<Ticks> {
        self.queue.first().map(|pending| pending.fire_at)
    }

    /// Drop every pending launch and clear the "currently-playing"
    /// state. Used by transport seek / rewind to reset the launcher
    /// to a clean slate; the caller is responsible for re-arming
    /// any arrangement scenes whose start point covers the new
    /// transport position.
    pub fn clear(&mut self) {
        self.queue.clear();
        self.playing.clear();
        self.audio_events.push(AudioClipEvent::StopAll);
    }

    /// Which scene is currently playing on `track`, if any.
    #[must_use]
    pub fn playing_scene(&self, track: usize) -> Option<usize> {
        self.playing.get(&track).copied()
    }
}

/// PPQ used for the launch grid. PPQ itself is fixed across the
/// workspace at [`neume_rt::transport::DEFAULT_PPQ`]; the session is
/// taken so callers pass it uniformly and so the meter (which the
/// caller reads from the same session) rides alongside the PPQ into
/// the grid math.
fn default_ppq(_session: &Session) -> u32 {
    neume_rt::transport::DEFAULT_PPQ
}

fn schedule_clip(
    session: &Session,
    engine: &Engine,
    track_idx: usize,
    scene_idx: usize,
    base_tick: Ticks,
    intensity: Option<f64>,
    _ppq: u32,
) {
    let Some(track) = session.tracks.get(track_idx) else {
        return;
    };
    let Some(Some(clip)) = track.clip_slots.get(scene_idx) else {
        return;
    };
    let destination = route_destination(track);
    // `intensity` is the fired section's intensity, carried on the
    // pending launch. When present it scales the pattern's event
    // velocities; session-view launches carry `None` and so play at
    // their nominal velocity even if an arrangement section references
    // the same scene index.
    match clip {
        Clip::Midi { pattern, .. } => {
            if let Some(factor) = intensity {
                let scaled = scale_velocities(pattern, factor);
                engine.schedule_pattern(&scaled, base_tick, &destination);
            } else {
                engine.schedule_pattern(pattern, base_tick, &destination);
            }
            if let Some(bends) = session.ornament_bends.get(&track.name) {
                engine.schedule_pitch_bends(bends, base_tick, destination.as_str());
            }
        }
        Clip::Audio { .. } => {
            // Audio clips carry no scheduler events. `flush` emits an
            // [`AudioClipEvent::Activate`] for the audio renderer to
            // install a clip-player voice; there is nothing to schedule
            // into the engine here.
        }
        Clip::Automation {
            channel,
            cc,
            points,
            ..
        } => {
            // Materialise each automation point as a SchedEvent::Cc at
            // `base_tick + tick_offset`. `intensity` is applied to the
            // value so an arrangement section's intensity also scales
            // automation amplitudes proportionally.
            let scale = intensity.unwrap_or(1.0).clamp(0.0, 2.0);
            for (offset, value) in points {
                let scaled = (f64::from(*value) * scale).round().clamp(0.0, 127.0) as u8;
                engine.schedule(
                    base_tick + *offset,
                    SchedEvent::Cc {
                        channel: *channel,
                        cc: *cc,
                        value: scaled,
                        destination,
                    },
                );
            }
        }
    }
}

fn scale_velocities(
    pattern: &neume_core::Pattern<MidiEvent>,
    factor: f64,
) -> neume_core::Pattern<MidiEvent> {
    let factor = factor.clamp(0.0, 2.0);
    pattern.map(|ev| {
        let scaled = (f64::from(ev.velocity()) * factor)
            .round()
            .clamp(0.0, 127.0);
        ev.with_velocity(scaled as u8)
    })
}

fn clip_loop_ticks(
    session: &Session,
    track_idx: usize,
    scene_idx: usize,
    bpm: f64,
    ppq: u32,
) -> Option<Ticks> {
    let track = session.tracks.get(track_idx)?;
    let clip = track.clip_slots.get(scene_idx)?.as_ref()?;
    clip.loop_ticks(bpm, ppq)
}

/// `true` if the clip in `track`'s `scene` slot is an audio clip.
fn clip_is_audio(session: &Session, track_idx: usize, scene_idx: usize) -> bool {
    session
        .tracks
        .get(track_idx)
        .and_then(|t| t.clip_slots.get(scene_idx))
        .and_then(Option::as_ref)
        .is_some_and(Clip::is_audio)
}

/// `true` if the clip in `track`'s `scene` slot is an audio clip that
/// carries playable samples.
fn clip_is_playable_audio(session: &Session, track_idx: usize, scene_idx: usize) -> bool {
    matches!(
        session
            .tracks
            .get(track_idx)
            .and_then(|t| t.clip_slots.get(scene_idx))
            .and_then(Option::as_ref),
        Some(Clip::Audio { samples, .. }) if !samples.is_empty()
    )
}

/// `true` if `track`'s `scene` slot holds an audio clip with no
/// resolvable audio (empty samples). Used to reject a launch that
/// could only render silence.
fn is_unplayable_audio(track: &Track, scene_idx: usize) -> bool {
    matches!(
        track.clip_slots.get(scene_idx).and_then(Option::as_ref),
        Some(Clip::Audio { samples, .. }) if samples.is_empty()
    )
}

fn route_destination(track: &Track) -> neume_rt::Destination {
    if track.output.is_empty() {
        neume_rt::Destination::EMPTY
    } else {
        track.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::Clip;
    use crate::session::LaunchQuantize;
    use crate::track::Track;
    use neume_core::{MidiEvent, Pattern};
    use neume_rt::{Engine, SchedEvent, Transport};

    fn test_session() -> Session {
        let mut s = Session::new("p");
        s.launch_quantize = LaunchQuantize::None;
        s.add_scene("A");
        s.add_scene("B");
        let mut t = Track::midi("kick", 0);
        t.clip_slots = vec![
            Some(Clip::Midi {
                name: "boom".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 240, 36, 100, 9).unwrap()], "k"),
                loop_ticks: Some(1920),
            }),
            None,
        ];
        s.add_track(t);
        s
    }

    #[test]
    fn launch_clip_into_engine() {
        let s = test_session();
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        launcher.launch_clip(&s, 0, 0, 0).unwrap();
        launcher.flush(&s, &engine, 0);
        // After flush, the clip's note-on/note-off should be in the
        // scheduler; pump a block and confirm.
        let batch = engine.pump_block(48_000);
        assert!(
            batch
                .iter()
                .any(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
        );
        assert_eq!(launcher.playing_scene(0), Some(0));
    }

    #[test]
    fn launch_clip_interleaves_ornament_pitch_bends() {
        let mut session = test_session();
        session.ornament_bends.insert(
            "kick".to_owned(),
            Pattern::from_events(
                [neume_core::PitchBendEvent::new(12, 0, 1024, 9).unwrap()],
                "kick:bends",
            ),
        );
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        launcher.launch_clip(&session, 0, 0, 0).unwrap();
        launcher.flush(&session, &engine, 0);
        let batch = engine.pump_block(48_000);
        assert!(batch.iter().any(|event| matches!(
            event.event,
            SchedEvent::PitchBend {
                channel: 9,
                value: 1024,
                ..
            }
        )));
    }

    #[test]
    fn launch_scene_fires_every_slot_in_column() {
        let mut s = test_session();
        let mut t2 = Track::midi("hat", 0);
        t2.clip_slots = vec![
            Some(Clip::Midi {
                name: "tick".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 120, 42, 60, 9).unwrap()], "h"),
                loop_ticks: Some(1920),
            }),
            None,
        ];
        s.add_track(t2);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        launcher.launch_scene(&s, 0, 0).unwrap();
        launcher.flush(&s, &engine, 0);
        let batch = engine.pump_block(48_000);
        let note_ons = batch
            .iter()
            .filter(|e| matches!(e.event, SchedEvent::NoteOn { .. }))
            .count();
        // kick + hat = 2 NoteOns.
        assert_eq!(note_ons, 2);
    }

    #[test]
    fn launch_empty_slot_errors() {
        let s = test_session();
        let mut launcher = Launcher::new();
        let err = launcher.launch_clip(&s, 0, 1, 0).unwrap_err();
        assert!(matches!(err, LaunchError::EmptySlot { .. }));
    }

    #[test]
    fn launch_pending_until_grid() {
        let mut s = test_session();
        s.launch_quantize = LaunchQuantize::Bar;
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 100)
            .unwrap()
            .queued_tick()
            .unwrap();
        // Pending until tick 1920.
        launcher.flush(&s, &engine, 100);
        assert_eq!(launcher.pending_count(), 1);
        // After flushing past `fire_at` the clip fires, and a looping
        // clip immediately re-queues itself one loop length later.
        launcher.flush(&s, &engine, fire_at);
        assert_eq!(launcher.pending_count(), 1);
    }

    #[test]
    fn flushed_clip_reloops_next_period() {
        let s = test_session();
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 0)
            .unwrap()
            .queued_tick()
            .unwrap();
        // First fire.
        launcher.flush(&s, &engine, fire_at);
        let pending_after_first = launcher.pending_count();
        assert_eq!(
            pending_after_first, 1,
            "clip should self-requeue for the next loop"
        );
        // Second fire one loop later.
        launcher.flush(&s, &engine, fire_at + 1920);
        assert_eq!(launcher.pending_count(), 1);
        // stop_track clears the loop.
        launcher.stop_track(0);
        assert_eq!(launcher.pending_count(), 0);
    }

    #[test]
    fn stop_track_clears_queue() {
        let s = test_session();
        let mut launcher = Launcher::new();
        launcher.launch_clip(&s, 0, 0, 0).unwrap();
        launcher.stop_track(0);
        assert_eq!(launcher.pending_count(), 0);
    }

    #[test]
    fn launch_quantize_none_fires_at_next_pump() {
        // Quantize None => fire_at == now; first flush at that tick
        // drains the pending queue (one-shot, no re-queue).
        let mut s = test_session();
        s.launch_quantize = LaunchQuantize::None;
        // Use a non-looping clip so the queue empties on the first
        // flush rather than self-requeuing.
        s.tracks[0].clip_slots[0] = Some(Clip::Midi {
            name: "one".into(),
            pattern: Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "k"),
            loop_ticks: None,
        });
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 0)
            .unwrap()
            .queued_tick()
            .unwrap();
        assert_eq!(fire_at, 0);
        launcher.flush(&s, &engine, 0);
        assert_eq!(launcher.pending_count(), 0);
    }

    #[test]
    fn launch_quantize_bar_at_boundary_fires_immediately() {
        // At tick 0 we are on the bar; fire_at must equal `now`.
        let mut s = test_session();
        s.launch_quantize = LaunchQuantize::Bar;
        let mut launcher = Launcher::new();
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 0)
            .unwrap()
            .queued_tick()
            .unwrap();
        assert_eq!(fire_at, 0);
    }

    #[test]
    fn launch_quantize_bar_mid_bar_defers_to_next_bar() {
        let mut s = test_session();
        s.launch_quantize = LaunchQuantize::Bar;
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        // ppq=480 -> bar=1920. now=500 sits mid-bar; fire_at=1920.
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 500)
            .unwrap()
            .queued_tick()
            .unwrap();
        assert_eq!(fire_at, 1920);
        // A flush before the boundary leaves the queue untouched.
        launcher.flush(&s, &engine, 500);
        assert_eq!(launcher.pending_count(), 1);
    }

    #[test]
    fn internal_pulse_boundaries_match_transport_quantization() {
        let mut s = test_session();
        s.launch_quantize = LaunchQuantize::Bar;
        let transport = Transport::new();
        transport.set_ppq(480);
        transport.set_meter(4, 4);

        for now in [0, 1, 100, 500, 1919, 1920, 1921, 3839] {
            transport.set_tick(now);
            let pulse: Arc<dyn PulseSource> = Arc::new(transport.clone());
            let mut launcher = Launcher::with_pulse(pulse);
            let fire_at = launcher
                .launch_clip(&s, 0, 0, now)
                .unwrap()
                .queued_tick()
                .unwrap();
            assert_eq!(
                fire_at,
                s.launch_quantize.next_boundary(now, 480, s.meter),
                "boundary mismatch at tick {now}",
            );
        }
    }

    #[test]
    fn looping_clip_requeues_at_fire_at_plus_loop_ticks() {
        // After the first fire of a looping clip with loop_ticks=N,
        // the queue holds exactly one pending entry whose fire_at sits
        // N ticks later.
        let s = test_session();
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 0)
            .unwrap()
            .queued_tick()
            .unwrap();
        launcher.flush(&s, &engine, fire_at);
        assert_eq!(launcher.pending_count(), 1);
        // Drive forward by one loop period; clip fires and re-queues
        // for the *next* period.
        launcher.flush(&s, &engine, fire_at + 1920);
        assert_eq!(launcher.pending_count(), 1);
    }

    #[test]
    fn stop_track_clears_pending_only_for_that_track() {
        let mut s = test_session();
        let mut hat = Track::midi("hat", 0);
        hat.clip_slots = vec![
            Some(Clip::Midi {
                name: "tick".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 120, 42, 60, 9).unwrap()], "h"),
                loop_ticks: Some(1920),
            }),
            None,
        ];
        s.add_track(hat);
        let mut launcher = Launcher::new();
        launcher.launch_clip(&s, 0, 0, 0).unwrap();
        launcher.launch_clip(&s, 1, 0, 0).unwrap();
        assert_eq!(launcher.pending_count(), 2);
        launcher.stop_track(0);
        assert_eq!(launcher.pending_count(), 1);
    }

    #[test]
    fn launching_a_muted_track_clip_no_ops() {
        // `launch_clip` and `launch_scene` gate on `track.mute` so a
        // direct caller cannot bypass `apply_command`'s mute check.
        // Verify a muted track produces no pending launch and reports
        // the explicit skipped outcome rather than a tick.
        let mut s = test_session();
        s.tracks[0].mute = true;
        let mut launcher = Launcher::new();
        let outcome = launcher.launch_clip(&s, 0, 0, 0).unwrap();
        assert_eq!(outcome, LaunchOutcome::SkippedMuted);
        assert_eq!(outcome.queued_tick(), None);
        assert_eq!(launcher.pending_count(), 0);
    }

    #[test]
    fn launching_a_scene_skips_muted_tracks() {
        let mut s = test_session();
        s.tracks[0].mute = true;
        let mut launcher = Launcher::new();
        launcher.launch_scene(&s, 0, 0).unwrap();
        // The other tracks (if any) still enqueue; only the muted
        // one is skipped. test_session() has 2 tracks with clips in
        // scene 0, so pending should be 1 after muting track 0.
        assert!(launcher.pending_count() < s.tracks.iter().filter(|t| t.has_clip(0)).count());
    }

    #[test]
    fn launch_evicts_prior_same_track_loop() {
        // Launching a looping clip on a track that is already looping a
        // different scene must evict the old loop: single-clip-per-track.
        let mut s = Session::new("p");
        s.launch_quantize = LaunchQuantize::None;
        s.add_scene("A");
        s.add_scene("B");
        let mut t = Track::midi("kick", 0);
        t.clip_slots = vec![
            Some(Clip::Midi {
                name: "boom".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 240, 36, 100, 9).unwrap()], "k"),
                loop_ticks: Some(1920),
            }),
            Some(Clip::Midi {
                name: "snare".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 240, 38, 100, 9).unwrap()], "s"),
                loop_ticks: Some(1920),
            }),
        ];
        s.add_track(t);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        // Launch the looping clip in scene 0 and fire it at fire_at.
        launcher.launch_clip(&s, 0, 0, 0).unwrap();
        launcher.flush(&s, &engine, 0);
        assert_eq!(launcher.playing_scene(0), Some(0));
        assert_eq!(launcher.pending_count(), 1);
        // Launch the looping clip in scene 1 on the same track; the
        // prior loop is evicted at enqueue time, so flushing past the
        // next boundary leaves exactly one pending loop pointing at
        // scene 1 rather than two concurrent loops.
        launcher.launch_clip(&s, 0, 1, 0).unwrap();
        launcher.flush(&s, &engine, 1920);
        assert_eq!(launcher.pending_count(), 1);
        assert_eq!(launcher.playing_scene(0), Some(1));
    }

    #[test]
    fn launch_scene_at_keeps_earlier_section_pending_for_a_shared_track() {
        // The arrangement scheduler enqueues every section up front at
        // distinct future fire times. A track that appears in more than
        // one section (here scene 0 at tick 0 and scene 1 at tick 1920)
        // must keep both launches queued: the later section must not
        // evict the earlier one, which fires strictly before it.
        let mut s = Session::new("p");
        s.launch_quantize = LaunchQuantize::None;
        s.add_scene("A");
        s.add_scene("B");
        let mut t = Track::midi("kick", 0);
        // Arrangement clips play once (loop_ticks None).
        t.clip_slots = vec![
            Some(Clip::Midi {
                name: "boom".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 240, 36, 100, 9).unwrap()], "k"),
                loop_ticks: None,
            }),
            Some(Clip::Midi {
                name: "snare".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 240, 38, 100, 9).unwrap()], "s"),
                loop_ticks: None,
            }),
        ];
        s.add_track(t);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        launcher.launch_scene_at(&s, 0, 0, None).unwrap();
        launcher.launch_scene_at(&s, 1, 1920, None).unwrap();
        // Both sections stay queued; the tick-0 launch is not clobbered.
        assert_eq!(launcher.pending_count(), 2);
        launcher.flush(&s, &engine, 0);
        assert_eq!(launcher.playing_scene(0), Some(0));
        launcher.flush(&s, &engine, 1920);
        assert_eq!(launcher.playing_scene(0), Some(1));
    }

    #[test]
    fn arrangement_start_bar_uses_session_meter() {
        use neume_core::ticks::{Meter, QUARTER};
        // A 3/4 section declared at bar 4 must fire at
        // `4 * (3 * QUARTER)`, the meter-derived bar-4 tick (5760),
        // not the fixed-4/4 tick `4 * (4 * QUARTER)` (7680). The
        // arrangement scheduler converts bars to ticks through
        // `Session::bar_ticks`, which reads the session meter.
        let mut s = Session::new("p");
        s.launch_quantize = LaunchQuantize::None;
        s.set_meter(Meter::new(3, 4), 480);
        s.add_scene("A");
        let mut t = Track::midi("kick", 0);
        t.clip_slots = vec![Some(Clip::Midi {
            name: "boom".into(),
            pattern: Pattern::from_events([MidiEvent::new(0, 240, 36, 100, 9).unwrap()], "k"),
            loop_ticks: None,
        })];
        s.add_track(t);

        let ppq = neume_rt::transport::DEFAULT_PPQ;
        let bar_ticks = s.bar_ticks(ppq);
        assert_eq!(bar_ticks, 3 * QUARTER, "3/4 bar is three quarter-beats");
        let fire_at = 4 * bar_ticks;
        assert_eq!(fire_at, 4 * (3 * QUARTER));
        assert_ne!(fire_at, 4 * (4 * QUARTER), "must not use the 4/4 bar");

        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        // Mirror the runtime arrangement pre-queue: fire the section's
        // scene column at the meter-derived start tick.
        launcher.launch_scene_at(&s, 0, fire_at, None).unwrap();
        // One tick before the bar-4 boundary nothing has fired.
        launcher.flush(&s, &engine, fire_at - 1);
        assert_eq!(launcher.playing_scene(0), None);
        // At the meter-derived bar-4 tick the section fires.
        launcher.flush(&s, &engine, fire_at);
        assert_eq!(launcher.playing_scene(0), Some(0));
    }

    #[test]
    fn launch_scene_enqueues_one_per_non_empty_cell_in_column() {
        let mut s = test_session();
        // Add a second track with a clip in scene 0.
        let mut hat = Track::midi("hat", 0);
        hat.clip_slots = vec![
            Some(Clip::Midi {
                name: "tick".into(),
                pattern: Pattern::from_events([MidiEvent::new(0, 120, 42, 60, 9).unwrap()], "h"),
                loop_ticks: Some(1920),
            }),
            None,
        ];
        s.add_track(hat);
        // Third track with an empty slot in scene 0.
        s.add_track(Track::midi("idle", 2));
        let mut launcher = Launcher::new();
        launcher.launch_scene(&s, 0, 0).unwrap();
        // 2 non-empty cells -> 2 pending launches.
        assert_eq!(launcher.pending_count(), 2);
    }

    /// Read the velocity of the first `NoteOn` dispatched in the tick
    /// window `[at, at + 1)`, without advancing the transport past the
    /// window.
    fn first_note_on_velocity(engine: &Engine, at: Ticks) -> u8 {
        engine
            .pump_block_window(at, at + 1, 1)
            .into_iter()
            .find_map(|e| match e.event {
                SchedEvent::NoteOn { velocity, .. } => Some(velocity),
                _ => None,
            })
            .expect("a NoteOn should fire in the window")
    }

    fn single_scene_session(loop_ticks: Option<Ticks>) -> Session {
        let mut s = Session::new("p");
        s.launch_quantize = LaunchQuantize::None;
        s.add_scene("A");
        let mut t = Track::midi("kick", 0);
        t.clip_slots = vec![Some(Clip::Midi {
            name: "boom".into(),
            pattern: Pattern::from_events([MidiEvent::new(0, 240, 36, 100, 9).unwrap()], "k"),
            loop_ticks,
        })];
        s.add_track(t);
        s
    }

    #[test]
    fn repeated_section_intensity_is_per_section() {
        // Two arrangement sections referencing the same scene index at
        // different intensities must each scale that scene's clip by
        // their own intensity, not both by the first section's.
        let s = single_scene_session(None);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        // Section one fires at tick 0 with intensity 0.5; section two
        // fires at tick 1920 at nominal intensity 1.0.
        launcher.launch_scene_at(&s, 0, 0, Some(0.5)).unwrap();
        launcher.launch_scene_at(&s, 0, 1920, Some(1.0)).unwrap();
        launcher.flush(&s, &engine, 0);
        let first = first_note_on_velocity(&engine, 0);
        launcher.flush(&s, &engine, 1920);
        let second = first_note_on_velocity(&engine, 1920);
        // 100 * 0.5 = 50 for the first section, 100 * 1.0 = 100 for the
        // second: the repeat does not leak the first section's intensity.
        assert_eq!(first, 50);
        assert_eq!(second, 100);
        assert_ne!(first, second);
    }

    fn audio_session(looping: bool, samples: Vec<f32>) -> Session {
        let mut s = Session::new("p");
        s.launch_quantize = LaunchQuantize::None;
        s.add_scene("A");
        let mut t = Track::audio("take", 0);
        t.clip_slots = vec![Some(Clip::Audio {
            name: "loop".into(),
            samples,
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping,
            path: None,
        })];
        s.add_track(t);
        s
    }

    #[test]
    fn flush_emits_activation_for_audio_clip() {
        // Firing an audio clip records an `Activate` event for the
        // renderer and schedules no engine events (no dead marker).
        let s = audio_session(true, vec![0.5; 480]);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        launcher.launch_clip(&s, 0, 0, 0).unwrap();
        launcher.flush(&s, &engine, 0);
        let events = launcher.take_audio_events();
        assert!(
            events.iter().any(|e| matches!(
                e,
                AudioClipEvent::Activate {
                    track: 0,
                    scene: 0,
                    ..
                }
            )),
            "expected an audio activation, got {events:?}"
        );
        // No note / OSC events reach the engine for an audio clip.
        let batch = engine.pump_block(48_000);
        assert!(
            batch.is_empty(),
            "audio clip must schedule no engine events, got {batch:?}"
        );
    }

    #[test]
    fn looping_audio_clip_does_not_self_requeue() {
        // The clip-player voice loops internally, so the launcher leaves
        // the queue empty after firing a looping audio clip.
        let s = audio_session(true, vec![0.5; 480]);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        let fire_at = launcher
            .launch_clip(&s, 0, 0, 0)
            .unwrap()
            .queued_tick()
            .unwrap();
        launcher.flush(&s, &engine, fire_at);
        assert_eq!(
            launcher.pending_count(),
            0,
            "audio clips must not re-queue; the voice loops internally"
        );
        assert_eq!(launcher.playing_scene(0), Some(0));
    }

    #[test]
    fn launch_empty_audio_clip_is_rejected() {
        // An audio clip with no samples is rejected with a typed error
        // rather than queued as a launch that renders silence.
        let s = audio_session(false, Vec::new());
        let mut launcher = Launcher::new();
        let err = launcher.launch_clip(&s, 0, 0, 0).unwrap_err();
        assert!(matches!(err, LaunchError::EmptyAudioClip { .. }), "{err:?}");
        assert_eq!(launcher.pending_count(), 0);
    }

    #[test]
    fn stop_track_emits_stop_event() {
        let s = audio_session(true, vec![0.5; 480]);
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        launcher.launch_clip(&s, 0, 0, 0).unwrap();
        launcher.flush(&s, &engine, 0);
        let _ = launcher.take_audio_events();
        launcher.stop_track(0);
        let events = launcher.take_audio_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, AudioClipEvent::Stop { track: 0 })),
            "stop_track must emit a Stop event, got {events:?}"
        );
    }

    #[test]
    fn session_launch_ignores_arrangement_intensity() {
        // A session-view launch of a scene that also appears in the
        // arrangement (with an intensity) plays at nominal velocity:
        // the loop launch carries no intensity, so the arrangement
        // section's intensity does not bleed into it.
        let mut s = single_scene_session(Some(1920));
        s.arrangement.push(crate::session::ArrangementSection {
            name: "verse".into(),
            start_bar: 0,
            end_bar: 4,
            scene_index: 0,
            strategy: String::new(),
            scene_tag: String::new(),
            intensity: Some(0.5),
            click: None,
        });
        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        let mut launcher = Launcher::new();
        // Session-view scene launch: no arrangement intensity.
        launcher.launch_scene(&s, 0, 0).unwrap();
        launcher.flush(&s, &engine, 0);
        let vel = first_note_on_velocity(&engine, 0);
        assert_eq!(
            vel, 100,
            "session-view launch must ignore arrangement intensity"
        );
    }
}
