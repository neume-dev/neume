//! Built-in audio effects for neume.
//!
//! Each effect lives in its own module:
//!
//! - [`eq`] - eight-band parametric EQ built on topology-preserving
//!   transform state-variable filters.
//! - [`compressor`] - feedforward compressor with peak / RMS detector
//!   and soft knee.
//! - [`reverb`] - feedback delay network reverb with an 8x8 Hadamard
//!   feedback matrix.
//! - [`delay`] - stereo delay with cross-feed (ping-pong) and a
//!   filtered feedback loop.
//! - [`saturator`] - waveshaper with selectable curve and optional
//!   2x oversampling.
//! - [`limiter`] - lookahead peak limiter with dual-pass envelope
//!   smoothing.
//!
//! Every effect operates on stereo interleaved `f32` buffers and is
//! parameterised by a single `Params` struct that can be edited
//! atomically from the control thread; the audio thread reads the
//! cached coefficients without locking. None of the effects allocate
//! during processing.

#![doc(html_root_url = "https://docs.rs/neume-dsp/0.1.0")]

pub mod automate;
pub mod bit_crush;
pub mod chain;
pub mod coarse_pitch;
pub mod compressor;
pub mod delay;
pub mod eq;
pub mod formant;
pub mod limiter;
pub mod lufs;
pub mod reverb;
pub mod saturator;
pub mod spectrum;

pub use bit_crush::{BitCrush, BitCrushParams};
pub use chain::{ChainTarget, EffectChain};
pub use coarse_pitch::{CoarsePitch, CoarsePitchParams};
pub use compressor::{Compressor, CompressorParams, DetectorMode};
pub use delay::{Delay, DelayParams, MAX_DELAY_SECONDS};
pub use eq::{BandMode, BandParams, EqEight, EqEightParams, BANDS};
pub use formant::{FormantFilter, FormantParams, Vowel};
pub use limiter::{Limiter, LimiterParams};
pub use lufs::{LoudnessMeter, LUFS_FLOOR};
pub use reverb::{Reverb, ReverbParams};
pub use saturator::{Curve, Saturator, SaturatorParams};
pub use spectrum::{Spectrum, SpectrumFrame, SpectrumParams, Weighting};
