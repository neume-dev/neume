//! Per-track audio mix-down with pre/post-fader sends and return
//! tracks. Implements the routing model Ableton Live uses on its
//! mixer:
//!
//! - **MIDI tracks** take audio from one of the synth's per-MIDI-channel
//!   stereo outputs.
//! - **Audio tracks** take audio from their own playback: a launched
//!   `Clip::Audio` drives a per-track [`neume_rt::clip_player::ClipPlayer`]
//!   voice that the mix-down renders into the track buffer.
//! - **Send (return) tracks** take audio from a per-send accumulator
//!   bus. A return track may itself send to a higher-indexed return
//!   track (return-to-return chain), exactly like Ableton allows for
//!   returns later in the track list.
//! - **Master track** receives the summed contributions of every
//!   regular and return track, runs its own effect chain, applies
//!   its own gain and pan, and finally a peak limiter ceiling at
//!   `-1 dB` before reaching cpal.
//!
//! Per-track signal chain, from input to master:
//!
//! ```text
//!     raw input  ──►  effects chain  ──┬──►  Pre-fader send taps
//!                                       ▼
//!                                    fader (volume_db) + pan
//!                                       │
//!                                       ├──►  Post-fader send taps
//!                                       ▼
//!                                    master mix bus
//! ```
//!
//! Muted tracks contribute nothing to either the master or any send
//! bus. When any track is soloed, every non-solo non-Master track is
//! suppressed in master *and* in its sends, matching Live's default
//! Solo-In-Place mode.
//!
//! Allocations are confined to construction and [`MixDown::rebuild`].
//! [`MixDown::render`] never allocates: it reuses preallocated
//! per-channel, per-track, and per-send buffers.

use std::collections::HashMap;

use neume_rt::AudioBusChannel;
use neume_rt::clip_player::{ClipPlayer, ClipSource};
use neume_synth::DefaultSynth;

use crate::clip::Clip;
use crate::effect::{EffectChain, EffectChainTransferPlan};
use crate::hardware_routing::{ResolvedHardwareOutputMap, ResolvedHardwareOutputSource};
use crate::mixer::{db_to_gain, pan_law};
use crate::session::{Session, TrackGroupState};
use crate::stems::{ResolvedStemSource, StemCapture, StemStage};
use crate::track::{SendMode, Track, TrackKind};

/// Floor in dB below which a send level is treated as muted, so that
/// `f32::NEG_INFINITY` and any user-set `-inf dB` value contribute
/// no samples to the bus.
const SEND_MUTE_FLOOR_DB: f32 = -90.0;

/// Allocation-free scalar witness for mixer configuration compatibility.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixDownStateProjection {
    /// Audio sample rate used by every stateful DSP node.
    pub sample_rate: f32,
    /// Maximum callback block size used by preallocated buffers.
    pub max_frames: usize,
}

/// Bounded control-side projection of mixer state that cannot be inferred
/// from the session source alone.
///
/// Callers allocate this once with [`Self::with_capacity`], then
/// [`MixDown::project_runtime_state`] fills it without growing. The projected
/// clip identities let a full-session reload decide every cursor
/// preservation or reset outcome before its callback-time commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MixDownRuntimeStateProjection {
    active_audio_clips: Vec<ProjectedAudioClipState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProjectedAudioClipState {
    track: usize,
    scene: Option<usize>,
}

impl MixDownRuntimeStateProjection {
    /// Allocate room for at most `track_capacity` active clip players.
    #[must_use]
    pub fn with_capacity(track_capacity: usize) -> Self {
        Self {
            active_audio_clips: Vec::with_capacity(track_capacity),
        }
    }
}

/// Result of one bounded mixer runtime-state projection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MixDownRuntimeProjectionReport {
    /// Active players copied into the projection.
    pub copied: usize,
    /// Active players omitted because the supplied capacity was too small.
    pub overflow: usize,
}

/// Why an active source audio player could not move to the candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioClipTransferResetReason {
    /// The old activation path did not retain a scene identity.
    UnknownScene,
    /// The named track no longer exists or changed kind.
    RemovedOrChangedTrack,
    /// The named scene no longer exists.
    RemovedScene,
    /// The target clip cell or its audio asset changed.
    ChangedClip,
    /// DSP configuration changed, so cursor transfer is unsafe.
    AudioConfigurationChanged,
}

/// One active source audio player left with the old mixer for deferred
/// teardown instead of being copied or silently discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnmatchedAudioClipState {
    /// Source track index.
    pub track: usize,
    /// Source scene index when the activation retained one.
    pub scene: Option<usize>,
    /// Why the state was not transferred.
    pub reason: AudioClipTransferResetReason,
}

/// Preservation decisions for one applied mixer state transfer.
#[derive(Clone, Debug, Default)]
pub struct MixDownStateTransferReport {
    /// Effect nodes moved with their live DSP state and tails.
    pub effects_preserved: usize,
    /// Fresh candidate effect nodes retained after additions or edits.
    pub effects_reset: usize,
    /// Old effect nodes retained for deferred teardown after removals.
    pub effects_dropped: usize,
    /// Audio clip players moved with their cursor and loop phase.
    pub audio_clips_preserved: usize,
    /// Active audio clip players retained by the old mixer.
    pub unmatched_audio_clips: Vec<UnmatchedAudioClipState>,
}

#[derive(Clone, Copy, Debug)]
struct ClipCellTransfer {
    candidate_track: Option<usize>,
    candidate_scene: Option<usize>,
    reset_reason: AudioClipTransferResetReason,
}

struct TrackStateTransfer {
    candidate_track: Option<usize>,
    clip_cells: Vec<ClipCellTransfer>,
    active_clip: Option<(usize, usize, usize)>,
    effects: Option<EffectChainTransferPlan>,
}

/// A concrete, one-use mixer transfer prepared entirely on the control
/// side. Applied effect plans retain displaced nodes, so moving this
/// value into the existing deferred teardown path prevents callback
/// destruction.
pub struct MixDownStateTransfer {
    tracks: Vec<TrackStateTransfer>,
    report: MixDownStateTransferReport,
    audio_configuration_compatible: bool,
    applied: bool,
}

impl MixDownStateTransfer {
    /// Inspect static and applied preservation decisions.
    #[must_use]
    pub fn report(&self) -> &MixDownStateTransferReport {
        &self.report
    }

    /// Whether preparation proved that this exact source audio cell owns a
    /// live player whose cursor will move into the candidate mixer.
    pub(crate) fn preserves_source_audio_cell(&self, track: usize, scene: usize) -> bool {
        self.tracks
            .get(track)
            .and_then(|transfer| transfer.active_clip)
            .is_some_and(|(source_scene, _, _)| source_scene == scene)
    }
}

/// Identity validation failures during mixer transfer preparation.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MixDownTransferError {
    /// Track names must be unique within each participating session.
    #[error("{side} session has duplicate track identity `{name}`")]
    DuplicateTrack {
        /// `source` or `candidate`.
        side: &'static str,
        /// Repeated track name.
        name: String,
    },
    /// Scene names must be unique within each participating session.
    #[error("{side} session has duplicate scene identity `{name}`")]
    DuplicateScene {
        /// `source` or `candidate`.
        side: &'static str,
        /// Repeated scene name.
        name: String,
    },
}

/// Per-block mix-down engine. Holds preallocated buffers sized to a
/// maximum block size and a snapshot of the session's effect chains
/// instantiated at the audio thread's sample rate.
pub struct MixDown {
    sample_rate: f32,
    max_frames: usize,
    /// One stereo buffer per MIDI channel `0..=15`. Filled by
    /// [`DefaultSynth::render_block_per_channel`].
    channel_bufs: Vec<Vec<f32>>,
    /// One stereo work buffer per track in the session. Sized to
    /// `max_frames * 2`; reset to zero each block.
    track_bufs: Vec<Vec<f32>>,
    /// Effects chains in track-index order. Empty chains for tracks
    /// with no effects.
    chains: Vec<EffectChain>,
    /// Active audio-clip voice per track, indexed by absolute track
    /// index. `Some` while a `Clip::Audio` is playing on the track;
    /// the launcher's fire drives [`Self::activate_audio_clip`] and a
    /// stop / eviction drives [`Self::stop_audio_clip`]. A one-shot
    /// voice auto-stops at the end of its source but stays in the slot
    /// (rendering silence) until superseded.
    clip_players: Vec<Option<ClipPlayer>>,
    /// Scene identity retained beside each audio player. Activations
    /// that use the cell-aware API populate it; legacy source-only
    /// activations remain explicitly untransferable.
    clip_player_scenes: Vec<Option<usize>>,
    /// Send bus accumulator per return track. Keyed by the return
    /// track's absolute index in `Session.tracks`. Indices that do
    /// not correspond to a return track hold empty buffers but are
    /// allocated so iteration can be index-direct without bounds
    /// branching.
    send_bus: Vec<Vec<f32>>,
    /// Master mix-bus.
    master: Vec<f32>,
    /// Final peak limiter applied to the master before cpal.
    master_limiter: neume_dsp::Limiter,
    /// Last-block peak per track, post-fader. Indexed by track index.
    pub track_peaks: Vec<(f32, f32)>,
    /// One per-group summed-bus buffer, indexed by group index in
    /// `Session.groups`. Empty for VCA groups; used by submix groups
    /// to accumulate post-fader member signals.
    group_bus: Vec<Vec<f32>>,
    /// Resolved per-track VCA / submix state for the current
    /// session, recomputed on every [`Self::rebuild`]. Indexed by
    /// absolute track index. Falls back to neutral state on
    /// resolution failure so audio keeps flowing.
    group_state: Vec<TrackGroupState>,
    /// EBU R128 loudness + true-peak meter on the post-master,
    /// pre-limiter signal. Updated every block.
    pub master_loudness: neume_dsp::LoudnessMeter,
    /// STFT spectrum analyser on the post-master, pre-limiter signal.
    /// Updated every block; `latest_master_spectrum` holds the most
    /// recent frame.
    master_spectrum: neume_dsp::Spectrum,
    /// Most-recent master spectrum frame, if a hop completed in the
    /// last block.
    latest_master_spectrum: Option<std::sync::Arc<neume_dsp::SpectrumFrame>>,
    /// Per-track loudness meters, indexed by track index. Each meter
    /// observes the post-effect, pre-fader signal of its track.
    pub track_loudness: Vec<neume_dsp::LoudnessMeter>,
    /// Per-track spectrum analysers, indexed by track index.
    track_spectrum: Vec<neume_dsp::Spectrum>,
    /// Most-recent per-track spectrum frames; `None` until a hop fires.
    latest_track_spectrum: Vec<Option<std::sync::Arc<neume_dsp::SpectrumFrame>>>,
    /// Optional offline-only copies of buffers already produced by this
    /// traversal. Live rendering leaves this unset.
    offline_stems: Option<StemCapture>,
}

impl MixDown {
    /// Construct a mix-down engine at the given audio device sample
    /// rate, sized to mix `max_frames` per block. The engine starts
    /// with no tracks; call [`Self::rebuild`] once the session is
    /// known.
    #[must_use]
    pub fn new(sample_rate: f32, max_frames: usize) -> Self {
        let stereo_len = max_frames * 2;
        let mut master_limiter = neume_dsp::Limiter::new(sample_rate);
        master_limiter.set_params(neume_dsp::LimiterParams {
            ceiling_db: -1.0,
            release_ms: 80.0,
            lookahead_ms: 2.0,
        });
        let master_loudness = neume_dsp::LoudnessMeter::new(sample_rate);
        let master_spectrum =
            neume_dsp::Spectrum::new(sample_rate, neume_dsp::SpectrumParams::default());
        Self {
            sample_rate,
            max_frames,
            channel_bufs: (0..16).map(|_| vec![0.0; stereo_len]).collect(),
            track_bufs: Vec::new(),
            chains: Vec::new(),
            clip_players: Vec::new(),
            clip_player_scenes: Vec::new(),
            send_bus: Vec::new(),
            master: vec![0.0; stereo_len],
            master_limiter,
            track_peaks: Vec::new(),
            group_bus: Vec::new(),
            group_state: Vec::new(),
            master_loudness,
            master_spectrum,
            latest_master_spectrum: None,
            track_loudness: Vec::new(),
            track_spectrum: Vec::new(),
            latest_track_spectrum: Vec::new(),
            offline_stems: None,
        }
    }

    pub(crate) fn set_offline_stem_capture(&mut self, capture: StemCapture) {
        self.offline_stems = Some(capture);
    }

    pub(crate) fn finish_offline_stem_block(&mut self, final_output: &[f32]) {
        if let Some(capture) = &mut self.offline_stems {
            capture.finish_block(final_output);
        }
    }

    pub(crate) fn take_offline_stem_capture(&mut self) -> Option<StemCapture> {
        self.offline_stems.take()
    }

    /// Reinstantiate per-track buffers and effect chains for `session`.
    /// Called from the audio thread when the session is initially
    /// loaded and again for every prepared full-session commit.
    pub fn rebuild(&mut self, session: &Session) {
        let n = session.tracks.len();
        let stereo_len = self.max_frames * 2;
        self.track_bufs.clear();
        self.track_bufs.resize_with(n, || vec![0.0; stereo_len]);
        self.send_bus.clear();
        self.send_bus.resize_with(n, || vec![0.0; stereo_len]);
        self.chains.clear();
        self.chains.reserve(n);
        for t in &session.tracks {
            self.chains
                .push(EffectChain::from_slots(self.sample_rate, &t.effects));
        }
        // Preserve any in-flight audio-clip voices across a rebuild
        // (an effect-chain edit rebuilds mid-playback and must not cut
        // an audio clip). Surviving track indices keep their voice;
        // dropped tail indices release theirs. A session swap silences
        // audio clips explicitly through [`Self::clear_all_audio_clips`].
        self.clip_players.resize_with(n, || None);
        self.clip_player_scenes.resize(n, None);
        self.track_peaks.clear();
        self.track_peaks.resize(n, (0.0, 0.0));
        let g = session.groups.len();
        self.group_bus.clear();
        self.group_bus.resize_with(g, || vec![0.0; stereo_len]);
        // Resolve every group's contribution. On cycle / missing
        // member, fall back to neutral state: the mixer keeps
        // running, but the offending groups simply don't apply any
        // VCA gain or submix routing this block. (`from_program`
        // reports the same condition as a hard error so the user
        // sees it in the source-level diagnostics, but the audio
        // thread must never panic.)
        self.group_state = session.resolve_group_state().unwrap_or_else(|_| {
            (0..n)
                .map(|_| TrackGroupState {
                    vca_gain_db: 0.0,
                    vca_pan: 0.0,
                    ancestor_mute: false,
                    ancestor_solo: false,
                    submix_owner: None,
                })
                .collect()
        });
        self.track_loudness.clear();
        self.track_loudness
            .resize_with(n, || neume_dsp::LoudnessMeter::new(self.sample_rate));
        self.track_spectrum.clear();
        self.track_spectrum.resize_with(n, || {
            neume_dsp::Spectrum::new(self.sample_rate, neume_dsp::SpectrumParams::default())
        });
        self.latest_track_spectrum.clear();
        self.latest_track_spectrum.resize_with(n, || None);
    }

    /// Install and start an audio-clip voice on `track_idx` from
    /// `source`, replacing any voice already playing there. `looping`
    /// makes the voice repeat at the source's natural length; a
    /// one-shot voice plays through once and auto-stops. The voice
    /// renders at the mix-down's host sample rate, resampling the
    /// source on the fly when the rates differ. Out-of-range indices
    /// are ignored.
    pub fn activate_audio_clip(&mut self, track_idx: usize, source: ClipSource, looping: bool) {
        self.activate_audio_clip_with_scene(track_idx, None, source, looping);
    }

    /// Install and start an audio-clip voice while retaining the scene
    /// cell identity required by prepared full-reload transfer. The
    /// source-only [`Self::activate_audio_clip`] entry point deliberately
    /// records no scene and therefore resets on a later topology change.
    pub fn activate_audio_clip_cell(
        &mut self,
        track_idx: usize,
        scene_idx: usize,
        source: ClipSource,
        looping: bool,
    ) {
        self.activate_audio_clip_with_scene(track_idx, Some(scene_idx), source, looping);
    }

    fn activate_audio_clip_with_scene(
        &mut self,
        track_idx: usize,
        scene_idx: Option<usize>,
        source: ClipSource,
        looping: bool,
    ) {
        let Some(slot) = self.clip_players.get_mut(track_idx) else {
            return;
        };
        let player = ClipPlayer::new(source, self.sample_rate as u32);
        player.set_looping(looping);
        player.start();
        *slot = Some(player);
        self.clip_player_scenes[track_idx] = scene_idx;
    }

    /// Drop any audio-clip voice on `track_idx`, silencing its audio
    /// track from the next block. Out-of-range indices are ignored.
    pub fn stop_audio_clip(&mut self, track_idx: usize) {
        if let Some(slot) = self.clip_players.get_mut(track_idx) {
            *slot = None;
            self.clip_player_scenes[track_idx] = None;
        }
    }

    /// Drop every audio-clip voice. Used on a session swap and on a
    /// transport seek / rewind so stale audio never bleeds into the
    /// freshly launched state.
    pub fn clear_all_audio_clips(&mut self) {
        for (slot, scene) in self
            .clip_players
            .iter_mut()
            .zip(&mut self.clip_player_scenes)
        {
            *slot = None;
            *scene = None;
        }
    }

    /// `true` when `track_idx` carries an audio-clip voice that is
    /// currently rolling.
    #[must_use]
    pub fn audio_clip_playing(&self, track_idx: usize) -> bool {
        self.clip_players
            .get(track_idx)
            .and_then(Option::as_ref)
            .is_some_and(ClipPlayer::is_playing)
    }

    /// Copy the mixer configuration needed to decide whether stateful
    /// DSP and clip cursors are compatible. This projection is two
    /// scalar loads and performs no allocation.
    #[must_use]
    pub fn project_state(&self) -> MixDownStateProjection {
        MixDownStateProjection {
            sample_rate: self.sample_rate,
            max_frames: self.max_frames,
        }
    }

    /// Copy active audio-player identities into caller-owned bounded storage.
    /// Player cursors and DSP state remain in place until the prepared transfer
    /// is committed.
    pub fn project_runtime_state(
        &self,
        projection: &mut MixDownRuntimeStateProjection,
    ) -> MixDownRuntimeProjectionReport {
        projection.active_audio_clips.clear();
        let mut overflow = 0usize;
        for (track, (player, &scene)) in self
            .clip_players
            .iter()
            .zip(&self.clip_player_scenes)
            .enumerate()
        {
            if player.is_none() {
                continue;
            }
            if projection.active_audio_clips.len() == projection.active_audio_clips.capacity() {
                overflow = overflow.saturating_add(1);
                continue;
            }
            projection
                .active_audio_clips
                .push(ProjectedAudioClipState { track, scene });
        }
        MixDownRuntimeProjectionReport {
            copied: projection.active_audio_clips.len(),
            overflow,
        }
    }

    /// Prepare all track, effect-occurrence, and audio-cell identity
    /// maps for a later callback-time move. The candidate mixer must
    /// already have been built off-thread from `candidate_session`.
    pub fn prepare_state_transfer(
        source_session: &Session,
        candidate_session: &Session,
        source_mix: MixDownStateProjection,
        candidate_mix: MixDownStateProjection,
        source_runtime: &MixDownRuntimeStateProjection,
    ) -> Result<MixDownStateTransfer, MixDownTransferError> {
        let _source_tracks = unique_mix_track_names(source_session, "source")?;
        let candidate_tracks = unique_mix_track_names(candidate_session, "candidate")?;
        let _source_scenes = unique_mix_scene_names(source_session, "source")?;
        let candidate_scenes = unique_mix_scene_names(candidate_session, "candidate")?;
        let audio_configuration_compatible = source_mix == candidate_mix;

        let mut tracks = Vec::with_capacity(source_session.tracks.len());
        let mut effects_preserved = 0usize;
        let mut effects_reset = 0usize;
        let mut effects_dropped = 0usize;
        let mut matched_candidate_tracks = vec![false; candidate_session.tracks.len()];

        for source_track in &source_session.tracks {
            let candidate_track = candidate_tracks
                .get(source_track.name.as_str())
                .copied()
                .filter(|&index| candidate_session.tracks[index].kind == source_track.kind);
            if let Some(index) = candidate_track {
                matched_candidate_tracks[index] = true;
            }

            let effects = if audio_configuration_compatible {
                candidate_track.map(|candidate_index| {
                    let plan = EffectChainTransferPlan::prepare(
                        &source_track.effects,
                        &candidate_session.tracks[candidate_index].effects,
                    );
                    let report = plan.report();
                    effects_preserved += report.preserved;
                    effects_reset += report.reset;
                    effects_dropped += report.dropped;
                    plan
                })
            } else {
                None
            };
            if candidate_track.is_none() || !audio_configuration_compatible {
                effects_dropped += source_track.effects.len();
            }

            let mut clip_cells = Vec::with_capacity(source_session.scenes.len());
            for (source_scene_index, source_scene) in source_session.scenes.iter().enumerate() {
                let Some(candidate_track_index) = candidate_track else {
                    clip_cells.push(ClipCellTransfer {
                        candidate_track: None,
                        candidate_scene: None,
                        reset_reason: AudioClipTransferResetReason::RemovedOrChangedTrack,
                    });
                    continue;
                };
                let Some(&candidate_scene_index) = candidate_scenes.get(source_scene.name.as_str())
                else {
                    clip_cells.push(ClipCellTransfer {
                        candidate_track: Some(candidate_track_index),
                        candidate_scene: None,
                        reset_reason: AudioClipTransferResetReason::RemovedScene,
                    });
                    continue;
                };
                let source_clip = source_track
                    .clip_slots
                    .get(source_scene_index)
                    .and_then(Option::as_ref);
                let candidate_clip = candidate_session.tracks[candidate_track_index]
                    .clip_slots
                    .get(candidate_scene_index)
                    .and_then(Option::as_ref);
                let compatible_audio = audio_configuration_compatible
                    && matches!(source_clip, Some(Clip::Audio { .. }))
                    && source_clip == candidate_clip;
                clip_cells.push(ClipCellTransfer {
                    candidate_track: compatible_audio.then_some(candidate_track_index),
                    candidate_scene: compatible_audio.then_some(candidate_scene_index),
                    reset_reason: if audio_configuration_compatible {
                        AudioClipTransferResetReason::ChangedClip
                    } else {
                        AudioClipTransferResetReason::AudioConfigurationChanged
                    },
                });
            }
            tracks.push(TrackStateTransfer {
                candidate_track,
                clip_cells,
                active_clip: None,
                effects,
            });
        }

        for (candidate_index, candidate_track) in candidate_session.tracks.iter().enumerate() {
            if !matched_candidate_tracks[candidate_index] || !audio_configuration_compatible {
                effects_reset += candidate_track.effects.len();
            }
        }
        let mut report = MixDownStateTransferReport {
            effects_preserved,
            effects_reset,
            effects_dropped,
            audio_clips_preserved: 0,
            unmatched_audio_clips: Vec::with_capacity(source_session.tracks.len()),
        };
        for projected in &source_runtime.active_audio_clips {
            let Some(track_transfer) = tracks.get_mut(projected.track) else {
                report.unmatched_audio_clips.push(UnmatchedAudioClipState {
                    track: projected.track,
                    scene: projected.scene,
                    reason: AudioClipTransferResetReason::RemovedOrChangedTrack,
                });
                continue;
            };
            let Some(source_scene) = projected.scene else {
                report.unmatched_audio_clips.push(UnmatchedAudioClipState {
                    track: projected.track,
                    scene: None,
                    reason: AudioClipTransferResetReason::UnknownScene,
                });
                continue;
            };
            let Some(cell_transfer) = track_transfer.clip_cells.get(source_scene) else {
                report.unmatched_audio_clips.push(UnmatchedAudioClipState {
                    track: projected.track,
                    scene: projected.scene,
                    reason: AudioClipTransferResetReason::RemovedScene,
                });
                continue;
            };
            let (Some(candidate_track), Some(candidate_scene)) =
                (cell_transfer.candidate_track, cell_transfer.candidate_scene)
            else {
                report.unmatched_audio_clips.push(UnmatchedAudioClipState {
                    track: projected.track,
                    scene: projected.scene,
                    reason: cell_transfer.reset_reason,
                });
                continue;
            };
            track_transfer.active_clip = Some((source_scene, candidate_track, candidate_scene));
            report.audio_clips_preserved = report.audio_clips_preserved.saturating_add(1);
        }

        Ok(MixDownStateTransfer {
            tracks,
            report,
            audio_configuration_compatible,
            applied: false,
        })
    }

    /// Move compatible state from this source mixer into an already
    /// built candidate. Every allocation, map, effect construction, and
    /// clip load happened during preparation. This method performs only
    /// bounded indexing, `Option` moves, scalar copies, and pushes into
    /// exactly preallocated retirement/report storage.
    pub fn apply_state_transfer(
        &mut self,
        candidate: &mut MixDown,
        transfer: &mut MixDownStateTransfer,
    ) {
        assert!(
            !transfer.applied,
            "a mixer transfer can only be applied once"
        );
        assert_eq!(self.chains.len(), transfer.tracks.len());
        debug_assert_eq!(
            self.project_state() == candidate.project_state(),
            transfer.audio_configuration_compatible
        );

        for (source_track, track_transfer) in transfer.tracks.iter_mut().enumerate() {
            if let (Some(candidate_track), Some(effect_transfer)) = (
                track_transfer.candidate_track,
                track_transfer.effects.as_mut(),
            ) {
                effect_transfer.apply(
                    &mut self.chains[source_track],
                    &mut candidate.chains[candidate_track],
                );
            }

            let Some((_, candidate_track, candidate_scene)) = track_transfer.active_clip else {
                continue;
            };

            std::mem::swap(
                &mut self.clip_players[source_track],
                &mut candidate.clip_players[candidate_track],
            );
            let candidate_old_scene =
                candidate.clip_player_scenes[candidate_track].replace(candidate_scene);
            self.clip_player_scenes[source_track] = candidate_old_scene;
        }
        transfer.applied = true;
    }

    /// Render one audio block with optional per-track plugin-instrument
    /// buffers. When `plugin_outputs[idx]` is `Some(buf)`, the track's
    /// raw input is taken from that interleaved-stereo buffer instead
    /// of from the synth's per-MIDI-channel output. This is how
    /// plugin-instrument tracks (VST3 / CLAP) reach the mixer with the
    /// same fader / pan / send semantics as MIDI tracks.
    ///
    /// `plugin_outputs` is indexed by absolute track index; entries
    /// past the end are treated as `None`. The thin
    /// [`Self::render`] wrapper exists for the synth-only path.
    pub fn render_with_plugin_buffers(
        &mut self,
        session: &Session,
        synth: Option<&mut DefaultSynth>,
        plugin_outputs: &[Option<&[f32]>],
        frames: u32,
        out: &mut [f32],
    ) {
        self.render_inner(
            session,
            synth,
            plugin_outputs,
            &mut |_: usize, _: &mut [f32]| false,
            frames,
            out,
        );
    }

    /// Variant of [`Self::render_with_plugin_buffers`] that also lets
    /// the caller hook into the send-return processing pass. For
    /// every send-return track index the mixdown computes a stereo
    /// summed-bus buffer; the closure receives that buffer in place
    /// and can mutate it (for example by routing the audio through a
    /// [`PluginHost::process`] call wrapping a built-in DSP effect).
    /// When the closure leaves the buffer untouched (returning
    /// `false`) the mixdown falls back to running the per-track
    /// `EffectChain` as it would on the standard path.
    ///
    /// `param send.field = lfo(...)` parameter automation reaches the
    /// audio thread through the standard plugin pipeline; the caller
    /// is responsible for posting any per-block ParamValue events to
    /// the host before invoking this method.
    pub fn render_with_send_effect_hook<F>(
        &mut self,
        session: &Session,
        synth: Option<&mut DefaultSynth>,
        plugin_outputs: &[Option<&[f32]>],
        mut send_effect_hook: F,
        frames: u32,
        out: &mut [f32],
    ) where
        F: FnMut(usize, &mut [f32]) -> bool,
    {
        self.render_inner(
            session,
            synth,
            plugin_outputs,
            &mut send_effect_hook,
            frames,
            out,
        );
    }

    /// Render one audio block. Drains `synth` into per-channel
    /// buffers, runs the per-track pipeline and send routing, and
    /// writes the final interleaved-stereo master into `out`.
    pub fn render(
        &mut self,
        session: &Session,
        synth: Option<&mut DefaultSynth>,
        frames: u32,
        out: &mut [f32],
    ) {
        self.render_inner(
            session,
            synth,
            &[],
            &mut |_: usize, _: &mut [f32]| false,
            frames,
            out,
        );
    }

    fn render_inner<F>(
        &mut self,
        session: &Session,
        synth: Option<&mut DefaultSynth>,
        plugin_outputs: &[Option<&[f32]>],
        send_effect_hook: &mut F,
        frames: u32,
        out: &mut [f32],
    ) where
        F: FnMut(usize, &mut [f32]) -> bool,
    {
        let frames_usize = frames as usize;
        let stereo_len = frames_usize * 2;
        debug_assert!(stereo_len <= self.master.len());
        if let Some(capture) = &mut self.offline_stems {
            capture.begin_block(stereo_len);
        }

        // 1. Zero master + send buses + track work buffers (capped to
        //    this block's `stereo_len`).
        for s in self.master.iter_mut().take(stereo_len) {
            *s = 0.0;
        }
        for bus in &mut self.send_bus {
            for s in bus.iter_mut().take(stereo_len) {
                *s = 0.0;
            }
        }
        for buf in &mut self.track_bufs {
            for s in buf.iter_mut().take(stereo_len) {
                *s = 0.0;
            }
        }
        for bus in &mut self.group_bus {
            for s in bus.iter_mut().take(stereo_len) {
                *s = 0.0;
            }
        }

        // 2. Synth: render each MIDI channel into its own buffer.
        //    When `synth` is `None`, the channel buffers retain
        //    whatever the caller seeded (used by routing tests to
        //    drive deterministic signals through the mix path).
        if let Some(s) = synth {
            let mut channel_refs: Vec<&mut [f32]> = self
                .channel_bufs
                .iter_mut()
                .map(Vec::as_mut_slice)
                .collect();
            s.render_block_per_channel(&mut channel_refs, frames);
        }

        // 3. Determine solo state once. A track is "solo-active" if
        //    its own solo flag is set OR any of its ancestor groups
        //    has solo set; the latter propagates through
        //    [`Session::resolve_group_state`].
        let any_solo =
            session.tracks.iter().any(|t| t.solo) || session.groups.iter().any(|g| g.solo);

        // 4. First pass: process every non-Send, non-Master track,
        //    routing pre-fader sends from post-effect signal and
        //    post-fader sends from post-fader signal. Tracks that
        //    belong to a submix group route their post-fader signal
        //    into the group's bus instead of into the master.
        //
        //    Multiple voice tracks may share one synth MIDI channel
        //    (e.g. every drum voice routes through `ch=10`). The synth
        //    has already mixed every event for that channel into the
        //    single shared channel buffer; only the *first* MIDI track
        //    sharing a given midi_channel takes that buffer, so the
        //    sum at the master is 1x rather than Nx the synth audio.
        //    Per-voice routing differentiation (mute/solo/effects/fx
        //    sends per voice) belongs to plugin-instrument tracks via
        //    `plugin_outputs`.
        let mut midi_channel_claimed: [bool; 16] = [false; 16];
        for (idx, track) in session.tracks.iter().enumerate() {
            match track.kind {
                TrackKind::Midi => {
                    if let Some(Some(buf)) = plugin_outputs.get(idx) {
                        copy_channel_into(buf, &mut self.track_bufs[idx], stereo_len);
                    } else {
                        let ch = track.midi_channel as usize & 0x0F;
                        if midi_channel_claimed[ch] {
                            // A sibling track already owns this channel's
                            // synth audio for this block; render silence.
                            for s in self.track_bufs[idx].iter_mut().take(stereo_len) {
                                *s = 0.0;
                            }
                        } else {
                            copy_channel_into(
                                &self.channel_bufs[ch],
                                &mut self.track_bufs[idx],
                                stereo_len,
                            );
                            midi_channel_claimed[ch] = true;
                        }
                    }
                }
                TrackKind::Audio => {
                    // Render the track's active audio-clip voice (if
                    // any) into its work buffer. The voice mix-adds into
                    // the just-zeroed buffer; a stopped one-shot voice
                    // contributes silence.
                    if let Some(Some(player)) = self.clip_players.get(idx) {
                        player.render_interleaved(&mut self.track_bufs[idx][..stereo_len]);
                    }
                }
                TrackKind::Send | TrackKind::Master => {
                    continue;
                }
            }
            let gstate = self
                .group_state
                .get(idx)
                .cloned()
                .unwrap_or(TrackGroupState {
                    vca_gain_db: 0.0,
                    vca_pan: 0.0,
                    ancestor_mute: false,
                    ancestor_solo: false,
                    submix_owner: None,
                });
            // Solo-in-place: a non-solo track is silenced when any
            // solo is active anywhere (track OR group).
            let track_is_solo = track.solo || gstate.ancestor_solo;
            let solo_suppresses = any_solo && !track_is_solo;
            let mute_silences = (track.mute || gstate.ancestor_mute) && !track_is_solo;

            // Always run the effects chain so pre-fader send taps
            // see the post-effect signal.
            self.chains[idx].process_buffer(&mut self.track_bufs[idx][..stereo_len]);
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_copy(
                    ResolvedStemSource::Track(idx),
                    StemStage::TrackPostEffectsPreFader,
                    &self.track_bufs[idx][..stereo_len],
                );
            }

            // Pre-fader sends tap *before* the fader / pan / mute, so
            // they survive a fader cut and a channel mute. Solo-in-
            // place still suppresses them (Live's default), matching
            // the existing project convention.
            if !solo_suppresses {
                tap_sends(
                    &track.sends,
                    SendMode::Pre,
                    &session.tracks,
                    &self.track_bufs[idx][..stereo_len],
                    &mut self.send_bus,
                    stereo_len,
                    1.0,
                );
            }

            if mute_silences || solo_suppresses {
                self.track_peaks[idx] = (0.0, 0.0);
                continue;
            }

            // Apply fader + VCA + pan, routing the result into either
            // the master or the owning submix bus.
            let effective_db = track.volume_db + gstate.vca_gain_db;
            let effective_pan = (track.pan + gstate.vca_pan).clamp(-1.0, 1.0);
            let (lpan, rpan) = pan_law(effective_pan);
            let g = db_to_gain(effective_db);
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_scaled(
                    ResolvedStemSource::Track(idx),
                    StemStage::TrackPostEffectsPostFader,
                    &self.track_bufs[idx][..stereo_len],
                    g * lpan,
                    g * rpan,
                );
            }
            let dest: &mut [f32] = if let Some(gi) = gstate.submix_owner {
                &mut self.group_bus[gi][..stereo_len]
            } else {
                &mut self.master[..stereo_len]
            };
            let (peak_l, peak_r) = apply_fader_into_buffer(
                effective_db,
                effective_pan,
                &self.track_bufs[idx][..stereo_len],
                dest,
            );
            self.track_peaks[idx] = (peak_l, peak_r);

            // Post-fader sends: tap the same gain-and-pan-scaled
            // signal. A post-fader send with a `-inf` fader (or a
            // muted channel) contributes zero because the scalar
            // gain collapses to zero, matching the audible contract.
            tap_sends_with_post_fader_gain(
                &track.sends,
                &session.tracks,
                &self.track_bufs[idx][..stereo_len],
                &mut self.send_bus,
                stereo_len,
                g * lpan,
                g * rpan,
            );
        }

        // 4b. Process every submix group: take its summed bus, apply
        //     the group's own fader / pan, write the result into the
        //     master bus, and tap any [`SendRoute`] entries into the
        //     send-return accumulators.
        for (gi, group) in session.groups.iter().enumerate() {
            if !group.submix {
                continue;
            }
            // Group mute kills both the master contribution and the
            // routed sends. Group solo, when no other solo source is
            // active, behaves like an in-place solo: members route
            // normally, the group itself routes normally.
            if group.mute && !group.solo {
                continue;
            }
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_copy(
                    ResolvedStemSource::Group(gi),
                    StemStage::GroupPreFader,
                    &self.group_bus[gi][..stereo_len],
                );
            }
            // The group bus is a dry sum. Apply the group fader and
            // pan, then mix it into the master.
            let lpan_rpan = pan_law(group.pan);
            let g_db = db_to_gain(group.volume_db);
            let l_gain = g_db * lpan_rpan.0;
            let r_gain = g_db * lpan_rpan.1;
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_scaled(
                    ResolvedStemSource::Group(gi),
                    StemStage::GroupPostFader,
                    &self.group_bus[gi][..stereo_len],
                    l_gain,
                    r_gain,
                );
            }
            // Copy the bus into a scratch slice so we can apply the
            // fader into master and also tap sends with the same
            // post-fader signal. The bus itself is held in
            // `self.group_bus[gi]`; we read it directly here.
            let (gbus_lo, gbus_hi) = self.group_bus.split_at_mut(gi);
            let _ = gbus_lo;
            let bus = &gbus_hi[0][..stereo_len];
            let mut i = 0;
            while i + 1 < stereo_len {
                self.master[i] += bus[i] * l_gain;
                self.master[i + 1] += bus[i + 1] * r_gain;
                i += 2;
            }
            // SendRoutes from this group go through the same per-
            // channel post-fader gain we just applied to master.
            for sr in &group.sends {
                if sr.amount_db <= SEND_MUTE_FLOOR_DB {
                    continue;
                }
                let Some(target_idx) = session
                    .tracks
                    .iter()
                    .position(|t| t.name == sr.return_name && t.kind == TrackKind::Send)
                else {
                    continue;
                };
                let send_gain = db_to_gain(sr.amount_db);
                // Pre vs post: pre taps the raw bus, post taps the
                // bus through the group's own fader / pan.
                let (s_l, s_r) = match sr.mode {
                    SendMode::Pre => (send_gain, send_gain),
                    SendMode::Post => (l_gain * send_gain, r_gain * send_gain),
                };
                let dest = &mut self.send_bus[target_idx];
                let mut j = 0;
                while j + 1 < stereo_len {
                    dest[j] += bus[j] * s_l;
                    dest[j + 1] += bus[j + 1] * s_r;
                    j += 2;
                }
            }
        }

        // 5. Second pass: process Send (return) tracks in index order.
        //    Each return reads its accumulator bus, runs effects, then
        //    sends to higher-indexed returns and mixes to master.
        for idx in 0..session.tracks.len() {
            let track = &session.tracks[idx];
            if track.kind != TrackKind::Send {
                continue;
            }
            if is_silenced(track, any_solo) {
                self.track_peaks[idx] = (0.0, 0.0);
                continue;
            }
            // The bus accumulator IS the track's input. Move it into
            // the per-track work buffer so the effect chain doesn't
            // process the live accumulator (which would re-feedback
            // into itself when chained).
            let (work, bus) = self
                .track_bufs
                .get_mut(idx)
                .zip(self.send_bus.get_mut(idx))
                .expect("track and send bus indices align");
            for (w, b) in work
                .iter_mut()
                .take(stereo_len)
                .zip(bus.iter_mut().take(stereo_len))
            {
                *w = *b;
                *b = 0.0;
            }
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_copy(
                    ResolvedStemSource::Send(idx),
                    StemStage::SendPreEffectsPreFader,
                    &self.track_bufs[idx][..stereo_len],
                );
            }
            // Send-return hook: the caller can route the summed bus
            // audio through a `DspEffectHost::process` (or any other
            // PluginHost wrapping a Reverb / Delay / Compressor / ...
            // and addressed by `param send.field = lfo(...)`). When
            // the hook returns `true` the audio has already been
            // effected in place and the local effect chain is
            // bypassed; otherwise the chain runs as on the standard
            // path.
            let work_buf = &mut self.track_bufs[idx][..stereo_len];
            if !send_effect_hook(idx, work_buf) {
                self.chains[idx].process_buffer(work_buf);
            }
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_copy(
                    ResolvedStemSource::Send(idx),
                    StemStage::SendPostEffectsPreFader,
                    &self.track_bufs[idx][..stereo_len],
                );
            }
            // Return-to-return: only sends to *higher-indexed* return
            // tracks are honored, matching Live's rule. A backward
            // send would create a feedback loop.
            tap_sends_higher_only(
                idx,
                &track.sends,
                SendMode::Pre,
                &session.tracks,
                &self.track_bufs[idx][..stereo_len],
                &mut self.send_bus,
                stereo_len,
                1.0,
            );
            let (lpan, rpan) = pan_law(track.pan);
            let g = db_to_gain(track.volume_db);
            if let Some(capture) = &mut self.offline_stems {
                capture.capture_scaled(
                    ResolvedStemSource::Send(idx),
                    StemStage::SendPostEffectsPostFader,
                    &self.track_bufs[idx][..stereo_len],
                    g * lpan,
                    g * rpan,
                );
            }
            let (peak_l, peak_r) = apply_fader_into_master(
                track,
                &self.track_bufs[idx][..stereo_len],
                &mut self.master[..stereo_len],
            );
            self.track_peaks[idx] = (peak_l, peak_r);
            tap_sends_higher_only(
                idx,
                &track.sends,
                SendMode::Post,
                &session.tracks,
                &self.track_bufs[idx][..stereo_len],
                &mut self.send_bus,
                stereo_len,
                // For post-fader on returns, scale by the return's own
                // fader + pan magnitude (mean of the two channel
                // gains, since the send bus is stereo and we are
                // applying a single scalar). Using the per-channel
                // factors directly would couple the send L/R to the
                // return's pan twice; mean preserves Ableton's
                // "send amount tracks the fader" behavior.
                (g * lpan + g * rpan) * 0.5,
            );
        }

        // 6. Master track: a Master kind, if present, runs effects on
        //    the summed master, then applies its own fader and pan.
        //    There is at most one Master track; if multiple exist,
        //    each is processed in declaration order (the last wins
        //    for peak metering).
        if let Some(capture) = &mut self.offline_stems {
            capture.capture_copy(
                ResolvedStemSource::Master,
                StemStage::MasterPreEffects,
                &self.master[..stereo_len],
            );
        }
        for (idx, track) in session.tracks.iter().enumerate() {
            if track.kind != TrackKind::Master {
                continue;
            }
            if is_silenced(track, false) {
                // Master can be muted; this kills the output.
                for s in self.master.iter_mut().take(stereo_len) {
                    *s = 0.0;
                }
                self.track_peaks[idx] = (0.0, 0.0);
                continue;
            }
            self.chains[idx].process_buffer(&mut self.master[..stereo_len]);
            let g = db_to_gain(track.volume_db);
            let (lpan, rpan) = pan_law(track.pan);
            let mut peak_l = 0.0_f32;
            let mut peak_r = 0.0_f32;
            let mut i = 0;
            while i + 1 < stereo_len {
                let l = self.master[i] * g * lpan;
                let r = self.master[i + 1] * g * rpan;
                self.master[i] = l;
                self.master[i + 1] = r;
                peak_l = peak_l.max(l.abs());
                peak_r = peak_r.max(r.abs());
                i += 2;
            }
            self.track_peaks[idx] = (peak_l, peak_r);
        }
        if let Some(capture) = &mut self.offline_stems {
            capture.capture_copy(
                ResolvedStemSource::Master,
                StemStage::MasterPostEffectsPreLimiter,
                &self.master[..stereo_len],
            );
        }

        // 7. Update per-track LUFS / spectrum from each track's
        //    post-effect, pre-master signal. We use the track work
        //    buffer (which holds the post-effect signal modulated by
        //    Send tracks' move-in copy too). For Master, we feed the
        //    fully-mastered pre-limiter mix below.
        for (idx, track) in session.tracks.iter().enumerate() {
            if matches!(track.kind, TrackKind::Master) {
                continue;
            }
            if idx >= self.track_loudness.len() {
                break;
            }
            let buf = &self.track_bufs[idx][..stereo_len];
            self.track_loudness[idx].push(buf);
            if let Some(frame) = self.track_spectrum[idx].push(buf) {
                self.latest_track_spectrum[idx] = Some(std::sync::Arc::new(frame));
            }
        }

        // 8. Master meter: observe the pre-limiter master.
        self.master_loudness.push(&self.master[..stereo_len]);
        if let Some(frame) = self.master_spectrum.push(&self.master[..stereo_len]) {
            self.latest_master_spectrum = Some(std::sync::Arc::new(frame));
        }

        // 9. Copy the *pre-limiter* master into `out` first, then run
        //    the limiter in place. `out` carries the limited signal
        //    to the audio device; `self.master` retains the
        //    pre-limiter master for [`Self::master_buffer`] (used by
        //    meters and by routing tests that need the deterministic
        //    pre-limiter mix without the limiter's lookahead delay).
        for (o, m) in out
            .iter_mut()
            .take(stereo_len)
            .zip(self.master.iter().take(stereo_len))
        {
            *o = *m;
        }
        self.master_limiter.process_buffer(&mut out[..stereo_len]);
        if let Some(capture) = &mut self.offline_stems {
            capture.capture_copy(
                ResolvedStemSource::Master,
                StemStage::MasterPostLimiter,
                &out[..stereo_len],
            );
        }
    }

    /// Most-recent master spectrum frame, if any hop completed since
    /// the analyser was last reset. Cheap to clone (Arc).
    #[must_use]
    pub fn latest_master_spectrum(&self) -> Option<std::sync::Arc<neume_dsp::SpectrumFrame>> {
        self.latest_master_spectrum.clone()
    }

    /// Most-recent per-track spectrum frame, if any.
    #[must_use]
    pub fn latest_track_spectrum(
        &self,
        idx: usize,
    ) -> Option<std::sync::Arc<neume_dsp::SpectrumFrame>> {
        self.latest_track_spectrum.get(idx).cloned().flatten()
    }

    /// Most-recent pre-limiter master mix. Stable across the audio
    /// thread's block boundaries; safe to read from any thread that
    /// owns a `&MixDown` (the audio thread). Used by master peak
    /// meters and by routing tests that need a deterministic pre-
    /// limiter view.
    #[must_use]
    pub fn master_buffer(&self) -> &[f32] {
        &self.master
    }

    /// Route the most recently rendered named mixer buffers into an explicit
    /// physical interleaved layout.
    ///
    /// `master_output` is the final stereo master delivered by the caller. It
    /// may include post-mixer signals such as the click. Every destination is
    /// cleared before the bounded copy, so physical channels absent from
    /// `map` are silent. The control-side resolver has already checked owner
    /// identity, mono/stereo shape, physical bounds, and duplicate channels.
    pub fn write_hardware_output(
        &self,
        session: &Session,
        map: &ResolvedHardwareOutputMap,
        master_output: &[f32],
        frames: u32,
        output: &mut [f32],
    ) {
        let physical_channels = usize::from(map.physical_channels());
        let frames = (frames as usize).min(output.len() / physical_channels);
        output.fill(0.0);
        let any_solo =
            session.tracks.iter().any(|track| track.solo) || session.groups.iter().any(|g| g.solo);
        for route in map.routes() {
            let source = match route.source {
                ResolvedHardwareOutputSource::Master => None,
                source => self.mapped_source(session, source, any_solo),
            };
            for frame in 0..frames {
                let (left, right) = if route.source == ResolvedHardwareOutputSource::Master {
                    let base = frame * 2;
                    (
                        master_output.get(base).copied().unwrap_or(0.0),
                        master_output.get(base + 1).copied().unwrap_or(0.0),
                    )
                } else if let Some((buffer, left_gain, right_gain)) = source {
                    let base = frame * 2;
                    (
                        buffer.get(base).copied().unwrap_or(0.0) * left_gain,
                        buffer.get(base + 1).copied().unwrap_or(0.0) * right_gain,
                    )
                } else {
                    (0.0, 0.0)
                };
                let sample = match route.bus_channel {
                    AudioBusChannel::Mono => 0.5 * (left + right),
                    AudioBusChannel::Left => left,
                    AudioBusChannel::Right => right,
                };
                output[frame * physical_channels + usize::from(route.physical_channel)] =
                    route.polarity.apply(sample);
            }
        }
    }

    fn mapped_source<'a>(
        &'a self,
        session: &Session,
        source: ResolvedHardwareOutputSource,
        any_solo: bool,
    ) -> Option<(&'a [f32], f32, f32)> {
        match source {
            ResolvedHardwareOutputSource::Track(index) => {
                let track = session.tracks.get(index)?;
                let group = self.group_state.get(index)?;
                let track_is_solo = track.solo || group.ancestor_solo;
                let suppressed = (group.ancestor_mute || track.mute || any_solo) && !track_is_solo;
                if suppressed {
                    return None;
                }
                let gain = db_to_gain(track.volume_db + group.vca_gain_db);
                let pan = (track.pan + group.vca_pan).clamp(-1.0, 1.0);
                let (left, right) = pan_law(pan);
                Some((self.track_bufs.get(index)?, gain * left, gain * right))
            }
            ResolvedHardwareOutputSource::Group(index) => {
                let group = session.groups.get(index)?;
                if group.mute && !group.solo {
                    return None;
                }
                let gain = db_to_gain(group.volume_db);
                let (left, right) = pan_law(group.pan);
                Some((self.group_bus.get(index)?, gain * left, gain * right))
            }
            ResolvedHardwareOutputSource::Send(index) => {
                let track = session.tracks.get(index)?;
                if is_silenced(track, any_solo) {
                    return None;
                }
                let gain = db_to_gain(track.volume_db);
                let (left, right) = pan_law(track.pan);
                Some((self.track_bufs.get(index)?, gain * left, gain * right))
            }
            ResolvedHardwareOutputSource::Master => None,
        }
    }

    /// Resize the master limiter when the sample rate is known to have
    /// changed. The current runtime sets sample rate at open and never
    /// changes it, but this hook exists for audio-profile reconfiguration
    /// live-switch path.
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr - self.sample_rate).abs() < f32::EPSILON {
            return;
        }
        self.sample_rate = sr;
        // Audio-clip voices bake in the host rate at construction, so a
        // rate change invalidates them. The runtime settles the device
        // rate before any clip launches, so this only fires on a device
        // swap while no clip is meant to be rolling.
        self.clear_all_audio_clips();
        self.master_limiter = neume_dsp::Limiter::new(sr);
        self.master_limiter.set_params(neume_dsp::LimiterParams {
            ceiling_db: -1.0,
            release_ms: 80.0,
            lookahead_ms: 2.0,
        });
        self.master_loudness = neume_dsp::LoudnessMeter::new(sr);
        self.master_spectrum = neume_dsp::Spectrum::new(sr, neume_dsp::SpectrumParams::default());
        self.latest_master_spectrum = None;
        for m in &mut self.track_loudness {
            *m = neume_dsp::LoudnessMeter::new(sr);
        }
        for s in &mut self.track_spectrum {
            *s = neume_dsp::Spectrum::new(sr, neume_dsp::SpectrumParams::default());
        }
        for s in &mut self.latest_track_spectrum {
            *s = None;
        }
    }
}

/// `true` if `track` should contribute zero to the master bus and to
/// any send taps in this block.
fn is_silenced(track: &Track, any_solo: bool) -> bool {
    if matches!(track.kind, TrackKind::Master) {
        // Master honors its own mute but ignores solo (master is
        // never soloed).
        return track.mute;
    }
    if track.mute && !track.solo {
        return true;
    }
    if any_solo && !track.solo {
        return true;
    }
    false
}

fn unique_mix_track_names<'a>(
    session: &'a Session,
    side: &'static str,
) -> Result<HashMap<&'a str, usize>, MixDownTransferError> {
    let mut names = HashMap::with_capacity(session.tracks.len());
    for (index, track) in session.tracks.iter().enumerate() {
        if names.insert(track.name.as_str(), index).is_some() {
            return Err(MixDownTransferError::DuplicateTrack {
                side,
                name: track.name.clone(),
            });
        }
    }
    Ok(names)
}

fn unique_mix_scene_names<'a>(
    session: &'a Session,
    side: &'static str,
) -> Result<HashMap<&'a str, usize>, MixDownTransferError> {
    let mut names = HashMap::with_capacity(session.scenes.len());
    for (index, scene) in session.scenes.iter().enumerate() {
        if names.insert(scene.name.as_str(), index).is_some() {
            return Err(MixDownTransferError::DuplicateScene {
                side,
                name: scene.name.clone(),
            });
        }
    }
    Ok(names)
}

fn copy_channel_into(src: &[f32], dst: &mut [f32], stereo_len: usize) {
    for (d, s) in dst
        .iter_mut()
        .take(stereo_len)
        .zip(src.iter().take(stereo_len))
    {
        *d = *s;
    }
}

fn apply_fader_into_buffer(volume_db: f32, pan: f32, src: &[f32], dest: &mut [f32]) -> (f32, f32) {
    let g = db_to_gain(volume_db);
    let (lpan, rpan) = pan_law(pan);
    let l_gain = g * lpan;
    let r_gain = g * rpan;
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;
    let mut i = 0;
    while i + 1 < src.len() && i + 1 < dest.len() {
        let l = src[i] * l_gain;
        let r = src[i + 1] * r_gain;
        dest[i] += l;
        dest[i + 1] += r;
        peak_l = peak_l.max(l.abs());
        peak_r = peak_r.max(r.abs());
        i += 2;
    }
    (peak_l, peak_r)
}

fn apply_fader_into_master(track: &Track, src: &[f32], master: &mut [f32]) -> (f32, f32) {
    let g = db_to_gain(track.volume_db);
    let (lpan, rpan) = pan_law(track.pan);
    let l_gain = g * lpan;
    let r_gain = g * rpan;
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;
    let mut i = 0;
    while i + 1 < src.len() && i + 1 < master.len() {
        let l = src[i] * l_gain;
        let r = src[i + 1] * r_gain;
        master[i] += l;
        master[i + 1] += r;
        peak_l = peak_l.max(l.abs());
        peak_r = peak_r.max(r.abs());
        i += 2;
    }
    (peak_l, peak_r)
}

#[allow(clippy::too_many_arguments)]
fn tap_sends(
    sends: &[crate::track::SendSlot],
    mode_filter: SendMode,
    tracks: &[Track],
    src: &[f32],
    send_bus: &mut [Vec<f32>],
    stereo_len: usize,
    extra_gain: f32,
) {
    for s in sends {
        if !s.enabled || s.mode != mode_filter {
            continue;
        }
        if s.amount_db <= SEND_MUTE_FLOOR_DB {
            continue;
        }
        let Some(target) = tracks.get(s.target) else {
            continue;
        };
        if target.kind != TrackKind::Send {
            continue;
        }
        let bus = &mut send_bus[s.target];
        let g = db_to_gain(s.amount_db) * extra_gain;
        for (b, x) in bus
            .iter_mut()
            .take(stereo_len)
            .zip(src.iter().take(stereo_len))
        {
            *b += *x * g;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn tap_sends_with_post_fader_gain(
    sends: &[crate::track::SendSlot],
    tracks: &[Track],
    src: &[f32],
    send_bus: &mut [Vec<f32>],
    stereo_len: usize,
    l_gain: f32,
    r_gain: f32,
) {
    for s in sends {
        if !s.enabled || s.mode != SendMode::Post {
            continue;
        }
        if s.amount_db <= SEND_MUTE_FLOOR_DB {
            continue;
        }
        let Some(target) = tracks.get(s.target) else {
            continue;
        };
        if target.kind != TrackKind::Send {
            continue;
        }
        let bus = &mut send_bus[s.target];
        let send_gain = db_to_gain(s.amount_db);
        let mut i = 0;
        while i + 1 < stereo_len {
            bus[i] += src[i] * l_gain * send_gain;
            bus[i + 1] += src[i + 1] * r_gain * send_gain;
            i += 2;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn tap_sends_higher_only(
    src_idx: usize,
    sends: &[crate::track::SendSlot],
    mode_filter: SendMode,
    tracks: &[Track],
    src: &[f32],
    send_bus: &mut [Vec<f32>],
    stereo_len: usize,
    extra_gain: f32,
) {
    for s in sends {
        if !s.enabled || s.mode != mode_filter {
            continue;
        }
        if s.amount_db <= SEND_MUTE_FLOOR_DB {
            continue;
        }
        // Strict-greater-than: a return cannot send to itself or to
        // an earlier return (would feedback / re-order).
        if s.target <= src_idx {
            continue;
        }
        let Some(target) = tracks.get(s.target) else {
            continue;
        };
        if target.kind != TrackKind::Send {
            continue;
        }
        let bus = &mut send_bus[s.target];
        let g = db_to_gain(s.amount_db) * extra_gain;
        for (b, x) in bus
            .iter_mut()
            .take(stereo_len)
            .zip(src.iter().take(stereo_len))
        {
            *b += *x * g;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{EffectKind, EffectSlot};
    use crate::hardware_routing::resolve_hardware_output_map;
    use crate::session::Group;
    use crate::stems::{
        RenderedStem, StemDestination, StemManifest, StemRecombinationRole, StemRequest,
        StemSelection, StemSource,
    };
    use crate::track::SendSlot;
    use neume_rt::{
        AudioChannelBinding, AudioChannelPolarity, AudioChannelRole, AudioDeviceIdentity,
        AudioDirection, AudioSampleFormat, PreparedAudioEndpoint,
    };

    fn track_midi(name: &str, ch: u8) -> Track {
        let mut t = Track::midi(name, 0);
        t.midi_channel = ch;
        t
    }

    fn seed_channel(mix: &mut MixDown, channel: usize, l: f32, r: f32, frames: usize) {
        let mut i = 0;
        let stereo = frames * 2;
        while i + 1 < stereo {
            mix.channel_bufs[channel][i] = l;
            mix.channel_bufs[channel][i + 1] = r;
            i += 2;
        }
    }

    fn peak(out: &[f32]) -> (f32, f32) {
        let mut pl = 0.0_f32;
        let mut pr = 0.0_f32;
        let mut i = 0;
        while i + 1 < out.len() {
            pl = pl.max(out[i].abs());
            pr = pr.max(out[i + 1].abs());
            i += 2;
        }
        (pl, pr)
    }

    fn audio_transfer_session(samples: Vec<f32>) -> Session {
        let mut session = Session::new("audio transfer");
        session.add_scene("loop");
        let mut track = Track::audio("field", 0);
        track.clip_slots = vec![Some(Clip::Audio {
            name: "field loop".into(),
            samples,
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: true,
            path: None,
        })];
        session.add_track(track);
        session
    }

    fn audio_source_from_cell(session: &Session) -> ClipSource {
        let Some(Clip::Audio {
            samples,
            channels,
            sample_rate,
            ..
        }) = session.tracks[0].clip_slots[0].as_ref()
        else {
            panic!("fixture must contain an audio clip");
        };
        ClipSource::new(samples.clone(), *channels, *sample_rate).unwrap()
    }

    #[test]
    fn unchanged_audio_cell_moves_player_cursor_and_loop_phase() {
        let source_session = audio_transfer_session(vec![0.5; 19]);
        let candidate_session = source_session.clone();
        let mut source = MixDown::new(48_000.0, 8);
        source.rebuild(&source_session);
        source.activate_audio_clip_cell(0, 0, audio_source_from_cell(&source_session), true);
        let mut output = [0.0; 14];
        source.render(&source_session, None, 7, &mut output);
        let cursor = source.clip_players[0].as_ref().unwrap().position_frames();

        let mut candidate = MixDown::new(48_000.0, 8);
        candidate.rebuild(&candidate_session);
        let source_clip_capacity = source.clip_players.capacity();
        let candidate_clip_capacity = candidate.clip_players.capacity();
        let mut runtime_projection =
            MixDownRuntimeStateProjection::with_capacity(source_session.tracks.len());
        assert_eq!(
            source
                .project_runtime_state(&mut runtime_projection)
                .overflow,
            0
        );
        let mut transfer = MixDown::prepare_state_transfer(
            &source_session,
            &candidate_session,
            source.project_state(),
            candidate.project_state(),
            &runtime_projection,
        )
        .unwrap();
        let unmatched_capacity = transfer.report.unmatched_audio_clips.capacity();

        source.apply_state_transfer(&mut candidate, &mut transfer);

        let moved = candidate.clip_players[0].as_ref().unwrap();
        assert_eq!(moved.position_frames(), cursor);
        assert!(moved.is_looping());
        assert!(moved.is_playing());
        assert!(source.clip_players[0].is_none());
        assert_eq!(transfer.report().audio_clips_preserved, 1);
        assert!(transfer.report().unmatched_audio_clips.is_empty());
        assert_eq!(source.clip_players.capacity(), source_clip_capacity);
        assert_eq!(candidate.clip_players.capacity(), candidate_clip_capacity);
        assert_eq!(
            transfer.report.unmatched_audio_clips.capacity(),
            unmatched_capacity
        );
    }

    #[test]
    fn changed_audio_asset_resets_player_and_returns_unmatched_state() {
        let source_session = audio_transfer_session(vec![0.5; 19]);
        let candidate_session = audio_transfer_session(vec![0.25; 19]);
        let mut source = MixDown::new(48_000.0, 8);
        source.rebuild(&source_session);
        source.activate_audio_clip_cell(0, 0, audio_source_from_cell(&source_session), true);
        let mut candidate = MixDown::new(48_000.0, 8);
        candidate.rebuild(&candidate_session);
        let mut runtime_projection =
            MixDownRuntimeStateProjection::with_capacity(source_session.tracks.len());
        assert_eq!(
            source
                .project_runtime_state(&mut runtime_projection)
                .overflow,
            0
        );
        let mut transfer = MixDown::prepare_state_transfer(
            &source_session,
            &candidate_session,
            source.project_state(),
            candidate.project_state(),
            &runtime_projection,
        )
        .unwrap();

        source.apply_state_transfer(&mut candidate, &mut transfer);

        assert!(source.clip_players[0].is_some());
        assert!(candidate.clip_players[0].is_none());
        assert_eq!(transfer.report().audio_clips_preserved, 0);
        assert_eq!(
            transfer.report().unmatched_audio_clips,
            vec![UnmatchedAudioClipState {
                track: 0,
                scene: Some(0),
                reason: AudioClipTransferResetReason::ChangedClip,
            }]
        );
    }

    #[test]
    fn effect_state_moves_by_track_identity_and_occurrence() {
        let mut echo = EffectSlot::new(EffectKind::Delay(neume_dsp::DelayParams {
            time_l_s: 0.002,
            time_r_s: 0.002,
            feedback: 0.8,
            cross_feed: 0.0,
            lp_hz: 18_000.0,
            hp_hz: 20.0,
            mix: 1.0,
        }));
        echo.name = "echo".into();
        let mut room = EffectSlot::new(EffectKind::Reverb(neume_dsp::ReverbParams::default()));
        room.name = "room".into();
        let mut changed_room = room.clone();
        if let EffectKind::Reverb(params) = &mut changed_room.kind {
            params.decay_s += 0.5;
        }

        let mut source_session = Session::new("source effects");
        let mut source_track = Track::midi("lead", 0);
        source_track.effects = vec![echo.clone(), room];
        source_session.add_track(source_track);
        let mut candidate_session = Session::new("candidate effects");
        let mut candidate_track = Track::midi("lead", 0);
        candidate_track.effects = vec![changed_room, echo];
        candidate_session.add_track(candidate_track);

        let mut source = MixDown::new(1_000.0, 16);
        source.rebuild(&source_session);
        let mut impulse = [1.0, 1.0];
        source.chains[0].process_buffer(&mut impulse);
        let mut candidate = MixDown::new(1_000.0, 16);
        candidate.rebuild(&candidate_session);
        let source_chain_capacity = source.chains.capacity();
        let candidate_chain_capacity = candidate.chains.capacity();
        let mut runtime_projection =
            MixDownRuntimeStateProjection::with_capacity(source_session.tracks.len());
        assert_eq!(
            source
                .project_runtime_state(&mut runtime_projection)
                .overflow,
            0
        );
        let mut transfer = MixDown::prepare_state_transfer(
            &source_session,
            &candidate_session,
            source.project_state(),
            candidate.project_state(),
            &runtime_projection,
        )
        .unwrap();

        source.apply_state_transfer(&mut candidate, &mut transfer);

        assert_eq!(transfer.report().effects_preserved, 1);
        assert_eq!(transfer.report().effects_reset, 1);
        assert_eq!(transfer.report().effects_dropped, 1);
        let mut tail = [0.0; 32];
        candidate.chains[0].process_buffer(&mut tail);
        assert!(tail.iter().any(|sample| sample.abs() > 1.0e-6));
        assert_eq!(source.chains.capacity(), source_chain_capacity);
        assert_eq!(candidate.chains.capacity(), candidate_chain_capacity);
    }

    #[test]
    fn removed_track_effects_and_player_remain_with_source_for_teardown() {
        let mut source_session = audio_transfer_session(vec![0.5; 19]);
        source_session.tracks[0]
            .effects
            .push(EffectSlot::new(EffectKind::Saturator(
                neume_dsp::SaturatorParams::default(),
            )));
        let candidate_session = Session::new("removed");
        let mut source = MixDown::new(48_000.0, 8);
        source.rebuild(&source_session);
        source.activate_audio_clip_cell(0, 0, audio_source_from_cell(&source_session), true);
        let mut candidate = MixDown::new(48_000.0, 8);
        candidate.rebuild(&candidate_session);
        let mut runtime_projection =
            MixDownRuntimeStateProjection::with_capacity(source_session.tracks.len());
        assert_eq!(
            source
                .project_runtime_state(&mut runtime_projection)
                .overflow,
            0
        );
        let mut transfer = MixDown::prepare_state_transfer(
            &source_session,
            &candidate_session,
            source.project_state(),
            candidate.project_state(),
            &runtime_projection,
        )
        .unwrap();

        source.apply_state_transfer(&mut candidate, &mut transfer);

        assert_eq!(transfer.report().effects_dropped, 1);
        assert_eq!(transfer.report().effects_preserved, 0);
        assert!(source.clip_players[0].is_some());
        assert_eq!(
            transfer.report().unmatched_audio_clips[0].reason,
            AudioClipTransferResetReason::RemovedOrChangedTrack
        );
    }

    #[test]
    fn unity_midi_track_passes_signal_to_master() {
        let mut session = Session::new("test");
        session.tracks.push(track_midi("kick", 0));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 0.25, 0.25, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, pr) = peak(mix.master_buffer());
        // Equal-power pan at 0 gives gain ~= sqrt(0.5) on each side.
        let expected = 0.25 * std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-4, "left {pl}");
        assert!((pr - expected).abs() < 1e-4, "right {pr}");
    }

    #[test]
    fn track_gain_db_attenuates_master() {
        let mut session = Session::new("test");
        let mut t = track_midi("kick", 0);
        t.volume_db = -6.0;
        session.tracks.push(t);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        let expected = db_to_gain(-6.0) * std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "{pl}");
    }

    #[test]
    fn hard_left_pan_silences_right_channel() {
        let mut session = Session::new("test");
        let mut t = track_midi("kick", 0);
        t.pan = -1.0;
        session.tracks.push(t);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, pr) = peak(mix.master_buffer());
        assert!(pl > 0.5, "left should carry signal: {pl}");
        assert!(pr < 1e-5, "right should be silent: {pr}");
    }

    #[test]
    fn mute_silences_track() {
        let mut session = Session::new("test");
        let mut t = track_midi("kick", 0);
        t.mute = true;
        session.tracks.push(t);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        assert!(out.iter().all(|s| s.abs() < 1e-6));
    }

    #[test]
    fn solo_silences_non_solo_tracks() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.solo = true;
        let b = track_midi("b", 1);
        session.tracks.push(a);
        session.tracks.push(b);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        seed_channel(&mut mix, 1, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        // Only `a` contributes. Both channels of master have ~unity
        // pan magnitude from a single track.
        let (pl, _) = peak(mix.master_buffer());
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "left {pl}");
    }

    #[test]
    fn insert_saturator_reshapes_the_track_signal() {
        // A hard-clip saturator with high drive on a hot track must
        // audibly change the master signal relative to the same track
        // with no insert chain. This is the audible-difference check
        // for the `fx <track> : saturator ...` insert path.
        use crate::effect::{EffectKind, EffectSlot};
        use neume_dsp::{Curve, SaturatorParams};

        let render = |with_fx: bool| -> f32 {
            let mut session = Session::new("test");
            let mut t = track_midi("v", 0);
            if with_fx {
                t.effects
                    .push(EffectSlot::new(EffectKind::Saturator(SaturatorParams {
                        curve: Curve::Hard,
                        drive_db: 24.0,
                        output_db: 0.0,
                        oversample: false,
                        mix: 1.0,
                    })));
            }
            session.tracks.push(t);
            let mut mix = MixDown::new(48_000.0, 64);
            mix.rebuild(&session);
            seed_channel(&mut mix, 0, 0.9, 0.9, 64);
            let mut out = vec![0.0_f32; 128];
            mix.render(&session, None, 64, &mut out);
            peak(mix.master_buffer()).0
        };

        let dry = render(false);
        let wet = render(true);
        assert!(
            (dry - wet).abs() > 1e-3,
            "insert saturator must change the master peak: dry {dry}, wet {wet}"
        );
    }

    #[test]
    fn post_fader_send_delivers_signal_to_return_master_path() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = f32::NEG_INFINITY; // dry path silenced.
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Pre));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("rev"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Pre-fader send at 0 dB → full signal lands on the return
        // bus → return at 0 dB pans equal-power into master.
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "left {pl}");
    }

    #[test]
    fn post_fader_send_follows_track_fader() {
        // Drop the source by -6 dB and assert the post-fader send
        // also drops by -6 dB. The dry path is also -6 dB so we need
        // to subtract it. Easier: silence dry path with mute and use
        // pre-fader, then compare with post-fader at full fader.
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = -6.0;
        // Send is post-fader at unity → carries -6 dB to the return.
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Post));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Dry path: 1.0 * gain(-6dB) * pan_l(0) = 0.501 * 0.707.
        // Post-fader send: source * fader * pan_source * send * return_fader * pan_return.
        // Return's fader is 0 dB and pan is 0, so its contribution
        // is 0.501 * 0.707 (source side) * 0.707 (return side) =
        // 0.354 * 0.707 = 0.250.
        let dry = db_to_gain(-6.0) * std::f32::consts::FRAC_1_SQRT_2;
        let send =
            db_to_gain(-6.0) * std::f32::consts::FRAC_1_SQRT_2 * std::f32::consts::FRAC_1_SQRT_2;
        let expected = dry + send;
        assert!(
            (pl - expected).abs() < 5e-3,
            "left {pl}, expected ~{expected}"
        );
    }

    #[test]
    fn pre_fader_send_ignores_fader() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = f32::NEG_INFINITY; // silence dry path entirely.
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Pre));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Pre-fader at unity → the signal still reaches the return
        // at full strength even though the dry fader is at -inf.
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "left {pl}");
    }

    #[test]
    fn return_to_return_only_forwards() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        // Source sends to r1 (index 1).
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Pre));
        // r1 forwards to r2 (index 2). Allowed.
        let mut r1 = Track::send_return("r1");
        r1.sends.push(SendSlot::new(2, 0.0, SendMode::Pre));
        // r2 attempts a backward send to r1 (must be ignored).
        let mut r2 = Track::send_return("r2");
        r2.sends.push(SendSlot::new(1, 0.0, SendMode::Pre));
        session.tracks.push(a);
        session.tracks.push(r1);
        session.tracks.push(r2);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        // Use a low amplitude so the master limiter does not engage.
        seed_channel(&mut mix, 0, 0.2, 0.2, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Three contributions reach the master: source dry, r1 dry,
        // and r2 dry. Each at 0.2 * 1/sqrt(2). Sum is
        // 3 * 0.2 * 1/sqrt(2) = 0.4243. The backward r2 → r1 send
        // is dropped, so r1 does not echo r2 (no inf loop, no
        // additional contribution beyond the three forward paths).
        let unit = 0.2 * std::f32::consts::FRAC_1_SQRT_2;
        let expected = 3.0 * unit;
        assert!(
            (pl - expected).abs() < 1e-2,
            "left {pl}, expected ~{expected}"
        );
    }

    #[test]
    fn master_track_applies_its_own_fader() {
        let mut session = Session::new("test");
        session.tracks.push(track_midi("a", 0));
        let mut master = Track::master("Master");
        master.volume_db = -6.0;
        session.tracks.push(master);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Track sums to master at unity-pan ~ 1/sqrt(2); master
        // applies its own -6 dB and another 1/sqrt(2) pan.
        let expected =
            std::f32::consts::FRAC_1_SQRT_2 * db_to_gain(-6.0) * std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "left {pl}");
    }

    #[test]
    fn master_mute_silences_output() {
        let mut session = Session::new("test");
        session.tracks.push(track_midi("a", 0));
        let mut master = Track::master("Master");
        master.mute = true;
        session.tracks.push(master);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        assert!(out.iter().all(|s| s.abs() < 1e-6));
    }

    #[test]
    fn send_disabled_routes_no_signal() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = f32::NEG_INFINITY;
        let mut s = SendSlot::new(1, 0.0, SendMode::Pre);
        s.enabled = false;
        a.sends.push(s);
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        assert!(out.iter().all(|s| s.abs() < 1e-6));
    }

    #[test]
    fn neg_infinity_send_amount_routes_no_signal() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = f32::NEG_INFINITY;
        a.sends
            .push(SendSlot::new(1, f32::NEG_INFINITY, SendMode::Pre));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        assert!(out.iter().all(|s| s.abs() < 1e-6));
    }

    #[test]
    fn vca_group_halves_master_peak_at_minus_six_db() {
        // Two tracks each contributing a steady 1.0 signal. Without
        // any group, the master peak per channel would be
        // `1.0 * 1/sqrt(2)` (equal-power pan). A VCA group at
        // `-6 dB` scales every member's effective gain by ~0.501,
        // so the per-track master contribution drops accordingly.
        let mut session = Session::new("test");
        session.tracks.push(track_midi("a", 0));
        session.tracks.push(track_midi("b", 1));
        let mut g = crate::session::Group::vca("drums", vec!["a".into(), "b".into()]);
        g.volume_db = -6.0;
        session.groups.push(g);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        seed_channel(&mut mix, 1, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Both tracks land on master at the VCA-attenuated gain.
        let expected = 2.0 * db_to_gain(-6.0) * std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            (pl - expected).abs() < 1e-3,
            "VCA gain wrong: {pl}, expected ~{expected}"
        );
    }

    #[test]
    fn submix_group_routes_summed_bus_to_return() {
        // Same fixture as the VCA test but the group is submix. We
        // also add a send-return track and route the group's summed
        // bus to it at 0 dB. The return bus should carry the
        // combined energy of both members.
        let mut session = Session::new("test");
        session.tracks.push(track_midi("a", 0));
        session.tracks.push(track_midi("b", 1));
        session.tracks.push(Track::send_return("verb"));
        let mut g = crate::session::Group::submix("drums", vec!["a".into(), "b".into()]);
        g.sends.push(crate::session::SendRoute {
            return_name: "verb".into(),
            amount_db: 0.0,
            mode: SendMode::Post,
        });
        session.groups.push(g);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 0.25, 0.25, 64);
        seed_channel(&mut mix, 1, 0.25, 0.25, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        // Master picks up: both members through the submix bus
        // (each ~0.25 * 1/sqrt(2)) summed = `2 * 0.25 * 1/sqrt(2)`,
        // then the return at 0 dB also contributes the same summed
        // signal at the return's own pan = another
        // `2 * 0.25 * 1/sqrt(2)`. So we expect more than just the
        // single submix path -- the return *also* contributes.
        let one = 2.0 * 0.25 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(pl >= one - 1e-3, "submix path too weak: {pl}");
        // And the return bus should have carried the combined sum,
        // which we observe by total master energy being roughly the
        // sum of submix + return contributions (both nonzero).
        assert!(pl > one + 0.05, "return bus carried no extra: {pl}");
    }

    #[test]
    fn pre_fader_send_survives_channel_mute() {
        // Pre-fader sends tap *before* the channel mute, per the
        // documented contract. With the source muted, a pre-fader
        // send should still deliver signal into the return bus.
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.mute = true;
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Pre));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "pre-fader silenced: {pl}");
    }

    #[test]
    fn post_fader_send_silenced_at_neg_inf_fader() {
        // The audible contract: a `-inf dB` fader silences the dry
        // channel AND any post-fader send. This is the exact
        // negative case to the `pre_fader_send_ignores_fader` test.
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = f32::NEG_INFINITY;
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Post));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        assert!(pl < 1e-5, "post-fader send leaked at -inf: {pl}");
    }

    #[test]
    fn pre_fader_send_audible_at_neg_inf_fader_paired_test() {
        // The exact audible-contract pair to the test above: with a
        // pre-fader send, dropping the fader to `-inf` silences the
        // dry channel but the send bus still carries signal.
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.volume_db = f32::NEG_INFINITY;
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Pre));
        session.tracks.push(a);
        session.tracks.push(Track::send_return("r"));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, _) = peak(mix.master_buffer());
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "pre-fader muted: {pl}");
    }

    #[test]
    fn audio_clip_renders_non_silent_track_buffer() {
        // An audio track carrying a launched `Clip::Audio` of non-silent
        // samples must render a non-silent master signal above a peak
        // threshold, not the silence the audio arm produced before.
        let mut session = Session::new("test");
        session.tracks.push(Track::audio("take", 1));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        let source = ClipSource::new(vec![0.6; 64], 1, 48_000).unwrap();
        mix.activate_audio_clip(0, source, false);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        let (pl, pr) = peak(mix.master_buffer());
        // 0.6 through equal-power pan lands near 0.42 per side, well
        // above the -60 dBFS (~0.001) non-silence floor.
        assert!(pl > 0.001 && pr > 0.001, "audio clip silent: {pl}, {pr}");
        assert!(mix.audio_clip_playing(0), "voice should still be rolling");
    }

    #[test]
    fn looping_audio_clip_repeats_past_its_length() {
        // A looping audio clip keeps the track buffer non-silent well
        // past the source's natural length, so it repeats at its
        // computed period rather than falling silent after one pass.
        let mut session = Session::new("test");
        session.tracks.push(Track::audio("loop", 1));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        // 16-frame source; a 64-frame block covers four repeats.
        let source = ClipSource::new(vec![0.5; 16], 1, 48_000).unwrap();
        mix.activate_audio_clip(0, source, true);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        // The master buffer is non-silent across the whole block, and
        // the voice is still rolling (looping clips never auto-stop).
        let (pl, _) = peak(mix.master_buffer());
        assert!(pl > 0.001, "looping clip silent: {pl}");
        assert!(mix.audio_clip_playing(0), "looping voice must not stop");
        // Render three more blocks (192 frames, far past the 16-frame
        // source) and confirm the last block is still non-silent.
        for _ in 0..3 {
            mix.render(&session, None, 64, &mut out);
        }
        let (pl2, _) = peak(mix.master_buffer());
        assert!(pl2 > 0.001, "loop fell silent after several periods: {pl2}");
    }

    #[test]
    fn one_shot_audio_clip_falls_silent_after_its_length() {
        // A one-shot audio clip plays through once and then renders
        // silence; the voice auto-stops at the source end.
        let mut session = Session::new("test");
        session.tracks.push(Track::audio("take", 1));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        let source = ClipSource::new(vec![0.5; 16], 1, 48_000).unwrap();
        mix.activate_audio_clip(0, source, false);
        let mut out = vec![0.0_f32; 128];
        // First block (64 frames) exhausts the 16-frame source.
        mix.render(&session, None, 64, &mut out);
        assert!(!mix.audio_clip_playing(0), "one-shot voice should stop");
        // A subsequent block is silent.
        mix.render(&session, None, 64, &mut out);
        let (pl, pr) = peak(mix.master_buffer());
        assert!(pl < 1e-6 && pr < 1e-6, "one-shot leaked audio: {pl}, {pr}");
    }

    #[test]
    fn stop_audio_clip_silences_the_track() {
        let mut session = Session::new("test");
        session.tracks.push(Track::audio("take", 1));
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        mix.activate_audio_clip(0, ClipSource::new(vec![0.5; 64], 1, 48_000).unwrap(), true);
        mix.stop_audio_clip(0);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        assert!(out.iter().all(|s| s.abs() < 1e-6), "stop left audio");
        assert!(!mix.audio_clip_playing(0));
    }

    #[test]
    fn send_to_non_send_target_is_ignored() {
        let mut session = Session::new("test");
        let mut a = track_midi("a", 0);
        a.sends.push(SendSlot::new(1, 0.0, SendMode::Post));
        let b = track_midi("b", 1); // not a Send kind
        session.tracks.push(a);
        session.tracks.push(b);
        let mut mix = MixDown::new(48_000.0, 64);
        mix.rebuild(&session);
        seed_channel(&mut mix, 0, 1.0, 1.0, 64);
        let mut out = vec![0.0_f32; 128];
        mix.render(&session, None, 64, &mut out);
        // Only the dry path from track a reaches master; no send-bus
        // contribution from a→b since b is not a Send track.
        let (pl, _) = peak(mix.master_buffer());
        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pl - expected).abs() < 1e-3, "left {pl}");
    }

    fn captured_stem<'a>(
        manifest: &StemManifest,
        stems: &'a [RenderedStem],
        source: &StemSource,
        stage: StemStage,
    ) -> &'a [f32] {
        let index = manifest
            .stems
            .iter()
            .position(|entry| &entry.source == source && entry.stage == stage)
            .expect("requested stem is present");
        &stems[index].samples
    }

    #[test]
    #[allow(clippy::similar_names)]
    fn offline_stem_taps_match_mixer_stages_and_recombine() {
        const FRAMES: usize = 32;
        let mut session = Session::new("stem stages");
        let inside = track_midi("inside", 0);
        let mut direct = track_midi("direct", 1);
        direct.volume_db = -3.0;
        direct.pan = 0.25;
        direct.sends.push(SendSlot::new(2, -5.0, SendMode::Pre));
        let mut send = Track::send_return("verb");
        send.volume_db = -2.0;
        send.pan = -0.2;
        session.tracks.extend([inside, direct, send]);
        let mut group = Group::submix("band", vec!["inside".into()]);
        group.volume_db = -4.0;
        group.pan = 0.1;
        session.groups.push(group);
        let mut master = Track::master("master");
        master.volume_db = -1.0;
        session.tracks.push(master);

        let selection = StemSelection::new([
            StemRequest::new(
                StemSource::Track {
                    name: "inside".into(),
                },
                StemStage::TrackPostEffectsPreFader,
            ),
            StemRequest::new(
                StemSource::Track {
                    name: "inside".into(),
                },
                StemStage::TrackPostEffectsPostFader,
            ),
            StemRequest::new(
                StemSource::Track {
                    name: "direct".into(),
                },
                StemStage::TrackPostEffectsPostFader,
            ),
            StemRequest::new(
                StemSource::Group {
                    name: "band".into(),
                },
                StemStage::GroupPreFader,
            ),
            StemRequest::new(
                StemSource::Group {
                    name: "band".into(),
                },
                StemStage::GroupPostFader,
            ),
            StemRequest::new(
                StemSource::Send {
                    name: "verb".into(),
                },
                StemStage::SendPreEffectsPreFader,
            ),
            StemRequest::new(
                StemSource::Send {
                    name: "verb".into(),
                },
                StemStage::SendPostEffectsPreFader,
            ),
            StemRequest::new(
                StemSource::Send {
                    name: "verb".into(),
                },
                StemStage::SendPostEffectsPostFader,
            ),
            StemRequest::new(StemSource::Master, StemStage::MasterPreEffects),
            StemRequest::new(StemSource::Master, StemStage::MasterPostEffectsPreLimiter),
            StemRequest::new(StemSource::Master, StemStage::MasterPostLimiter),
            StemRequest::new(StemSource::Master, StemStage::MasterFinalOutput),
        ]);
        let capture =
            StemCapture::new(&session, &selection, 48_000, FRAMES as u32, FRAMES as u64).unwrap();
        let mut mix = MixDown::new(48_000.0, FRAMES);
        mix.rebuild(&session);
        mix.set_offline_stem_capture(capture);
        seed_channel(&mut mix, 0, 0.2, 0.2, FRAMES);
        seed_channel(&mut mix, 1, 0.3, 0.3, FRAMES);
        let mut out = vec![0.0; FRAMES * 2];
        mix.render(&session, None, FRAMES as u32, &mut out);
        mix.finish_offline_stem_block(&out);
        let (stems, manifest) = mix
            .take_offline_stem_capture()
            .unwrap()
            .finish(1, 1)
            .unwrap();

        let inside_source = StemSource::Track {
            name: "inside".into(),
        };
        let group_source = StemSource::Group {
            name: "band".into(),
        };
        let send_source = StemSource::Send {
            name: "verb".into(),
        };
        let inside_pre = captured_stem(
            &manifest,
            &stems,
            &inside_source,
            StemStage::TrackPostEffectsPreFader,
        );
        let inside_post = captured_stem(
            &manifest,
            &stems,
            &inside_source,
            StemStage::TrackPostEffectsPostFader,
        );
        let group_pre = captured_stem(&manifest, &stems, &group_source, StemStage::GroupPreFader);
        let group_post = captured_stem(&manifest, &stems, &group_source, StemStage::GroupPostFader);
        assert!((inside_pre[0] - 0.2).abs() < 1.0e-6);
        assert!((inside_post[0] - 0.2 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-6);
        assert_eq!(inside_post, group_pre);
        let (group_lpan, group_rpan) = pan_law(0.1);
        assert!((group_post[0] - group_pre[0] * db_to_gain(-4.0) * group_lpan).abs() < 1.0e-6);
        assert!((group_post[1] - group_pre[1] * db_to_gain(-4.0) * group_rpan).abs() < 1.0e-6);

        let send_pre = captured_stem(
            &manifest,
            &stems,
            &send_source,
            StemStage::SendPreEffectsPreFader,
        );
        let send_post_effects = captured_stem(
            &manifest,
            &stems,
            &send_source,
            StemStage::SendPostEffectsPreFader,
        );
        let send_post_fader = captured_stem(
            &manifest,
            &stems,
            &send_source,
            StemStage::SendPostEffectsPostFader,
        );
        assert_eq!(send_pre, send_post_effects);
        assert!((send_pre[0] - 0.3 * db_to_gain(-5.0)).abs() < 1.0e-6);
        let (send_lpan, send_rpan) = pan_law(-0.2);
        assert!((send_post_fader[0] - send_pre[0] * db_to_gain(-2.0) * send_lpan).abs() < 1.0e-6);
        assert!((send_post_fader[1] - send_pre[1] * db_to_gain(-2.0) * send_rpan).abs() < 1.0e-6);

        let master_pre = captured_stem(
            &manifest,
            &stems,
            &StemSource::Master,
            StemStage::MasterPreEffects,
        );
        let mut contributions = manifest
            .stems
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| match &entry.recombination {
                StemRecombinationRole::Contribution {
                    destination: StemDestination::MasterPreEffects,
                    order,
                } => Some((*order, &stems[index].samples)),
                _ => None,
            })
            .collect::<Vec<_>>();
        contributions.sort_by_key(|(order, _)| *order);
        let mut recombined = vec![0.0_f32; FRAMES * 2];
        for (_, contribution) in contributions {
            for (sum, sample) in recombined.iter_mut().zip(contribution) {
                *sum += *sample;
            }
        }
        for (actual, expected) in recombined.iter().zip(master_pre) {
            assert!((actual - expected).abs() <= manifest.recombination.absolute_tolerance);
        }

        let master_post = captured_stem(
            &manifest,
            &stems,
            &StemSource::Master,
            StemStage::MasterPostEffectsPreLimiter,
        );
        let master_gain = db_to_gain(-1.0) * std::f32::consts::FRAC_1_SQRT_2;
        assert!((master_post[0] - master_pre[0] * master_gain).abs() < 1.0e-6);
        let post_limiter = captured_stem(
            &manifest,
            &stems,
            &StemSource::Master,
            StemStage::MasterPostLimiter,
        );
        let final_output = captured_stem(
            &manifest,
            &stems,
            &StemSource::Master,
            StemStage::MasterFinalOutput,
        );
        assert_eq!(post_limiter, final_output);
        assert_eq!(final_output, out);
        assert_eq!(manifest.mixer_traversals, 1);
    }

    #[test]
    fn virtual_eight_output_fixture_isolates_named_owners_and_silences_unmapped() {
        fn role(
            physical: u16,
            bus: &str,
            bus_channel: AudioBusChannel,
            polarity: AudioChannelPolarity,
        ) -> AudioChannelRole {
            AudioChannelRole {
                channel: physical,
                role: format!("physical_{physical}"),
                binding: Some(AudioChannelBinding {
                    bus: bus.to_owned(),
                    bus_channel,
                    polarity,
                }),
            }
        }

        let mut session = Session::new("virtual 8x8");
        let kick = session.add_track(track_midi("kick", 0));
        let send = session.add_track(Track::send_return("verb"));
        session
            .groups
            .push(Group::submix("band", vec!["kick".to_owned()]));
        let endpoint = PreparedAudioEndpoint {
            direction: AudioDirection::Output,
            device: AudioDeviceIdentity {
                backend: "virtual".to_owned(),
                backend_device_id: "eight-by-eight".to_owned(),
            },
            sample_rate_hz: 48_000,
            buffer_frames: Some(64),
            sample_format: AudioSampleFormat::F32,
            channels: 8,
            roles: vec![
                role(
                    0,
                    "track/kick",
                    AudioBusChannel::Mono,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    1,
                    "group/band",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    2,
                    "group/band",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Inverted,
                ),
                role(
                    3,
                    "send/verb",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    4,
                    "send/verb",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    5,
                    "master",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    6,
                    "master",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Normal,
                ),
            ],
        };
        let map = resolve_hardware_output_map(&session, &endpoint)
            .unwrap()
            .unwrap();
        let mut mix = MixDown::new(48_000.0, 2);
        mix.rebuild(&session);
        mix.track_bufs[kick][..4].copy_from_slice(&[1.0, 3.0, 2.0, 4.0]);
        mix.group_bus[0][..4].copy_from_slice(&[5.0, 6.0, 15.0, 16.0]);
        mix.track_bufs[send][..4].copy_from_slice(&[7.0, 8.0, 17.0, 18.0]);
        let master = [9.0, 10.0, 19.0, 20.0];
        let mut physical = [99.0; 16];
        mix.write_hardware_output(&session, &map, &master, 2, &mut physical);

        let center = std::f32::consts::FRAC_1_SQRT_2;
        let expected = [
            2.0 * center,
            5.0 * center,
            -6.0 * center,
            7.0 * center,
            8.0 * center,
            9.0,
            10.0,
            0.0,
            3.0 * center,
            15.0 * center,
            -16.0 * center,
            17.0 * center,
            18.0 * center,
            19.0,
            20.0,
            0.0,
        ];
        assert!(
            physical
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (*actual - expected).abs() < f32::EPSILON)
        );
    }
}
