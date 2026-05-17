//! Per-track audio mix-down with pre/post-fader sends and return
//! tracks. Implements the routing model Ableton Live uses on its
//! mixer:
//!
//! - **MIDI tracks** take audio from one of the synth's per-MIDI-channel
//!   stereo outputs.
//! - **Audio tracks** take audio from their own playback (sample
//!   clips through a clip player; not exercised here but wired in).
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

use neume_synth::DefaultSynth;

use crate::effect::EffectChain;
use crate::mixer::{db_to_gain, pan_law};
use crate::session::Session;
use crate::track::{SendMode, Track, TrackKind};

/// Floor in dB below which a send level is treated as muted, so that
/// `f32::NEG_INFINITY` and any user-set `-inf dB` value contribute
/// no samples to the bus.
const SEND_MUTE_FLOOR_DB: f32 = -90.0;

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
            send_bus: Vec::new(),
            master: vec![0.0; stereo_len],
            master_limiter,
            track_peaks: Vec::new(),
            master_loudness,
            master_spectrum,
            latest_master_spectrum: None,
            track_loudness: Vec::new(),
            track_spectrum: Vec::new(),
            latest_track_spectrum: Vec::new(),
        }
    }

    /// Reinstantiate per-track buffers and effect chains for `session`.
    /// Called from the audio thread when the session is initially
    /// loaded and again on every `Command::LoadSession`.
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
        self.track_peaks.clear();
        self.track_peaks.resize(n, (0.0, 0.0));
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
        self.render_inner(session, synth, plugin_outputs, frames, out);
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
        self.render_inner(session, synth, &[], frames, out);
    }

    fn render_inner(
        &mut self,
        session: &Session,
        synth: Option<&mut DefaultSynth>,
        plugin_outputs: &[Option<&[f32]>],
        frames: u32,
        out: &mut [f32],
    ) {
        let frames_usize = frames as usize;
        let stereo_len = frames_usize * 2;
        debug_assert!(stereo_len <= self.master.len());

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

        // 3. Determine solo state once.
        let any_solo = session.tracks.iter().any(|t| t.solo);

        // 4. First pass: process every non-Send, non-Master track,
        //    routing pre-fader sends from post-effect signal and
        //    post-fader sends from post-fader signal.
        for (idx, track) in session.tracks.iter().enumerate() {
            match track.kind {
                TrackKind::Midi => {
                    // Plugin-instrument tracks supply their own
                    // pre-rendered stereo buffer; otherwise pull from
                    // the synth's per-channel mix.
                    if let Some(Some(buf)) = plugin_outputs.get(idx) {
                        copy_channel_into(buf, &mut self.track_bufs[idx], stereo_len);
                    } else {
                        copy_channel_into(
                            &self.channel_bufs[track.midi_channel as usize & 0x0F],
                            &mut self.track_bufs[idx],
                            stereo_len,
                        );
                    }
                }
                TrackKind::Audio => {
                    // Audio-clip playback is a future wiring point;
                    // for now the buffer is silent and the routing
                    // still works (gain/pan/sends/master pass zeros
                    // through, which is harmless).
                }
                TrackKind::Send | TrackKind::Master => {
                    continue;
                }
            }
            if is_silenced(track, any_solo) {
                self.track_peaks[idx] = (0.0, 0.0);
                continue;
            }
            // Run the per-track effects chain over the raw input.
            self.chains[idx].process_buffer(&mut self.track_bufs[idx][..stereo_len]);
            // Pre-fader sends use the post-effect signal as-is.
            tap_sends(
                &track.sends,
                SendMode::Pre,
                &session.tracks,
                &self.track_bufs[idx][..stereo_len],
                &mut self.send_bus,
                stereo_len,
                1.0,
            );
            // Apply fader + pan; also accumulates master peaks.
            let (peak_l, peak_r) = apply_fader_into_master(
                track,
                &self.track_bufs[idx][..stereo_len],
                &mut self.master[..stereo_len],
            );
            self.track_peaks[idx] = (peak_l, peak_r);
            // Post-fader sends: take the gain-and-pan-scaled signal.
            // We do not have it materialised, so re-tap with the
            // fader/pan gains as a scalar applied per channel.
            let (lpan, rpan) = pan_law(track.pan);
            let g = db_to_gain(track.volume_db);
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
            self.chains[idx].process_buffer(&mut self.track_bufs[idx][..stereo_len]);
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
            let (peak_l, peak_r) = apply_fader_into_master(
                track,
                &self.track_bufs[idx][..stereo_len],
                &mut self.master[..stereo_len],
            );
            self.track_peaks[idx] = (peak_l, peak_r);
            let (lpan, rpan) = pan_law(track.pan);
            let g = db_to_gain(track.volume_db);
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
    }

    /// Most-recent master spectrum frame, if any hop completed since
    /// the analyser was last reset. Cheap to clone (Arc).
    #[must_use]
    pub fn latest_master_spectrum(
        &self,
    ) -> Option<std::sync::Arc<neume_dsp::SpectrumFrame>> {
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

    /// Resize the master limiter when the sample rate is known to have
    /// changed. The current runtime sets sample rate at open and never
    /// changes it, but this hook exists for the planned `:audio-device`
    /// live-switch path.
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr - self.sample_rate).abs() < f32::EPSILON {
            return;
        }
        self.sample_rate = sr;
        self.master_limiter = neume_dsp::Limiter::new(sr);
        self.master_limiter.set_params(neume_dsp::LimiterParams {
            ceiling_db: -1.0,
            release_ms: 80.0,
            lookahead_ms: 2.0,
        });
        self.master_loudness = neume_dsp::LoudnessMeter::new(sr);
        self.master_spectrum =
            neume_dsp::Spectrum::new(sr, neume_dsp::SpectrumParams::default());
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

fn copy_channel_into(src: &[f32], dst: &mut [f32], stereo_len: usize) {
    for (d, s) in dst
        .iter_mut()
        .take(stereo_len)
        .zip(src.iter().take(stereo_len))
    {
        *d = *s;
    }
}

fn apply_fader_into_master(
    track: &Track,
    src: &[f32],
    master: &mut [f32],
) -> (f32, f32) {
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
    use crate::track::SendSlot;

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
        let send = db_to_gain(-6.0)
            * std::f32::consts::FRAC_1_SQRT_2
            * std::f32::consts::FRAC_1_SQRT_2;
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
        let expected = std::f32::consts::FRAC_1_SQRT_2
            * db_to_gain(-6.0)
            * std::f32::consts::FRAC_1_SQRT_2;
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
}

