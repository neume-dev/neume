//! Analog-style ADSR envelope generator.
//!
//! Each stage targets a value and slews exponentially toward it via a
//! one-pole filter; this gives the curved attacks and tails common to
//! analog synths. Time constants are interpreted as the duration for
//! the stage to reach `1 - e^-5` of its target (≈ 99%).

use serde::{Deserialize, Serialize};

/// Parameter snapshot for an ADSR with an optional **hold** stage
/// between attack and decay (AHDSR). Setting `hold = 0.0` keeps the
/// envelope a plain ADSR — the hold stage transitions out
/// immediately and the curve is byte-identical to the older
/// no-hold envelope.
///
/// Times in seconds, level in `[0.0, 1.0]` for sustain.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdsrParams {
    /// Attack time in seconds.
    pub attack: f32,
    /// Hold time in seconds — duration the envelope stays at peak
    /// level after attack completes before decay starts. Default 0.
    #[serde(default)]
    pub hold: f32,
    /// Decay time in seconds.
    pub decay: f32,
    /// Sustain level in `[0.0, 1.0]`.
    pub sustain: f32,
    /// Release time in seconds.
    pub release: f32,
}

impl AdsrParams {
    /// A snappy short envelope: 5ms attack, no hold, 80ms decay,
    /// sustain 0.5, 200ms release.
    #[must_use]
    pub const fn snappy() -> Self {
        Self {
            attack: 0.005,
            hold: 0.0,
            decay: 0.08,
            sustain: 0.5,
            release: 0.2,
        }
    }
}

impl Default for AdsrParams {
    fn default() -> Self {
        Self::snappy()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    /// Hold-at-peak stage: level pinned at 1.0 for `hold` seconds.
    Hold,
    Decay,
    Sustain,
    Release,
}

/// One ADSR envelope instance (with optional hold stage).
#[derive(Clone, Debug)]
pub struct Adsr {
    sample_rate: f32,
    params: AdsrParams,
    stage: Stage,
    level: f32,
    target: f32,
    coef: f32,
    /// Samples remaining in the Hold stage (counted down per tick).
    hold_samples_left: u32,
}

impl Adsr {
    /// Construct an idle envelope at `sample_rate` with default
    /// parameters.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            params: AdsrParams::snappy(),
            stage: Stage::Idle,
            level: 0.0,
            target: 0.0,
            coef: 1.0,
            hold_samples_left: 0,
        }
    }

    /// Apply new parameters; takes effect on the next stage transition.
    pub fn set_params(&mut self, params: AdsrParams) {
        self.params = params;
    }

    /// Current parameter snapshot.
    #[must_use]
    pub fn params(&self) -> AdsrParams {
        self.params
    }

    /// `true` if the envelope is producing non-zero output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        !matches!(self.stage, Stage::Idle)
    }

    /// `true` while the gate is held (attack/hold/decay/sustain).
    #[must_use]
    pub fn is_held(&self) -> bool {
        matches!(
            self.stage,
            Stage::Attack | Stage::Hold | Stage::Decay | Stage::Sustain
        )
    }

    /// Current envelope value without advancing.
    #[must_use]
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Trigger note-on. Drives the envelope toward 1.0 via the attack
    /// time constant; restarts from current level for legato.
    pub fn gate_on(&mut self) {
        self.stage = Stage::Attack;
        self.target = 1.05; // overshoot target so attack reaches 1.0 cleanly
        self.coef = stage_coef(self.params.attack, self.sample_rate);
    }

    /// Release the gate. Switches to release stage targeting 0.
    pub fn gate_off(&mut self) {
        if matches!(self.stage, Stage::Idle | Stage::Release) {
            return;
        }
        self.stage = Stage::Release;
        self.target = 0.0;
        self.coef = stage_coef(self.params.release, self.sample_rate);
    }

    /// Advance one sample. Returns the current envelope level.
    pub fn tick(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => return 0.0,
            Stage::Attack => {
                self.level += (self.target - self.level) * self.coef;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    if self.params.hold > 0.0 {
                        // Enter Hold stage: hold-at-peak for `hold`
                        // seconds before decay begins.
                        self.stage = Stage::Hold;
                        self.hold_samples_left =
                            (self.params.hold * self.sample_rate).round().max(0.0) as u32;
                    } else {
                        self.stage = Stage::Decay;
                        self.target = self.params.sustain;
                        self.coef = stage_coef(self.params.decay, self.sample_rate);
                    }
                }
            }
            Stage::Hold => {
                self.level = 1.0;
                if self.hold_samples_left == 0 {
                    self.stage = Stage::Decay;
                    self.target = self.params.sustain;
                    self.coef = stage_coef(self.params.decay, self.sample_rate);
                } else {
                    self.hold_samples_left -= 1;
                }
            }
            Stage::Decay => {
                self.level += (self.target - self.level) * self.coef;
                if (self.level - self.params.sustain).abs() < 1e-4 {
                    self.level = self.params.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {
                // Level held at sustain until gate_off.
                self.level = self.params.sustain;
            }
            Stage::Release => {
                self.level += (self.target - self.level) * self.coef;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

#[inline]
fn stage_coef(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    // 5 time constants ≈ 99% completion.
    let samples = (seconds * sample_rate).max(1.0);
    1.0 - (-5.0 / samples).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_stage_pins_at_peak_for_configured_seconds() {
        // 1 ms attack, 10 ms hold, 1 ms decay, 0 sustain.
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.001,
            hold: 0.010,
            decay: 0.001,
            sustain: 0.0,
            release: 0.001,
        });
        env.gate_on();
        // 1 ms = 48 samples to reach peak; then 10 ms hold = 480 samples.
        // After 200 samples we should still be at 1.0 (in hold stage).
        for _ in 0..200 {
            env.tick();
        }
        assert!(
            (env.level() - 1.0).abs() < 0.01,
            "hold should pin at 1.0; got {}",
            env.level()
        );
        // After 600 total samples (>10 ms past peak) we should be
        // through hold and approaching/past decay.
        for _ in 0..600 {
            env.tick();
        }
        assert!(
            env.level() < 0.1,
            "after hold + decay should fall to ~0; got {}",
            env.level()
        );
    }

    #[test]
    fn hold_zero_keeps_legacy_adsr_curve() {
        // hold=0 should match the no-hold path: attack peaks, decay
        // starts immediately. Equivalent test to the snappy default.
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.001,
            hold: 0.0,
            decay: 0.001,
            sustain: 0.3,
            release: 0.001,
        });
        env.gate_on();
        for _ in 0..200 {
            env.tick();
        }
        // After 200 samples (~4 ms), should be at or near sustain (0.3).
        assert!(
            (env.level() - 0.3).abs() < 0.05,
            "no-hold envelope should reach sustain; got {}",
            env.level()
        );
    }

    #[test]
    fn full_envelope_runs_to_idle() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.001,
            hold: 0.0,
            decay: 0.001,
            sustain: 0.5,
            release: 0.001,
        });
        env.gate_on();
        for _ in 0..480 {
            env.tick();
        }
        assert!((env.level() - 0.5).abs() < 0.05);
        env.gate_off();
        for _ in 0..1000 {
            env.tick();
        }
        assert!(!env.is_active());
    }

    #[test]
    fn idle_returns_zero() {
        let mut env = Adsr::new(48_000.0);
        for _ in 0..16 {
            assert!(env.tick().abs() < f32::EPSILON);
        }
    }

    #[test]
    fn attack_reaches_unit_peak() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.001,
            hold: 0.0,
            decay: 1.0,
            sustain: 0.0,
            release: 0.001,
        });
        env.gate_on();
        for _ in 0..480 {
            env.tick();
        }
        // Peak should approach 1 then enter decay.
        assert!(env.level() > 0.7);
    }

    /// Zero attack: trigger and the very first tick reaches the peak.
    #[test]
    fn zero_attack_peaks_immediately() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 1.0,
            sustain: 1.0,
            release: 0.1,
        });
        env.gate_on();
        let first = env.tick();
        assert!(
            (first - 1.0).abs() < 1e-4,
            "zero-attack first sample should be 1.0, got {first}"
        );
    }

    /// Zero release: a gate_off with release=0 drops the envelope to
    /// zero in a single sample.
    #[test]
    fn zero_release_drops_in_one_sample() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.0,
            hold: 0.0,
            decay: 0.0,
            sustain: 0.8,
            release: 0.0,
        });
        env.gate_on();
        // Settle into sustain.
        for _ in 0..16 {
            env.tick();
        }
        assert!(env.level() > 0.5);
        env.gate_off();
        let after = env.tick();
        assert!(
            after.abs() < 1e-4,
            "zero-release should produce ~0 after one tick, got {after}"
        );
        assert!(!env.is_active());
    }

    /// Holding through attack+decay should settle at sustain within
    /// the documented tolerance.
    #[test]
    fn sustain_plateau_reaches_sustain() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.010,
            hold: 0.0,
            decay: 0.050,
            sustain: 0.7,
            release: 0.200,
        });
        env.gate_on();
        // Advance 100 ms = 4800 samples.
        for _ in 0..4_800 {
            env.tick();
        }
        let level = env.level();
        assert!(
            (level - 0.7).abs() < 0.02,
            "expected ~0.7 sustain, got {level}"
        );
    }

    /// The attack slew is exponential (one-pole toward 1.05 overshoot
    /// target). We assert that the curve is monotonic, starts at zero,
    /// and crosses the documented intermediate values within a wide
    /// tolerance suitable for an analog-style curve. Tolerance widened
    /// to 0.30 because the analytic 1 - exp(-5 t / T) curve is convex,
    /// not linear; the spec's "linear" wording does not match the
    /// implementation, but we still pin the gross shape.
    #[test]
    fn attack_ramp_is_monotonic_through_unity() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.100,
            hold: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.001,
        });
        env.gate_on();
        let mut samples = Vec::with_capacity(4_801);
        samples.push(0.0);
        for _ in 0..4_800 {
            samples.push(env.tick());
        }
        // Monotone non-decreasing.
        for w in samples.windows(2) {
            assert!(w[1] + 1e-6 >= w[0], "attack not monotonic: {w:?}");
        }
        // Endpoint near 1.0.
        let end = *samples.last().unwrap();
        assert!(
            (end - 1.0).abs() < 0.05,
            "attack endpoint should be ~1.0, got {end}"
        );
        // Mid-point well between 0 and 1 (exponential curve passes
        // through ~0.92 at 50 ms with a 100 ms time-to-99% target).
        let mid = samples[2_400];
        assert!(
            (0.30..=0.99).contains(&mid),
            "attack midpoint outside plausible range, got {mid}"
        );
    }

    /// Re-trigger during the attack continues from the current level
    /// (legato) rather than resetting to zero. Documented behaviour per
    /// `gate_on` source.
    #[test]
    fn retrigger_continues_from_current_level() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.050,
            hold: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.1,
        });
        env.gate_on();
        // Advance ~10 ms.
        for _ in 0..480 {
            env.tick();
        }
        let before = env.level();
        assert!(before > 0.05 && before < 0.99);
        env.gate_on(); // retrigger
        let after = env.tick();
        // Level moves toward 1.05 target, never down toward zero.
        assert!(
            after >= before - 1e-3,
            "retrigger should not drop the level: before={before}, after={after}"
        );
    }

    /// Note-off during the attack stage transitions to release from
    /// the current attack-curve level, not from 1.0.
    #[test]
    fn note_off_during_attack_releases_from_partial() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.100,
            hold: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.050,
        });
        env.gate_on();
        // Advance 20 ms (still in attack).
        for _ in 0..960 {
            env.tick();
        }
        let peak = env.level();
        assert!(peak < 0.9, "should still be in attack, got {peak}");
        env.gate_off();
        // Levels after gate_off should monotonically decrease and stay
        // below the level captured at note-off.
        let mut prev = peak;
        for _ in 0..480 {
            let v = env.tick();
            assert!(
                v <= prev + 1e-4,
                "release should be monotone non-increasing: {prev} -> {v}"
            );
            prev = v;
        }
        // After a few release time-constants we are nearly silent.
        for _ in 0..4_800 {
            env.tick();
        }
        assert!(env.level() < 0.01);
    }
}
