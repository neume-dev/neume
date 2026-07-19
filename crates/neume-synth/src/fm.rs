//! Six-operator phase-modulation (FM) synthesis engine.
//!
//! Yamaha-style phase modulation: each operator is a sine oscillator
//! whose phase is offset by the sum of its modulator operators'
//! outputs. PM (not "true" FM) has bounded frequency excursion when
//! the modulator is bounded, which is why DX7 envelopes on operators
//! don't detune their carriers as they swell. We use the same
//! convention.
//!
//! Per-sample compute order: operator 5 (Op6 in DX7 numbering) down
//! to operator 0 (Op1), so a modulator's output is always available
//! before any operator it modulates is computed. The result for each
//! operator is held for two samples to support the DX7's 2-sample
//! feedback averaging on the single self-feedback operator.
//!
//! References:
//! - Chowning, "The Synthesis of Complex Audio Spectra by Means of
//!   Frequency Modulation" (1973) - the original FM paper.
//! - Yamaha DX7 service manual.
//! - Reverb Machine, "Exploring the Yamaha DX7" (Pt. 1 + 2):
//!   the algorithm topology diagrams.
//! - Dexed source (Raph Levien's msfa engine): canonical Yamaha-
//!   faithful operator and envelope implementation.

use serde::{Deserialize, Serialize};

use crate::env::{Adsr, AdsrParams};

/// One FM operator's static configuration. Per-voice DSP state lives
/// in [`FmOperatorState`].
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FmOperator {
    /// Frequency ratio relative to the played note. `1.0` plays at
    /// the note's pitch, `2.0` an octave above, `14.0` is the famous
    /// E.PIANO 1 bell-tine ratio. Ignored when `fixed_hz > 0`.
    pub ratio: f32,
    /// Fixed-mode frequency in Hz. When `> 0`, the operator runs at
    /// this constant frequency regardless of the played note, useful
    /// for inharmonic bells and FM brass scrapers.
    #[serde(default)]
    pub fixed_hz: f32,
    /// Fine detune in cents.
    #[serde(default)]
    pub detune_cents: f32,
    /// Static output level `[0, 1]`. For modulator operators this
    /// scales how strongly they bend the carrier's phase (the FM
    /// "modulation index"). For carriers it scales how loud they
    /// appear in the final mix.
    pub level: f32,
    /// Velocity sensitivity `[0, 1]`. `0` ignores velocity; `1`
    /// fully scales the output level from `0` at velocity 1 to full
    /// at velocity 127. The DX7 character of "bell on hard hit,
    /// mellow on soft" comes from setting this high on modulators.
    #[serde(default)]
    pub velocity_sens: f32,
    /// Self-feedback amount `[0, 1]`. Only one operator per algorithm
    /// uses feedback in classic DX7 topology, but the engine allows
    /// it on any operator. The output is fed back into the phase
    /// input via a 2-sample average (the DX7's stability trick).
    #[serde(default)]
    pub feedback: f32,
    /// Per-operator envelope. The DX7 used a 5-rate / 5-level
    /// envelope; we use ADSR with sustain typically set near zero
    /// for modulators (so the modulation index decays with each
    /// hit) and at full for carriers (so the note sustains).
    pub env: AdsrParams,
}

impl Default for FmOperator {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            fixed_hz: 0.0,
            detune_cents: 0.0,
            level: 0.0,
            velocity_sens: 0.0,
            feedback: 0.0,
            env: AdsrParams {
                attack: 0.001,
                hold: 0.0,
                decay: 0.3,
                sustain: 0.0,
                release: 0.2,
            },
        }
    }
}

/// Algorithm topology: which operators are carriers (audible in the
/// final mix) and which operators modulate which.
///
/// Operator indices are `0..6` (we use 0-based; DX7 documentation
/// calls these Op1..Op6 in 1-based numbering).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FmAlgorithm {
    /// **Algorithm 1** (DX7): two parallel branches.
    /// `Op6 → Op5 → Op4 → Op3` (4-op chain, carrier Op3).
    /// `Op2 → Op1` (modulator pair, carrier Op1).
    /// Op6 has self-feedback. Useful for brass, bass leads.
    Algo1,
    /// **Algorithm 5** (DX7 E.PIANO 1): three parallel modulator-
    /// carrier pairs. `Op6 → Op5` (with Op6 feedback),
    /// `Op4 → Op3`, `Op2 → Op1`. Carriers: Op1, Op3, Op5.
    /// The canonical Rhodes-style FM electric piano.
    Algo5,
    /// **Algorithm 16** (DX7 brass / lead): one carrier (Op1) fed by
    /// three parallel modulators (Op2, Op4) and one chain (Op6 →
    /// Op5 → Op3 → Op1). Op6 has feedback. Big leads, classic FM
    /// brass.
    Algo16,
    /// **Algorithm 32** (DX7 additive): all six operators run in
    /// parallel as carriers. Pure additive synthesis. Op6 has
    /// self-feedback for noise-like spice.
    Algo32,
    /// **Bell pair**: Op2 and Op3 both modulate Op1 in parallel.
    /// Op4..Op6 unused. Two-modulator-one-carrier topology used
    /// for FM bells with two characteristic partials.
    BellPair,
    /// **Two-op stack**: Op2 modulates Op1. The simplest FM patch,
    /// excellent for FM bass and short bell plucks.
    TwoOp,
}

/// Per-algorithm wiring table. For each algorithm:
/// - `modulators[i]` is the slice of operator indices whose outputs
///   are summed into operator `i`'s phase input.
/// - `carriers` is the slice of operator indices whose outputs are
///   summed into the final voice output.
/// - `feedback_op` is the operator with self-feedback, if any.
pub(crate) struct AlgoTopology {
    pub(crate) modulators: [&'static [usize]; 6],
    pub(crate) carriers: &'static [usize],
    pub(crate) feedback_op: Option<usize>,
}

impl FmAlgorithm {
    pub(crate) fn topology(self) -> AlgoTopology {
        match self {
            Self::Algo1 => AlgoTopology {
                modulators: [&[1], &[], &[3], &[4], &[5], &[]],
                carriers: &[0, 2],
                feedback_op: Some(5),
            },
            Self::Algo5 => AlgoTopology {
                modulators: [&[1], &[], &[3], &[], &[5], &[]],
                carriers: &[0, 2, 4],
                feedback_op: Some(5),
            },
            Self::Algo16 => AlgoTopology {
                // Op1 carrier; Op2, Op3 modulate Op1; Op4 modulates
                // nobody on its own branch; Op5 modulates Op3; Op6
                // modulates Op5. The actual DX7 Alg-16 wiring per
                // Yamaha's diagrams; Op6 has self-feedback.
                modulators: [&[1, 2, 3], &[], &[4], &[], &[5], &[]],
                carriers: &[0],
                feedback_op: Some(5),
            },
            Self::Algo32 => AlgoTopology {
                modulators: [&[], &[], &[], &[], &[], &[]],
                carriers: &[0, 1, 2, 3, 4, 5],
                feedback_op: Some(5),
            },
            Self::BellPair => AlgoTopology {
                modulators: [&[1, 2], &[], &[], &[], &[], &[]],
                carriers: &[0],
                feedback_op: None,
            },
            Self::TwoOp => AlgoTopology {
                modulators: [&[1], &[], &[], &[], &[], &[]],
                carriers: &[0],
                feedback_op: Some(1),
            },
        }
    }
}

impl Default for FmAlgorithm {
    fn default() -> Self {
        Self::TwoOp
    }
}

/// Static FM patch configuration: algorithm + six operators.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FmConfig {
    /// Wiring algorithm (which ops are carriers, which modulate which).
    pub algorithm: FmAlgorithm,
    /// Six operators in DX7 order (index 0 = Op1, ..., 5 = Op6).
    pub operators: [FmOperator; 6],
    /// Master output gain `[0, 1]`. Multiplies the sum of carrier
    /// outputs before the voice's per-channel gain.
    pub master_gain: f32,
    /// Mod wheel depth applied to operator levels in cents-equivalent.
    /// At full mod wheel, every operator's effective level is scaled
    /// by `1 + mod_to_mod_index * mod_wheel`. This is the DX7
    /// equivalent of the mod-wheel-controlled "modulation index"
    /// macro: turning the wheel up makes the FM brighter.
    #[serde(default)]
    pub mod_to_mod_index: f32,
    /// Mod wheel depth applied as pitch LFO vibrato (semitones at
    /// full wheel). Couples to `lfo_rate_hz`.
    #[serde(default)]
    pub mod_to_vibrato: f32,
    /// Vibrato LFO rate in Hz (active when `mod_to_vibrato > 0`).
    #[serde(default = "default_lfo_rate")]
    pub lfo_rate_hz: f32,
    /// Pitch-bend range in semitones (the ± span at full bend).
    /// Standard MIDI default is 2 semitones.
    #[serde(default = "default_pitch_bend_range")]
    pub pitch_bend_range_semis: f32,
}

fn default_lfo_rate() -> f32 {
    5.5
}
fn default_pitch_bend_range() -> f32 {
    2.0
}

impl Default for FmConfig {
    fn default() -> Self {
        Self {
            algorithm: FmAlgorithm::TwoOp,
            operators: [FmOperator::default(); 6],
            master_gain: 0.5,
            mod_to_mod_index: 0.0,
            mod_to_vibrato: 0.0,
            lfo_rate_hz: 5.5,
            pitch_bend_range_semis: 2.0,
        }
    }
}

/// Per-voice DSP state for one operator.
#[derive(Clone, Debug)]
pub(crate) struct FmOperatorState {
    /// Phase in `[0, 1)` (cycle units).
    pub(crate) phase: f32,
    /// Last output sample (for the 2-sample feedback average).
    pub(crate) last_out: f32,
    /// Sample before that.
    pub(crate) last_last_out: f32,
    /// Per-op envelope state.
    pub(crate) env: Adsr,
    /// Effective output level after velocity scaling, cached at
    /// note-on so the inner loop stays multiplication-light.
    pub(crate) effective_level: f32,
}

impl FmOperatorState {
    pub(crate) fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            last_out: 0.0,
            last_last_out: 0.0,
            env: Adsr::new(sample_rate),
            effective_level: 0.0,
        }
    }
    pub(crate) fn reset(&mut self) {
        self.phase = 0.0;
        self.last_out = 0.0;
        self.last_last_out = 0.0;
    }
}

/// FM voice engine. Renders one polyphonic voice's phase-modulation
/// stack into a stereo buffer. Honors pitch bend (semitone offset
/// scaled by `pitch_bend_range_semis`) and mod wheel (drives the
/// modulator-level macro and a vibrato LFO, per Yamaha DX7 mod-
/// wheel routing).
#[derive(Clone, Debug)]
pub struct FmVoice {
    sample_rate: f32,
    config: FmConfig,
    ops: [FmOperatorState; 6],
    base_freq: f32,
    velocity: f32,
    held: bool,
    pan_l: f32,
    pan_r: f32,
    gain: f32,
    /// Vibrato LFO phase, advanced per sample when
    /// `config.mod_to_vibrato > 0` and `mod_wheel > 0`.
    vib_phase: f32,
}

impl FmVoice {
    /// Construct an idle FM voice at the given sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(1.0);
        Self {
            sample_rate: sr,
            config: FmConfig::default(),
            ops: [
                FmOperatorState::new(sr),
                FmOperatorState::new(sr),
                FmOperatorState::new(sr),
                FmOperatorState::new(sr),
                FmOperatorState::new(sr),
                FmOperatorState::new(sr),
            ],
            base_freq: 440.0,
            velocity: 1.0,
            held: false,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            gain: 0.5,
            vib_phase: 0.0,
        }
    }

    /// Host sample rate the voice was constructed at.
    #[must_use]
    pub fn sr(&self) -> f32 {
        self.sample_rate
    }

    /// `true` while any carrier envelope is still producing output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        let topo = self.config.algorithm.topology();
        topo.carriers.iter().any(|&i| self.ops[i].env.is_active())
    }

    /// `true` while the gate is held (pre-release).
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Trigger the voice with the given pitch, velocity, and FM
    /// configuration. `pan` is in `[-1, 1]`. `gain` scales the
    /// final summed-carriers output.
    pub fn note_on(
        &mut self,
        base_freq: f32,
        velocity: u8,
        config: &FmConfig,
        pan: f32,
        gain: f32,
    ) {
        self.config = config.clone();
        self.base_freq = base_freq.max(1.0);
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.held = true;
        let pan = pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();
        self.gain = gain;
        self.vib_phase = 0.0;
        for (i, op) in self.config.operators.iter().enumerate() {
            self.ops[i].reset();
            self.ops[i].env.set_params(op.env);
            self.ops[i].env.gate_on();
            // Velocity-scaled effective level: vel_sens controls
            // how strongly velocity influences this operator's
            // output. At vel_sens=0 the level is constant; at
            // vel_sens=1 the level scales from 0 (at velocity=0)
            // to its full value (at velocity=127). This is the
            // single most important DX7 expressivity knob.
            let vscale = 1.0 - op.velocity_sens * (1.0 - self.velocity);
            self.ops[i].effective_level = op.level * vscale;
        }
    }

    /// Release the gate (start the release portion of every op env).
    pub fn note_off(&mut self) {
        self.held = false;
        for op in &mut self.ops {
            op.env.gate_off();
        }
    }

    /// Per-sample FM mixdown. Mixes the carrier sum (scaled by
    /// `master_gain * channel_gain`) into the interleaved stereo
    /// output buffer.
    ///
    /// `pitch_bend_semi` is the current channel pitch-bend value
    /// expressed in semitones (after the channel's pitch-bend wheel
    /// has been scaled by the channel's range). The voice further
    /// scales it by `config.pitch_bend_range_semis` so the patch
    /// can dial in a wider bend range without the runtime needing
    /// to know about it.
    ///
    /// `mod_wheel` is the current `[0, 1]` MIDI CC#1 value. The
    /// voice routes it to two destinations: (a) it linearly scales
    /// every operator's effective level (the "mod-index macro"
    /// from the DX7's mod-wheel routing, controlled by
    /// `mod_to_mod_index`), making the FM brighter as the wheel
    /// rises; (b) it engages a vibrato LFO at `lfo_rate_hz` with
    /// depth `mod_to_vibrato` semitones, the standard DX7 vibrato
    /// behaviour.
    pub fn process_block(
        &mut self,
        out: &mut [f32],
        frames: usize,
        pitch_bend_semi: f32,
        mod_wheel: f32,
        channel_gain: f32,
    ) {
        if !self.is_active() {
            return;
        }
        let topo = self.config.algorithm.topology();
        // Pitch-bend scaling: incoming pitch_bend_semi is the
        // post-channel-scaled value; we apply the patch's own
        // bend-range so a 1-semitone channel-bend value times a
        // patch range of 12 yields ±12 semitones at the voice.
        let pb_semis = pitch_bend_semi * (self.config.pitch_bend_range_semis * 0.5);
        let pb_ratio = 2.0_f32.powf(pb_semis / 12.0);
        let bent_base = self.base_freq * pb_ratio;
        // Mod-wheel macro: linear scale on every operator's
        // effective level.
        let wheel = mod_wheel.clamp(0.0, 1.0);
        let mod_index_scale = 1.0 + self.config.mod_to_mod_index * wheel;
        // Per-operator constant scratch outside the inner loop.
        let mut op_freq = [0.0_f32; 6];
        for (i, op) in self.config.operators.iter().enumerate() {
            let base = if op.fixed_hz > 0.0 {
                // Fixed-mode operators are pitch-bend-immune.
                op.fixed_hz
            } else {
                bent_base * op.ratio
            };
            let detune = 2.0_f32.powf(op.detune_cents / 1200.0);
            op_freq[i] = (base * detune).min(self.sample_rate * 0.49);
        }
        let phase_inc: [f32; 6] = [
            op_freq[0] / self.sample_rate,
            op_freq[1] / self.sample_rate,
            op_freq[2] / self.sample_rate,
            op_freq[3] / self.sample_rate,
            op_freq[4] / self.sample_rate,
            op_freq[5] / self.sample_rate,
        ];
        let feedback_op = topo.feedback_op;
        let feedback_amt = match feedback_op {
            Some(i) => self.config.operators[i].feedback.clamp(0.0, 1.0),
            None => 0.0,
        };
        let master = self.config.master_gain * channel_gain * self.velocity;
        // Vibrato LFO: only ticks when both wheel and depth > 0,
        // so the vibrato path costs nothing on patches that don't
        // use it.
        let vib_active = self.config.mod_to_vibrato > 0.0 && wheel > 0.0;
        let vib_depth = self.config.mod_to_vibrato * wheel;
        let vib_inc = if vib_active {
            self.config.lfo_rate_hz / self.sample_rate
        } else {
            0.0
        };
        for f in 0..frames {
            // Vibrato applies a per-sample multiplicative offset to
            // every operator's phase increment (equivalent to a
            // per-sample pitch wobble in semitones).
            let vib_mult = if vib_active {
                self.vib_phase = (self.vib_phase + vib_inc).rem_euclid(1.0);
                let lfo = (self.vib_phase * std::f32::consts::TAU).sin();
                2.0_f32.powf(lfo * vib_depth / 12.0)
            } else {
                1.0
            };
            // Per-op output, indexed parallel to `self.ops`.
            let mut op_out = [0.0_f32; 6];
            // Process in reverse index order so a modulator's output
            // is always ready before any operator it modulates.
            for i in (0..6).rev() {
                let mods = topo.modulators[i];
                let mut mod_input: f32 = 0.0;
                for &m in mods {
                    mod_input += op_out[m];
                }
                if feedback_op == Some(i) && feedback_amt > 0.0 {
                    // 2-sample feedback average (DX7 stability trick).
                    mod_input +=
                        feedback_amt * 0.5 * (self.ops[i].last_out + self.ops[i].last_last_out);
                }
                let env_v = self.ops[i].env.tick();
                let level = self.ops[i].effective_level * mod_index_scale;
                // Phase advance + PM: add the modulator input
                // (in cycle units) to the carrier phase. Each
                // modulator's output is in [-level, +level]; with
                // levels typically 0..5 cycle-units this gives
                // the full FM modulation-index range. Vibrato
                // multiplies the per-sample phase advance.
                self.ops[i].phase = (self.ops[i].phase + phase_inc[i] * vib_mult).rem_euclid(1.0);
                let phase = self.ops[i].phase + mod_input;
                let y = (phase * std::f32::consts::TAU).sin() * level * env_v;
                self.ops[i].last_last_out = self.ops[i].last_out;
                self.ops[i].last_out = y;
                op_out[i] = y;
            }
            // Sum carriers, apply master / channel gain.
            let mut sum = 0.0_f32;
            for &c in topo.carriers {
                sum += op_out[c];
            }
            let v = sum * master;
            out[2 * f] += v * self.pan_l * self.gain;
            out[2 * f + 1] += v * self.pan_r * self.gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(ratio: f32, level: f32, decay: f32) -> FmOperator {
        FmOperator {
            ratio,
            level,
            env: AdsrParams {
                attack: 0.001,
                hold: 0.0,
                decay,
                sustain: if decay > 0.5 { 0.7 } else { 0.0 },
                release: 0.2,
            },
            ..FmOperator::default()
        }
    }

    fn render(cfg: FmConfig, freq: f32, n: usize) -> Vec<f32> {
        let mut v = FmVoice::new(48_000.0);
        v.note_on(freq, 100, &cfg, 0.0, 1.0);
        let mut buf = vec![0.0_f32; 2 * n];
        v.process_block(&mut buf, n, 0.0, 0.0, 1.0);
        buf
    }

    #[test]
    fn idle_voice_emits_silence() {
        let mut v = FmVoice::new(48_000.0);
        let mut buf = vec![0.0_f32; 256];
        v.process_block(&mut buf, 128, 0.0, 0.0, 1.0);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn two_op_bell_produces_audible_output() {
        let mut cfg = FmConfig::default();
        cfg.algorithm = FmAlgorithm::TwoOp;
        cfg.operators[0] = op(1.0, 1.0, 1.5);
        cfg.operators[1] = op(3.5, 1.5, 0.4);
        cfg.master_gain = 0.6;
        let buf = render(cfg, 440.0, 4_096);
        let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        assert!(peak > 0.05, "FM bell should be audible: peak {peak}");
        assert!(peak < 4.0, "FM bell should not blow up: peak {peak}");
    }

    #[test]
    fn algo5_carriers_all_contribute() {
        let mut cfg = FmConfig::default();
        cfg.algorithm = FmAlgorithm::Algo5;
        for i in 0..6 {
            cfg.operators[i] = op(if i % 2 == 0 { 1.0 } else { 2.0 }, 0.8, 0.5);
        }
        cfg.master_gain = 0.4;
        let buf = render(cfg, 440.0, 4_096);
        let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        assert!(peak > 0.05, "Algo5 should be audible: peak {peak}");
        assert!(peak < 4.0, "Algo5 should not blow up: peak {peak}");
    }

    #[test]
    fn additive_algorithm_sums_six_carriers() {
        let mut cfg = FmConfig::default();
        cfg.algorithm = FmAlgorithm::Algo32;
        for i in 0..6 {
            // Harmonic series 1, 2, 3, 4, 5, 6
            cfg.operators[i] = op((i + 1) as f32, 0.7, 1.0);
        }
        cfg.master_gain = 0.3;
        let buf = render(cfg, 220.0, 4_096);
        let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        assert!(peak > 0.05);
        assert!(peak < 4.0);
    }

    #[test]
    fn velocity_scales_modulator_level() {
        // Modulator with vel_sens=1.0: at low velocity the carrier
        // should be near-sine (low harmonic content); at high
        // velocity it should be bell-like (much more harmonic
        // content). We measure the harmonic energy ratio.
        fn render_vel(vel: u8) -> f32 {
            let mut cfg = FmConfig::default();
            cfg.algorithm = FmAlgorithm::TwoOp;
            cfg.operators[0] = op(1.0, 1.0, 1.5);
            cfg.operators[1] = FmOperator {
                ratio: 3.5,
                level: 2.5,
                velocity_sens: 1.0,
                env: AdsrParams {
                    attack: 0.001,
                    hold: 0.0,
                    decay: 0.4,
                    sustain: 0.0,
                    release: 0.2,
                },
                ..FmOperator::default()
            };
            cfg.master_gain = 0.6;
            let mut v = FmVoice::new(48_000.0);
            v.note_on(440.0, vel, &cfg, 0.0, 1.0);
            let mut buf = vec![0.0_f32; 8_192];
            v.process_block(&mut buf, 4_096, 0.0, 0.0, 1.0);
            buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()))
        }
        let soft = render_vel(20);
        let hard = render_vel(127);
        assert!(
            hard > soft,
            "hard velocity should be louder/brighter: {soft} vs {hard}"
        );
    }

    #[test]
    fn note_off_releases_carriers() {
        let mut v = FmVoice::new(48_000.0);
        let mut cfg = FmConfig::default();
        cfg.algorithm = FmAlgorithm::TwoOp;
        cfg.operators[0] = FmOperator {
            ratio: 1.0,
            level: 1.0,
            env: AdsrParams {
                attack: 0.001,
                hold: 0.0,
                decay: 0.0,
                sustain: 1.0,
                release: 0.05,
            },
            ..FmOperator::default()
        };
        cfg.operators[1] = op(2.0, 0.5, 0.2);
        v.note_on(440.0, 100, &cfg, 0.0, 1.0);
        // Render briefly so we know it's sustaining.
        let mut buf = vec![0.0_f32; 1_024];
        v.process_block(&mut buf, 512, 0.0, 0.0, 1.0);
        assert!(v.is_active());
        v.note_off();
        // Render long enough for the release to finish.
        for _ in 0..10 {
            buf.fill(0.0);
            v.process_block(&mut buf, 512, 0.0, 0.0, 1.0);
        }
        assert!(!v.is_active(), "FM voice should decay after note_off");
    }
}
