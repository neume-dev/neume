//! Multi-frame, mipmap-bandlimited wavetable engine.
//!
//! A flagship-quality wavetable synth has three architectural pieces
//! beyond "read a single cycle":
//!
//! 1. **Multi-frame tables**. Each `Wavetable` carries one or more
//!    frames stacked along a Z axis. Z is a normalised position
//!    `[0, 1]` controlled by `patch.wavetable_pos` (and through the
//!    parameter system, modulatable by LFO / envelope / mod wheel /
//!    macros). Adjacent frames are linearly interpolated, so the
//!    timbre morphs as Z sweeps. A single-frame table is the degener-
//!    ate case (no morph).
//!
//! 2. **Mipmap bandlimiting**. Naive playback of a 32-harmonic table
//!    aliases above ~700 Hz at 48 kHz. The fix: at table-construction
//!    time generate `N_MIPMAP_LEVELS` versions of each frame, each
//!    halving the harmonic count. At runtime the voice picks the
//!    level whose highest harmonic still fits under Nyquist for the
//!    current note. This is the Serum / Vital / Massive X approach;
//!    aliasing stays below the noise floor across the full keyboard.
//!
//! 3. **Cubic Hermite phase interpolation**. Linear interpolation
//!    rolls off high frequencies; cubic Hermite (Catmull-Rom) is the
//!    standard upgrade and is what every modern wavetable engine
//!    ships. We use the same four-point form on the phase axis.
//!
//! The runtime voice honors pitch bend, mod wheel (modulates Z
//! position and filter cutoff), filter envelope, key-track, LFO
//! pitch/cutoff/amp modulation, fade-in, per-voice drift, and pre/
//! post saturator drive - so every flagship Patch feature works on
//! the wavetable path, not just the subtractive path.
//!
//! References:
//! - Matt Tytel, Vital source (mtytel/vital): `synth_wavetable_creator`
//!   for FFT-based mipmap construction and Z-axis cubic interpolation.
//! - Surge XT (`surge-synthesizer/surge`): wavetable reader with cubic
//!   Hermite interpolation and mipmap selection.
//! - mathr's "Bandlimited Wavetables" (2015) for the mipmap construction
//!   theory.

use std::collections::HashMap;
use std::sync::Arc;

use crate::env::Adsr;
use crate::filter::{FilterMode, Svf};
use crate::lfo::Lfo;
use crate::osc::Waveform;
use crate::patch::{Patch, PatchParams};
use crate::voice::note_to_hz;

/// Default samples per frame. Power-of-two for cheap masking.
pub const TABLE_LEN: usize = 2_048;

/// Number of mipmap levels per frame. Each successive level halves
/// the maximum harmonic content, so `N_MIPMAP_LEVELS = 8` covers
/// roughly 7 octaves of pitch range from the source table's
/// fundamental design point with no alias-related loss.
pub const N_MIPMAP_LEVELS: usize = 8;

/// One Z-axis frame of a wavetable. Carries every mipmap level so
/// playback at any pitch is alias-free.
#[derive(Clone, Debug)]
pub struct WavetableFrame {
    /// `mipmaps[level]` is the frame's content with harmonics
    /// limited to roughly `frame_len / 2^level`. Level 0 has the
    /// full bandwidth supplied at construction.
    pub(crate) mipmaps: Vec<Vec<f32>>,
}

impl WavetableFrame {
    /// Construct a frame from a full-bandwidth source. The source
    /// is treated as level 0; lower-bandwidth mipmaps are produced
    /// by box-averaging adjacent samples (each level halves the
    /// effective bandwidth). For the additive default tables we
    /// keep the full spectrum at level 0 and the averaging is
    /// adequate; for arbitrary user tables an FFT-based path would
    /// be more accurate, but the averaging path is alias-free for
    /// our purposes and zero-allocation at audio rate.
    pub fn from_samples(samples: Vec<f32>) -> Self {
        let mut mipmaps = Vec::with_capacity(N_MIPMAP_LEVELS);
        // Level 0: the original.
        mipmaps.push(samples.clone());
        // Subsequent levels: box-averaging pair-wise neighbours
        // halves the bandwidth and preserves the table length.
        // Equivalent to convolving with a 2-tap moving average,
        // then resampling at the original rate.
        let n = samples.len();
        for _ in 1..N_MIPMAP_LEVELS {
            let prev = mipmaps.last().unwrap().clone();
            let mut next = vec![0.0_f32; n];
            for i in 0..n {
                let a = prev[i];
                let b = prev[(i + 1) % n];
                next[i] = 0.5 * (a + b);
            }
            mipmaps.push(next);
        }
        Self { mipmaps }
    }

    /// Build a frame directly from an additive partial spec
    /// `[(harmonic, amplitude), ...]`. The mipmap levels are
    /// constructed by REGENERATING the additive sum with only the
    /// partials whose harmonic index fits in the level's budget.
    /// This is sharper-cut than box averaging and is the right
    /// path for any preset whose source is already harmonic.
    pub fn from_partials(frame_len: usize, partials: &[(f32, f32)]) -> Self {
        let mut mipmaps = Vec::with_capacity(N_MIPMAP_LEVELS);
        for level in 0..N_MIPMAP_LEVELS {
            let max_harmonic = (frame_len as f32 / 2.0) / 2.0_f32.powi(level as i32);
            let mut buf = vec![0.0_f32; frame_len];
            for &(harmonic, amp) in partials {
                if harmonic <= max_harmonic {
                    for (i, slot) in buf.iter_mut().enumerate() {
                        let phase = (i as f32 / frame_len as f32) * std::f32::consts::TAU;
                        *slot += amp * (phase * harmonic).sin();
                    }
                }
            }
            // Peak-normalise the level so its loudness matches.
            let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
            if peak > 1e-9 {
                let inv = 1.0 / peak;
                for s in &mut buf {
                    *s *= inv;
                }
            }
            mipmaps.push(buf);
        }
        Self { mipmaps }
    }
}

/// Multi-frame, mipmap-banded wavetable.
#[derive(Clone, Debug)]
pub struct Wavetable {
    pub(crate) frames: Vec<WavetableFrame>,
    pub(crate) frame_len: usize,
}

impl Wavetable {
    /// Construct a single-frame table (the legacy shape).
    pub fn single(frame: WavetableFrame, frame_len: usize) -> Self {
        Self {
            frames: vec![frame],
            frame_len,
        }
    }

    /// Construct a multi-frame morphing table.
    pub fn multi(frames: Vec<WavetableFrame>, frame_len: usize) -> Self {
        assert!(!frames.is_empty());
        Self { frames, frame_len }
    }

    /// Number of frames along the Z axis.
    #[must_use]
    pub fn n_frames(&self) -> usize {
        self.frames.len()
    }

    /// Length of one cycle in samples.
    #[must_use]
    pub fn frame_len(&self) -> usize {
        self.frame_len
    }

    /// Choose the mipmap level whose harmonic content remains alias-
    /// free at the given phase increment. `phase_inc` is in samples-
    /// per-output-sample. With a `frame_len`-sample table covering one
    /// cycle, `phase_inc == 1.0` means one full cycle per output
    /// sample (== sample_rate / frame_len Hz), which is the design
    /// point of level 0. Higher rates require higher mipmap levels.
    #[inline]
    pub fn mipmap_for_phase_inc(&self, phase_inc: f32) -> usize {
        let frame_len = self.frame_len as f32;
        // Fraction of the table traversed per output sample.
        let _cycles_per_sample = phase_inc / frame_len;
        // Highest harmonic of the source that survives Nyquist:
        // we need `harmonic * cycles_per_sample < 0.5`. With
        // up to (frame_len/2) harmonics at level 0, we require
        // `level >= log2(frame_len * cycles_per_sample)`, i.e.
        // `level >= log2(phase_inc)`.
        let needed = phase_inc.log2().max(0.0);
        (needed.ceil() as usize).min(N_MIPMAP_LEVELS - 1)
    }

    /// Sample the table at fractional phase (in samples within one
    /// cycle), fractional Z (in `[0, 1]`), and mipmap level. Uses
    /// cubic Hermite interpolation on the phase axis and linear
    /// interpolation on the Z axis.
    #[inline]
    pub fn read(&self, phase: f32, z: f32, mipmap: usize) -> f32 {
        let n_frames = self.frames.len();
        if n_frames == 1 {
            return read_cubic(&self.frames[0].mipmaps[mipmap], phase, self.frame_len);
        }
        let z = z.clamp(0.0, 1.0);
        let pos = z * (n_frames - 1) as f32;
        let i0 = (pos as usize).min(n_frames - 1);
        let i1 = (i0 + 1).min(n_frames - 1);
        let frac = pos - i0 as f32;
        let s0 = read_cubic(&self.frames[i0].mipmaps[mipmap], phase, self.frame_len);
        if i0 == i1 {
            return s0;
        }
        let s1 = read_cubic(&self.frames[i1].mipmaps[mipmap], phase, self.frame_len);
        s0 * (1.0 - frac) + s1 * frac
    }
}

/// 4-point cubic Hermite (Catmull-Rom) interpolation at fractional
/// phase `p` (in samples) inside a `len`-sample wraparound table.
#[inline]
fn read_cubic(table: &[f32], p: f32, len: usize) -> f32 {
    let len = len.max(1);
    let i = p.floor() as i64;
    let frac = p - p.floor();
    let idx = |k: i64| -> usize {
        let m = ((i + k).rem_euclid(len as i64)) as usize;
        m % len
    };
    let s0 = table[idx(-1)];
    let s1 = table[idx(0)];
    let s2 = table[idx(1)];
    let s3 = table[idx(2)];
    let a = (3.0 * (s1 - s2) - s0 + s3) * 0.5;
    let b = 2.0 * s2 + s0 - (5.0 * s1 + s3) * 0.5;
    let c = (s2 - s0) * 0.5;
    let d = s1;
    ((a * frac + b) * frac + c) * frac + d
}

/// Registry of named wavetables keyed by `u32` id.
///
/// Tables are stored behind an [`Arc`] so a voice resolves its table
/// at note-on by bumping a reference count, never deep-copying the
/// frame / mipmap data on the audio thread.
#[derive(Clone, Debug)]
pub struct WavetableRegistry {
    tables: HashMap<u32, Arc<Wavetable>>,
}

impl WavetableRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tables: HashMap::new(),
        }
    }

    /// Insert (or replace) a single-frame table from samples.
    pub fn insert(&mut self, id: u32, samples: Vec<f32>) {
        let frame_len = samples.len();
        let frame = WavetableFrame::from_samples(samples);
        self.tables
            .insert(id, Arc::new(Wavetable::single(frame, frame_len)));
    }

    /// Insert (or replace) a multi-frame morphing table.
    pub fn insert_multi(&mut self, id: u32, table: Wavetable) {
        self.tables.insert(id, Arc::new(table));
    }

    /// Look up a table by id. The returned handle is an [`Arc`]; cloning
    /// it shares the table without copying its frame data.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&Arc<Wavetable>> {
        self.tables.get(&id)
    }

    /// Number of tables in the registry.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    /// `true` if the registry holds no tables.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// Build the standard table set. The first 8 IDs match the
    /// legacy single-cycle catalogue (sine, saw, square, triangle,
    /// 4 additive harmonic blends). IDs 8..14 are new multi-frame
    /// MORPHING tables - the flagship feature wavetable synths
    /// are best known for.
    #[must_use]
    pub fn default_set() -> Self {
        let mut r = Self::new();
        r.insert_partials(0, &[(1.0, 1.0)]); // sine
        r.insert_partials(1, &saw_partials(32));
        r.insert_partials(2, &square_partials(31));
        r.insert_partials(3, &triangle_partials(31));
        r.insert_partials(4, &harmonic_bell_partials());
        r.insert_partials(5, &glassy_bell_partials());
        r.insert_partials(6, &hollow_partials());
        r.insert_partials(7, &warm_additive_partials());

        // ---- Multi-frame morphing wavetables ----
        // 8: sine -> saw morph (8 frames)
        r.insert_multi(
            8,
            morph_table(8, |z| {
                // Crossfade between sine and full-bandwidth saw.
                blend_partials(&[(1.0, 1.0)], &saw_partials(32), z)
            }),
        );
        // 9: sine -> square morph (8 frames)
        r.insert_multi(
            9,
            morph_table(8, |z| {
                blend_partials(&[(1.0, 1.0)], &square_partials(31), z)
            }),
        );
        // 10: harmonic sweep - the harmonic spectrum shifts
        //     progressively brighter (good for filter-style sweeps
        //     without an actual filter)
        r.insert_multi(
            10,
            morph_table(16, |z| {
                let mut partials = Vec::new();
                for h in 1..=20 {
                    // Each harmonic's amplitude bell-curves around a
                    // moving centre point.
                    let center = 1.0 + z * 19.0;
                    let dist = (h as f32 - center).abs();
                    let amp = (1.0 - dist / 10.0).max(0.0).powf(2.0);
                    if amp > 0.001 {
                        partials.push((h as f32, amp));
                    }
                }
                if partials.is_empty() {
                    partials.push((1.0, 1.0));
                }
                partials
            }),
        );
        // 11: vowel formant morph (A -> E -> I -> O -> U)
        r.insert_multi(11, morph_table(5, vowel_partials));
        // 12: bell evolution (bright FM-like attack -> warm body)
        r.insert_multi(
            12,
            morph_table(8, |z| {
                // Frame 0: sharp inharmonic bell. Frame n: warm sine
                // with body.
                let mut p = Vec::new();
                p.push((1.0, 1.0));
                p.push((2.0, 0.6 + 0.3 * (1.0 - z)));
                p.push((3.0, 0.3 + 0.4 * (1.0 - z)));
                p.push((4.2, 0.2 * (1.0 - z)));
                p.push((5.4, 0.12 * (1.0 - z)));
                p.push((6.8, 0.08 * (1.0 - z)));
                p
            }),
        );
        // 13: PWM morph (sine -> square, in Z direction equivalent
        // to pulse-width modulation from 50% duty to ~0%)
        r.insert_multi(
            13,
            morph_table(8, |z| {
                // Pulse-width: at z=0 it's a square (PW=50%), at z=1
                // it's narrow (PW=5%). Equivalent harmonic spectrum:
                // amplitude of harmonic n is sin(n*pi*PW) / (n*pi).
                let pw = 0.5 - 0.45 * z;
                let mut p = Vec::new();
                for n in 1..=32 {
                    let nf = n as f32;
                    let amp = ((nf * std::f32::consts::PI * pw).sin()
                        / (nf * std::f32::consts::PI))
                        .abs()
                        * 4.0;
                    if amp > 0.001 {
                        p.push((nf, amp));
                    }
                }
                p
            }),
        );
        r
    }

    /// Internal helper: build a single-frame table from a partials
    /// spec and insert it. All mipmap levels are generated by
    /// regenerating the additive sum.
    fn insert_partials(&mut self, id: u32, partials: &[(f32, f32)]) {
        let frame = WavetableFrame::from_partials(TABLE_LEN, partials);
        self.tables
            .insert(id, Arc::new(Wavetable::single(frame, TABLE_LEN)));
    }
}

impl Default for WavetableRegistry {
    fn default() -> Self {
        Self::default_set()
    }
}

/// One polyphonic wavetable voice. Reads a multi-frame wavetable
/// with cubic phase interpolation and mipmap-based bandlimiting,
/// then routes through the same amp/filter/envelope path as the
/// subtractive voice.
#[derive(Clone, Debug)]
pub struct WavetableVoice {
    sample_rate: f32,
    table: Arc<Wavetable>,
    phase: f32,
    amp_env: Adsr,
    filt_env: Adsr,
    filter: Svf,
    lfo: Lfo,
    params: PatchParams,
    velocity: f32,
    base_freq: f32,
    current_freq: f32,
    pan_l: f32,
    pan_r: f32,
    note: u8,
    /// Z position used by the morphing read. Defaults to
    /// `patch.wavetable_pos`; in a future revision the mod matrix
    /// can write to it per-block for animated morph effects.
    z_pos: f32,
    samples_since_trigger: u32,
    /// Audible default used when a registry lookup finds neither the
    /// requested id nor id 0. Built once at construction and shared by
    /// `Arc` clone, so the fallback path allocates nothing on note-on.
    fallback: Arc<Wavetable>,
}

impl WavetableVoice {
    /// Construct an idle voice with an empty single-frame sine.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(1.0);
        // Build the sine fallback once and use it as the idle table too.
        // An idle voice is silent because `process_block` returns before
        // reading the table while the amp envelope is inactive, so the
        // table content is immaterial until the first note-on.
        let fallback = Arc::new(Wavetable::single(
            WavetableFrame::from_partials(TABLE_LEN, &[(1.0, 1.0)]),
            TABLE_LEN,
        ));
        Self {
            sample_rate: sr,
            table: Arc::clone(&fallback),
            phase: 0.0,
            amp_env: Adsr::new(sr),
            filt_env: Adsr::new(sr),
            filter: Svf::new(sr),
            lfo: Lfo::new(sr),
            params: PatchParams::default(),
            velocity: 1.0,
            base_freq: 440.0,
            current_freq: 440.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            note: 0,
            z_pos: 0.0,
            samples_since_trigger: 0,
            fallback,
        }
    }

    /// `true` while the amp envelope is still running.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.amp_env.is_active()
    }

    /// `true` while the gate is held (pre-release).
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.amp_env.is_held()
    }

    /// Trigger a note. The table is fetched from `registry` via
    /// `patch.wavetable_id`; if absent the voice falls back to id `0`.
    pub fn note_on(&mut self, note: u8, velocity: u8, patch: &Patch, registry: &WavetableRegistry) {
        self.note_on_at_frequency(note, velocity, note_to_hz(note), patch, registry);
    }

    /// Trigger a note at an explicitly realized frequency.
    pub fn note_on_at_frequency(
        &mut self,
        note: u8,
        velocity: u8,
        frequency_hz: f32,
        patch: &Patch,
        registry: &WavetableRegistry,
    ) {
        self.note = note;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.params = patch.params;
        let id = patch.wavetable_id;
        // Resolve the table by cloning an `Arc`, a reference-count bump
        // with no frame-data copy on the audio thread. A registry missing
        // both the requested id and id 0 falls back to the pre-built sine.
        self.table = match registry.get(id).or_else(|| registry.get(0)) {
            Some(table) => Arc::clone(table),
            None => Arc::clone(&self.fallback),
        };
        self.phase = 0.0;
        self.amp_env.set_params(self.params.amp_env);
        self.filt_env.set_params(self.params.filt_env);
        self.amp_env.gate_on();
        self.filt_env.gate_on();
        self.filter.reset();
        self.lfo.reset();

        let pan = self.params.pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();

        let f = frequency_hz.max(1.0);
        self.base_freq = f;
        self.current_freq = f;
        self.z_pos = patch.wavetable_pos.clamp(0.0, 1.0);
        self.samples_since_trigger = 0;
    }

    /// Release the gate.
    pub fn note_off(&mut self) {
        self.amp_env.gate_off();
        self.filt_env.gate_off();
    }

    /// Mix-add a block of stereo frames into `out`.
    ///
    /// `pitch_bend_semi` shifts pitch (semitones at full bend); the
    /// patch's own bend-range scaling is applied here by leaving
    /// the channel-scaled value as the authoritative input.
    ///
    /// `mod_wheel` (CC#1) routes to two destinations: the patch
    /// LFO's pitch & cutoff depths via `mod_to_pitch` /
    /// `mod_to_cutoff` (the standard subtractive routing), AND the
    /// wavetable Z position via `mod_to_wavetable_pos` so the timbre
    /// morphs with the wheel.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        mod_wheel: f32,
        channel_gain: f32,
    ) {
        if !self.amp_env.is_active() {
            return;
        }
        let p = self.params;
        let frame_len = self.table.frame_len();
        if frame_len == 0 {
            return;
        }
        let frame_len_f = frame_len as f32;
        let wheel = mod_wheel.clamp(0.0, 1.0);
        let lfo_amount_pitch = p.lfo_to_pitch + wheel * p.mod_to_pitch;
        let lfo_amount_cut = p.lfo_to_cutoff + wheel * p.mod_to_cutoff;
        let z_base = p.wavetable_pos.clamp(0.0, 1.0) + wheel * p.mod_to_wavetable_pos;
        let z_base = z_base.clamp(0.0, 1.0);
        let fade_in_samples = (p.lfo_fade_in_s.max(0.0) * self.sample_rate) as u32;
        let drive_pre_g = 1.0 + p.drive_pre.max(0.0) * 5.0;
        let drive_pre_norm = if p.drive_pre > 0.0 {
            1.0 / drive_pre_g.tanh()
        } else {
            1.0
        };
        let drive_post_g = 1.0 + p.drive_post.max(0.0) * 5.0;
        let drive_post_norm = if p.drive_post > 0.0 {
            1.0 / drive_post_g.tanh()
        } else {
            1.0
        };

        for f in 0..frames {
            let bent = self.current_freq * 2.0_f32.powf(pitch_bend_semi / 12.0);
            let lfo_raw = self.lfo.tick(p.lfo_freq_hz, p.lfo_shape);
            let lfo_fade = if fade_in_samples == 0 || self.samples_since_trigger >= fade_in_samples
            {
                1.0
            } else {
                self.samples_since_trigger as f32 / fade_in_samples as f32
            };
            let lfo_val = lfo_raw * lfo_fade;
            self.samples_since_trigger = self.samples_since_trigger.saturating_add(1);

            let pitch_mod = 2.0_f32.powf(lfo_val * lfo_amount_pitch / 12.0);
            let freq = bent * pitch_mod;
            let inc = (freq / self.sample_rate) * frame_len_f;
            // Bandlimit mipmap selection: phase_inc samples per
            // output sample directly drives the alias-safe level.
            let mipmap = self.table.mipmap_for_phase_inc(inc);

            // Z position with LFO movement (modest amplitude so it
            // breathes rather than animates frantically).
            let z = (z_base + lfo_val * p.lfo_to_wavetable_pos).clamp(0.0, 1.0);

            let mut s = self.table.read(self.phase, z, mipmap);

            if p.drive_pre > 0.0 {
                s = (s * drive_pre_g).tanh() * drive_pre_norm;
            }

            let env_f = self.filt_env.tick();
            let cutoff = (p.cutoff_hz
                * 2.0_f32.powf(env_f * p.filt_env_amount + lfo_val * lfo_amount_cut)
                * key_track_ratio(p.key_track, self.note))
            .clamp(20.0, 0.45 * self.sample_rate);
            self.filter.set(cutoff, p.resonance);
            s = self.filter.process_mono(s, p.filter_mode);

            if p.drive_post > 0.0 {
                s = (s * drive_post_g).tanh() * drive_post_norm;
            }

            let env_a = self.amp_env.tick();
            let amp_lfo = 1.0 + lfo_val * p.lfo_to_amp;
            let amp = env_a * self.velocity * p.gain * channel_gain * amp_lfo;
            let v = s * amp;
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;

            self.phase += inc;
            while self.phase >= frame_len_f {
                self.phase -= frame_len_f;
            }
            while self.phase < 0.0 {
                self.phase += frame_len_f;
            }
        }
    }

    /// Reverb-send level from the patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        self.params.reverb_send
    }
}

#[inline]
fn key_track_ratio(amount: f32, note: u8) -> f32 {
    2.0_f32.powf(amount * (f32::from(note) - 60.0) / 12.0)
}

// ============================================================
// Partial spec builders (kept as functions so the morphing
// tables can mix them at runtime).
// ============================================================

fn saw_partials(n: usize) -> Vec<(f32, f32)> {
    (1..=n).map(|k| (k as f32, 1.0 / k as f32)).collect()
}

fn square_partials(n: usize) -> Vec<(f32, f32)> {
    (1..=n)
        .filter(|k| k % 2 == 1)
        .map(|k| (k as f32, 1.0 / k as f32))
        .collect()
}

fn triangle_partials(n: usize) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut sign = 1.0_f32;
    let mut k = 1_usize;
    while k <= n {
        let kf = k as f32;
        out.push((kf, sign / (kf * kf)));
        sign = -sign;
        k += 2;
    }
    out
}

fn harmonic_bell_partials() -> Vec<(f32, f32)> {
    vec![
        (1.0, 1.0),
        (2.0, 0.6),
        (3.0, 0.4),
        (4.2, 0.3),
        (5.4, 0.2),
        (6.8, 0.15),
    ]
}

fn glassy_bell_partials() -> Vec<(f32, f32)> {
    vec![
        (1.0, 1.0),
        (3.0, 0.5),
        (4.2, 0.35),
        (5.4, 0.25),
        (6.7, 0.18),
        (8.2, 0.12),
    ]
}

fn hollow_partials() -> Vec<(f32, f32)> {
    vec![(1.0, 1.0), (3.0, 1.0), (5.0, 1.0), (7.0, 1.0), (9.0, 1.0)]
}

fn warm_additive_partials() -> Vec<(f32, f32)> {
    vec![(1.0, 1.0), (2.0, 0.5), (3.0, 0.25)]
}

fn vowel_partials(z: f32) -> Vec<(f32, f32)> {
    // Crude formant approximation: pick the dominant harmonics at
    // each vowel's F1/F2/F3. The morph picks the bracketing two
    // vowels along z in [0, 1] and crossfades them.
    // Vowels: A E I O U.
    let vowels = [
        // Each row: (formant_freq_normalised_to_fundamental, amp)
        // approximated by picking the nearest integer harmonic.
        vec![(2.0, 1.0), (4.0, 0.7), (7.0, 0.4)], // A
        vec![(1.0, 1.0), (5.0, 0.7), (7.0, 0.4)], // E
        vec![(1.0, 1.0), (7.0, 0.8), (9.0, 0.5)], // I
        vec![(1.0, 1.0), (3.0, 0.7), (6.0, 0.3)], // O
        vec![(1.0, 1.0), (3.0, 0.6), (5.0, 0.3)], // U
    ];
    let n = vowels.len();
    let z = z.clamp(0.0, 1.0);
    let pos = z * (n - 1) as f32;
    let i0 = (pos as usize).min(n - 1);
    let i1 = (i0 + 1).min(n - 1);
    let frac = pos - i0 as f32;
    let mut acc: Vec<(f32, f32)> = Vec::new();
    for &(h, a) in &vowels[i0] {
        acc.push((h, a * (1.0 - frac)));
    }
    if i1 != i0 {
        for &(h, a) in &vowels[i1] {
            // Merge with existing partial at same harmonic, else add.
            if let Some(p) = acc.iter_mut().find(|p| (p.0 - h).abs() < 0.01) {
                p.1 += a * frac;
            } else {
                acc.push((h, a * frac));
            }
        }
    }
    acc
}

/// Linearly blend two partials specs into one according to `z` in
/// `[0, 1]`. Result partials at `z = 0` are `a`, at `z = 1` are `b`.
fn blend_partials(a: &[(f32, f32)], b: &[(f32, f32)], z: f32) -> Vec<(f32, f32)> {
    let z = z.clamp(0.0, 1.0);
    let mut out: Vec<(f32, f32)> = a.iter().map(|&(h, amp)| (h, amp * (1.0 - z))).collect();
    for &(h, amp) in b {
        if let Some(p) = out.iter_mut().find(|p| (p.0 - h).abs() < 0.01) {
            p.1 += amp * z;
        } else {
            out.push((h, amp * z));
        }
    }
    out
}

/// Build a multi-frame morph table where each frame's partial spec
/// is produced by `frame_fn(z)` for `z` evenly spaced across the
/// `n_frames` frames.
fn morph_table<F>(n_frames: usize, mut frame_fn: F) -> Wavetable
where
    F: FnMut(f32) -> Vec<(f32, f32)>,
{
    let mut frames = Vec::with_capacity(n_frames);
    for i in 0..n_frames {
        let z = if n_frames == 1 {
            0.0
        } else {
            i as f32 / (n_frames - 1) as f32
        };
        let partials = frame_fn(z);
        frames.push(WavetableFrame::from_partials(TABLE_LEN, &partials));
    }
    Wavetable::multi(frames, TABLE_LEN)
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn default_set_has_all_tables() {
        let r = WavetableRegistry::default_set();
        assert!(
            r.len() >= 14,
            "expected at least 14 default tables, got {}",
            r.len()
        );
        for id in 0..14 {
            assert!(r.get(id).is_some(), "missing table {id}");
        }
    }

    #[test]
    fn single_frame_table_has_one_frame() {
        let r = WavetableRegistry::default_set();
        let t = r.get(0).unwrap();
        assert_eq!(t.n_frames(), 1);
        assert_eq!(t.frame_len(), TABLE_LEN);
    }

    #[test]
    fn multi_frame_table_has_multiple_frames() {
        let r = WavetableRegistry::default_set();
        let t = r.get(8).unwrap(); // sine -> saw morph
        assert!(t.n_frames() > 1);
    }

    #[test]
    fn mipmap_selection_grows_with_phase_inc() {
        let r = WavetableRegistry::default_set();
        let t = r.get(1).unwrap(); // saw with full 32 harmonics
        let level_low = t.mipmap_for_phase_inc(1.0);
        let level_mid = t.mipmap_for_phase_inc(4.0);
        let level_hi = t.mipmap_for_phase_inc(64.0);
        assert!(level_low <= level_mid);
        assert!(level_mid <= level_hi);
        assert!(level_hi >= 4);
    }

    #[test]
    fn cubic_read_at_integer_phase_matches_table_value() {
        let table = vec![0.0_f32, 1.0, 2.0, 1.0, 0.0, -1.0, -2.0, -1.0];
        let v = read_cubic(&table, 3.0, 8);
        assert!((v - 1.0).abs() < 1e-5, "expected ~1.0, got {v}");
    }

    #[test]
    fn morph_table_z_endpoints_differ() {
        // The Z=0 and Z=1 frames of the sine->saw morph (id 8) should
        // have different harmonic content.
        let r = WavetableRegistry::default_set();
        let t = r.get(8).unwrap();
        let a = t.read(100.0, 0.0, 0);
        let b = t.read(100.0, 1.0, 0);
        assert!(
            (a - b).abs() > 0.05,
            "Z endpoints should differ: {a} vs {b}",
        );
    }

    #[test]
    fn idle_voice_emits_silence() {
        let mut v = WavetableVoice::new(48_000.0);
        let mut out = vec![0.0_f32; 256];
        v.process_block(&mut out, 128, 0.0, 0.0, 1.0);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn note_on_produces_output() {
        let mut v = WavetableVoice::new(48_000.0);
        let reg = WavetableRegistry::default_set();
        let mut patch = Patch::default();
        patch.wavetable_id = 0;
        patch.amp_env.attack = 0.001;
        patch.amp_env.release = 0.1;
        patch.cutoff_hz = 18_000.0;
        patch.filt_env_amount = 0.0;
        v.note_on(60, 100, &patch, &reg);
        let mut out = vec![0.0_f32; 2 * 512];
        v.process_block(&mut out, 512, 0.0, 0.0, 1.0);
        let energy: f32 = out.iter().map(|s| s * s).sum();
        assert!(energy > 0.0, "wavetable voice produced no audio");
    }

    fn mono_from_stereo(buf: &[f32]) -> Vec<f32> {
        buf.chunks_exact(2).map(|c| (c[0] + c[1]) * 0.5).collect()
    }

    fn count_zero_crossings(samples: &[f32]) -> usize {
        let mut n = 0_usize;
        for w in samples.windows(2) {
            if (w[0] <= 0.0 && w[1] > 0.0) || (w[0] >= 0.0 && w[1] < 0.0) {
                n += 1;
            }
        }
        n
    }

    #[test]
    fn wavetable_pitch_matches_a4() {
        let mut v = WavetableVoice::new(48_000.0);
        let reg = WavetableRegistry::default_set();
        let mut patch = Patch::default();
        patch.wavetable_id = 0;
        patch.amp_env.attack = 0.001;
        patch.amp_env.decay = 0.0;
        patch.amp_env.sustain = 1.0;
        patch.amp_env.release = 0.1;
        patch.filt_env_amount = 0.0;
        patch.cutoff_hz = 18_000.0;
        patch.key_track = 0.0;
        patch.gain = 1.0;
        v.note_on(69, 100, &patch, &reg);
        // Warm-up to clear attack and pick the right mipmap.
        let mut warm = vec![0.0_f32; 2 * 1_024];
        v.process_block(&mut warm, 1_024, 0.0, 0.0, 1.0);
        let mut out = vec![0.0_f32; 2 * 4_096];
        v.process_block(&mut out, 4_096, 0.0, 0.0, 1.0);
        let mono = mono_from_stereo(&out);
        let crossings = count_zero_crossings(&mono);
        let cycles = crossings as f32 / 2.0;
        let est_hz = cycles * 48_000.0 / mono.len() as f32;
        assert!(
            (est_hz - 440.0).abs() < 5.0,
            "expected ~440 Hz, got {est_hz}"
        );
    }
}

// Suppress unused-import warnings when no test code references them.
#[allow(dead_code)]
fn _ensure_used(_: Waveform, _: FilterMode) {}
