//! Band-limited wavetable voice and registry.
//!
//! A [`WavetableRegistry`] holds a fixed set of one-cycle f32 tables
//! keyed by `u32`. Each [`WavetableVoice`] picks one table by id at
//! note-on and reads it back with linear interpolation; the per-voice
//! phase increment is `freq / sample_rate`, so each table renders one
//! fundamental cycle per period. Tables are preallocated; the audio
//! thread never allocates.
//!
//! The default set (`WavetableRegistry::default_set`) covers:
//!
//! - `0` sine
//! - `1` saw (32-harmonic Fourier reconstruction, band-limited)
//! - `2` square (odd-harmonic, band-limited)
//! - `3` triangle (odd-harmonic, band-limited)
//! - `4` harmonic-bell (1, 2, 3, 4.2, 5.4, 6.8 partials, decaying)
//! - `5` glassy-bell (1, 3, 4.2, 5.4, 6.7, 8.2 partials)
//! - `6` hollow (1, 3, 5, 7, 9 odd partials at unit amplitude)
//! - `7` warm-additive (1, 2, 3 partials with 1, 0.5, 0.25 amplitudes)

use std::collections::HashMap;

use crate::env::Adsr;
use crate::filter::Svf;
use crate::patch::Patch;
use crate::voice::note_to_hz;

/// Default table length (one cycle). Power-of-two for cheap masking.
pub const TABLE_LEN: usize = 2_048;

/// Pre-built collection of one-cycle wavetables, addressed by `u32` id.
#[derive(Clone, Debug)]
pub struct WavetableRegistry {
    tables: HashMap<u32, Vec<f32>>,
}

impl WavetableRegistry {
    /// Build an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tables: HashMap::new(),
        }
    }

    /// Insert (or replace) a table at `id`. The table is normalised to
    /// peak `1.0` to keep gain consistent across patches.
    pub fn insert(&mut self, id: u32, mut table: Vec<f32>) {
        let peak = table.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        if peak > f32::EPSILON {
            let inv = 1.0 / peak;
            for s in &mut table {
                *s *= inv;
            }
        }
        self.tables.insert(id, table);
    }

    /// Look up a table by id; falls back to `None` if not present.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&[f32]> {
        self.tables.get(&id).map(std::vec::Vec::as_slice)
    }

    /// Number of tables in the registry.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    /// `true` if no tables are present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// Build the standard 8-table set (sine, saw, square, triangle,
    /// 4 harmonic-additive variants).
    #[must_use]
    pub fn default_set() -> Self {
        let mut r = Self::new();
        r.insert(0, build_sine(TABLE_LEN));
        r.insert(1, build_band_limited_saw(TABLE_LEN, 32));
        r.insert(2, build_band_limited_square(TABLE_LEN, 31));
        r.insert(3, build_band_limited_triangle(TABLE_LEN, 31));
        r.insert(4, build_additive(TABLE_LEN, &harmonic_bell_partials()));
        r.insert(5, build_additive(TABLE_LEN, &glassy_bell_partials()));
        r.insert(6, build_additive(TABLE_LEN, &hollow_partials()));
        r.insert(7, build_additive(TABLE_LEN, &warm_additive_partials()));
        r
    }
}

impl Default for WavetableRegistry {
    fn default() -> Self {
        Self::default_set()
    }
}

/// One polyphonic wavetable voice: phase accumulator + linear interp,
/// then amp ADSR, optional resonant low-pass, and stereo pan.
#[derive(Clone, Debug)]
pub struct WavetableVoice {
    sample_rate: f32,
    table: Vec<f32>,
    phase: f32,
    amp_env: Adsr,
    filt_env: Adsr,
    filter: Svf,
    patch: Patch,
    velocity: f32,
    base_freq: f32,
    current_freq: f32,
    pan_l: f32,
    pan_r: f32,
    note: u8,
}

impl WavetableVoice {
    /// Construct an idle voice with an empty (single-zero) table.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            table: vec![0.0],
            phase: 0.0,
            amp_env: Adsr::new(sample_rate),
            filt_env: Adsr::new(sample_rate),
            filter: Svf::new(sample_rate),
            patch: Patch::default(),
            velocity: 1.0,
            base_freq: 440.0,
            current_freq: 440.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            note: 0,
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

    /// Trigger a note with `patch`. The table comes from `registry`
    /// via `patch.wavetable_id`; if missing, the voice uses a sine.
    pub fn note_on(&mut self, note: u8, velocity: u8, patch: &Patch, registry: &WavetableRegistry) {
        self.note = note;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.patch = patch.clone();
        let id = patch.wavetable_id;
        let chosen = registry.get(id).or_else(|| registry.get(0));
        self.table.clear();
        match chosen {
            Some(t) if !t.is_empty() => self.table.extend_from_slice(t),
            _ => self.table.push(0.0),
        }
        self.phase = 0.0;
        self.amp_env.set_params(self.patch.amp_env);
        self.filt_env.set_params(self.patch.filt_env);
        self.amp_env.gate_on();
        self.filt_env.gate_on();
        self.filter.reset();

        let pan = self.patch.pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();

        let f = note_to_hz(note);
        self.base_freq = f;
        self.current_freq = f;
    }

    /// Release the gate.
    pub fn note_off(&mut self) {
        self.amp_env.gate_off();
        self.filt_env.gate_off();
    }

    /// Mix-add a block of stereo frames into `out`.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        _mod_wheel: f32,
        channel_gain: f32,
    ) {
        if !self.amp_env.is_active() {
            return;
        }
        let p = &self.patch;
        let table_len = self.table.len();
        if table_len == 0 {
            return;
        }
        let table_len_f = table_len as f32;

        for f in 0..frames {
            let bent = self.current_freq * 2.0_f32.powf(pitch_bend_semi / 12.0);
            let inc = (bent / self.sample_rate) * table_len_f;
            // Linear interpolation.
            let i0 = self.phase.floor() as usize % table_len;
            let i1 = (i0 + 1) % table_len;
            let frac = self.phase - self.phase.floor();
            let s_raw = self.table[i0] * (1.0 - frac) + self.table[i1] * frac;

            // Filter.
            let env_f = self.filt_env.tick();
            let cutoff = (p.cutoff_hz
                * 2.0_f32.powf(env_f * p.filt_env_amount)
                * key_track_ratio(p.key_track, self.note))
            .clamp(20.0, 0.45 * self.sample_rate);
            self.filter.set(cutoff, p.resonance);
            let s = self.filter.process_mono(s_raw, p.filter_mode);

            let env_a = self.amp_env.tick();
            let amp = env_a * self.velocity * p.gain * channel_gain;
            let v = s * amp;
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;

            self.phase += inc;
            while self.phase >= table_len_f {
                self.phase -= table_len_f;
            }
            while self.phase < 0.0 {
                self.phase += table_len_f;
            }
        }
    }

    /// Reverb-send level from the patch.
    #[must_use]
    pub fn reverb_send(&self) -> f32 {
        self.patch.reverb_send
    }

    /// Host sample rate the voice was constructed at.
    #[must_use]
    pub(crate) fn sr(&self) -> f32 {
        self.sample_rate
    }
}

#[inline]
fn key_track_ratio(amount: f32, note: u8) -> f32 {
    2.0_f32.powf(amount * (f32::from(note) - 60.0) / 12.0)
}

fn build_sine(len: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity(len);
    for i in 0..len {
        let phase = (i as f32 / len as f32) * std::f32::consts::TAU;
        v.push(phase.sin());
    }
    v
}

fn build_additive(len: usize, partials: &[(f32, f32)]) -> Vec<f32> {
    let mut v = vec![0.0_f32; len];
    for (idx, slot) in v.iter_mut().enumerate() {
        let phase = (idx as f32 / len as f32) * std::f32::consts::TAU;
        let mut acc = 0.0_f32;
        for &(harmonic, amp) in partials {
            acc += amp * (phase * harmonic).sin();
        }
        *slot = acc;
    }
    v
}

fn build_band_limited_saw(len: usize, harmonics: usize) -> Vec<f32> {
    let mut v = vec![0.0_f32; len];
    for (idx, slot) in v.iter_mut().enumerate() {
        let phase = (idx as f32 / len as f32) * std::f32::consts::TAU;
        let mut acc = 0.0_f32;
        for k in 1..=harmonics {
            acc += (phase * k as f32).sin() / k as f32;
        }
        *slot = acc * (2.0 / std::f32::consts::PI);
    }
    v
}

fn build_band_limited_square(len: usize, harmonics: usize) -> Vec<f32> {
    let mut v = vec![0.0_f32; len];
    for (idx, slot) in v.iter_mut().enumerate() {
        let phase = (idx as f32 / len as f32) * std::f32::consts::TAU;
        let mut acc = 0.0_f32;
        let mut k = 1_usize;
        while k <= harmonics {
            acc += (phase * k as f32).sin() / k as f32;
            k += 2;
        }
        *slot = acc * (4.0 / std::f32::consts::PI);
    }
    v
}

fn build_band_limited_triangle(len: usize, harmonics: usize) -> Vec<f32> {
    let mut v = vec![0.0_f32; len];
    for (idx, slot) in v.iter_mut().enumerate() {
        let phase = (idx as f32 / len as f32) * std::f32::consts::TAU;
        let mut acc = 0.0_f32;
        let mut k = 1_usize;
        let mut sign = 1.0_f32;
        while k <= harmonics {
            let kf = k as f32;
            acc += sign * (phase * kf).sin() / (kf * kf);
            sign = -sign;
            k += 2;
        }
        *slot = acc * (8.0 / (std::f32::consts::PI * std::f32::consts::PI));
    }
    v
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
    vec![
        (1.0, 1.0),
        (3.0, 1.0),
        (5.0, 1.0),
        (7.0, 1.0),
        (9.0, 1.0),
    ]
}

fn warm_additive_partials() -> Vec<(f32, f32)> {
    vec![(1.0, 1.0), (2.0, 0.5), (3.0, 0.25)]
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn default_set_has_eight_tables() {
        let r = WavetableRegistry::default_set();
        assert_eq!(r.len(), 8);
        for id in 0..8 {
            assert!(r.get(id).is_some(), "missing table {id}");
            assert_eq!(r.get(id).unwrap().len(), TABLE_LEN);
        }
    }

    #[test]
    fn sine_table_peaks_at_one() {
        let r = WavetableRegistry::default_set();
        let t = r.get(0).unwrap();
        let peak = t.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        assert!((peak - 1.0).abs() < 1e-4);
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
        patch.wavetable_id = 0; // pure sine
        patch.amp_env.attack = 0.001;
        patch.amp_env.decay = 0.0;
        patch.amp_env.sustain = 1.0;
        patch.amp_env.release = 0.1;
        patch.filt_env_amount = 0.0;
        patch.cutoff_hz = 18_000.0;
        patch.key_track = 0.0;
        patch.gain = 1.0;
        v.note_on(69, 100, &patch, &reg); // A4 = 440 Hz
        // Warm-up to clear attack.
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
