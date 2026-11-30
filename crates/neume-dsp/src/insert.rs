//! Parameterized built-in insert effects shared by the compiler and audio host.

use crate::automate::Automatable;
use crate::{
    CompressorParams, DelayParams, EqEightParams, LimiterParams, ReverbParams, SaturatorParams,
};
use serde::{Deserialize, Serialize};

/// Sample rate used to instantiate a DSP effect purely to read back
/// its parameter struct in [`effect_kind_from_dsl`]. The stored
/// parameters are sample-rate independent (times in seconds, gains in
/// dB, frequencies in Hz), so any positive rate reads back the same
/// values; the live chain reinstantiates each effect at the real
/// device rate through [`EffectChain::from_slots`].
const CONVERT_SAMPLE_RATE: f32 = 48_000.0;

/// Failure modes for [`effect_kind_from_dsl`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum EffectBuildError {
    /// The effect kind tag is not one of the six insert-effect kinds.
    /// Send-return-only kinds (`bit_crush`, `coarse_pitch`, `formant`)
    /// and unknown tags both land here.
    #[error(
        "`{0}` is not an insert effect kind (use one of: eq, compressor, reverb, delay, saturator, limiter)"
    )]
    UnknownKind(String),
    /// A keyword argument did not resolve to any parameter on the
    /// named effect.
    #[error("insert effect `{kind}` has no parameter `{param}`")]
    UnknownParam {
        /// Effect kind tag.
        kind: String,
        /// Unrecognised parameter name.
        param: String,
    },
}

/// Apply each `(name, value)` kwarg to `effect` via its automatable
/// surface, rejecting the first name that does not resolve.
fn apply_kwargs(
    kind: &str,
    effect: &mut dyn Automatable,
    kwargs: &[(&str, f32)],
) -> Result<(), EffectBuildError> {
    for (key, value) in kwargs {
        if !effect.set_field(key, *value) {
            return Err(EffectBuildError::UnknownParam {
                kind: kind.to_owned(),
                param: (*key).to_owned(),
            });
        }
    }
    Ok(())
}

/// Convert a named insert and its parameters into
/// a typed [`EffectKind`]. Kwarg names are resolved through the same
/// [`Automatable`] alias table the send-return path uses, so `decay`,
/// `Decay`, and `decay_s` all address the reverb decay field.
///
/// Only the six insert-effect kinds are accepted; send-return-only
/// kinds and unknown tags produce [`EffectBuildError::UnknownKind`],
/// and an unresolved kwarg produces [`EffectBuildError::UnknownParam`].
///
/// # Errors
///
/// See [`EffectBuildError`].
pub fn effect_kind_from_dsl(
    kind: &str,
    kwargs: &[(&str, f32)],
) -> Result<EffectKind, EffectBuildError> {
    let tag = kind.trim().to_ascii_lowercase();
    InsertEffect::from_tag(&tag)
        .ok_or_else(|| EffectBuildError::UnknownKind(tag.clone()))?
        .configure(kwargs)
}

/// An insert-effect family available to both scheduling and audio hosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertEffect {
    /// Eight-band equalizer.
    Eq,
    /// Feedforward compressor.
    Compressor,
    /// Feedback-delay-network reverb.
    Reverb,
    /// Stereo delay.
    Delay,
    /// Waveshaping saturator.
    Saturator,
    /// Lookahead peak limiter.
    Limiter,
}

impl InsertEffect {
    /// Resolve a canonical lowercase name or an equalizer alias.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "eq" | "eq_eight" | "eqeight" => Self::Eq,
            "compressor" => Self::Compressor,
            "reverb" => Self::Reverb,
            "delay" => Self::Delay,
            "saturator" => Self::Saturator,
            "limiter" => Self::Limiter,
            _ => return None,
        })
    }

    /// Build the effect with the given automatable parameter values.
    ///
    /// # Errors
    ///
    /// Reports the first unknown parameter.
    pub fn configure(self, kwargs: &[(&str, f32)]) -> Result<EffectKind, EffectBuildError> {
        match self {
            Self::Reverb => {
                let mut e = crate::Reverb::new(CONVERT_SAMPLE_RATE);
                e.set_params(ReverbParams {
                    predelay_ms: 12.0,
                    size: 0.65,
                    decay_s: 1.8,
                    damping: 0.45,
                    width: 1.0,
                    mix: 1.0,
                });
                apply_kwargs("reverb", &mut e, kwargs)?;
                Ok(EffectKind::Reverb(*e.params()))
            }
            Self::Delay => {
                let mut e = crate::Delay::new(CONVERT_SAMPLE_RATE);
                e.set_params(DelayParams {
                    time_l_s: 0.375,
                    time_r_s: 0.500,
                    feedback: 0.4,
                    cross_feed: 0.15,
                    lp_hz: 8_000.0,
                    hp_hz: 80.0,
                    mix: 0.5,
                });
                apply_kwargs("delay", &mut e, kwargs)?;
                Ok(EffectKind::Delay(*e.params()))
            }
            Self::Compressor => {
                let mut e = crate::Compressor::new(CONVERT_SAMPLE_RATE);
                e.set_params(CompressorParams::default());
                apply_kwargs("compressor", &mut e, kwargs)?;
                Ok(EffectKind::Compressor(*e.params()))
            }
            Self::Limiter => {
                let mut e = crate::Limiter::new(CONVERT_SAMPLE_RATE);
                e.set_params(LimiterParams {
                    ceiling_db: -1.0,
                    lookahead_ms: 2.0,
                    release_ms: 80.0,
                });
                apply_kwargs("limiter", &mut e, kwargs)?;
                Ok(EffectKind::Limiter(*e.params()))
            }
            Self::Saturator => {
                let mut e = crate::Saturator::new();
                e.set_params(SaturatorParams::default());
                apply_kwargs("saturator", &mut e, kwargs)?;
                Ok(EffectKind::Saturator(*e.params()))
            }
            Self::Eq => {
                let mut e =
                    crate::EqEight::from_params(CONVERT_SAMPLE_RATE, &EqEightParams::default());
                apply_kwargs("eq", &mut e, kwargs)?;
                Ok(EffectKind::Eq(e.params_snapshot()))
            }
        }
    }
}

/// One stored effect's parameters, tagged by kind. Serialisable as
/// part of a `Session`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectKind {
    /// EQ Eight.
    Eq(EqEightParams),
    /// Feedforward compressor.
    Compressor(CompressorParams),
    /// FDN reverb.
    Reverb(ReverbParams),
    /// Stereo delay with cross-feed.
    Delay(DelayParams),
    /// Waveshaping saturator.
    Saturator(SaturatorParams),
    /// Lookahead peak limiter.
    Limiter(LimiterParams),
}
