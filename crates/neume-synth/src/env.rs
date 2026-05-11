//! Analog-style ADSR envelope generator.
//!
//! Each stage targets a value and slews exponentially toward it via a
//! one-pole filter; this gives the curved attacks and tails common to
//! analog synths. Time constants are interpreted as the duration for
//! the stage to reach `1 - e^-5` of its target (≈ 99%).

use serde::{Deserialize, Serialize};

/// Parameter snapshot for an ADSR. Seconds for time stages, level
/// in `[0.0, 1.0]` for sustain.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdsrParams {
    /// Attack time in seconds.
    pub attack: f32,
    /// Decay time in seconds.
    pub decay: f32,
    /// Sustain level in `[0.0, 1.0]`.
    pub sustain: f32,
    /// Release time in seconds.
    pub release: f32,
}

impl AdsrParams {
    /// A snappy short envelope: 5ms / 80ms / 0.5 / 200ms.
    #[must_use]
    pub const fn snappy() -> Self {
        Self {
            attack: 0.005,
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
    Decay,
    Sustain,
    Release,
}

/// One ADSR envelope instance.
#[derive(Clone, Debug)]
pub struct Adsr {
    sample_rate: f32,
    params: AdsrParams,
    stage: Stage,
    level: f32,
    target: f32,
    coef: f32,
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

    /// `true` while the gate is held (attack/decay/sustain).
    #[must_use]
    pub fn is_held(&self) -> bool {
        matches!(self.stage, Stage::Attack | Stage::Decay | Stage::Sustain)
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
                    self.stage = Stage::Decay;
                    self.target = self.params.sustain;
                    self.coef = stage_coef(self.params.decay, self.sample_rate);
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
    fn full_envelope_runs_to_idle() {
        let mut env = Adsr::new(48_000.0);
        env.set_params(AdsrParams {
            attack: 0.001,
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
}
