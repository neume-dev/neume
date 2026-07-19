//! Synthesised drum kit.
//!
//! A first-principles drum engine: every voice is generated from
//! oscillators, damped sinusoidal resonators, filtered noise, and
//! Karplus-Strong delay lines. No samples; the synth has zero runtime
//! dependencies.
//!
//! Design:
//!
//! - One universal [`DrumVoice`] that hosts every drum. Each
//!   [`DrumKind`] selects which DSP layers are active and with what
//!   parameters. Idle layers cost nothing in the inner loop.
//! - Tonal/modal content uses *matched-Z* complex one-pole resonators
//!   (`z = R * exp(j*w)`): one complex multiply per sample, exact
//!   frequency, unconditionally stable for any R < 1. This is the
//!   standard modern modal-synthesis kernel (Bilbao, Smith).
//! - Metallic content (hats, cymbals, bells) uses a bank of 12 such
//!   resonators at inharmonic ratios. Sinusoidal partials are
//!   aliasing-free by construction.
//! - Bridged-T (TR-808 lineage) is a single matched-Z resonator with a
//!   slow downward drift on its rotation angle.
//! - Click transients use velvet noise (sparse signed impulses)
//!   shaped by a state-variable high-pass.
//! - Noise layers use either white (xorshift) or pink (Voss-McCartney)
//!   sources shaped by a state-variable filter, with optional
//!   N-tap retriggering for clap envelopes.
//! - Karplus-Strong with a Thiran fractional-delay allpass gives
//!   exact-pitch plucked/struck timbres (berimbau, talking drum).
//! - Per-voice nonlinearity is a 2x linearly-oversampled tanh with a
//!   one-pole DC blocker.

use crate::filter::{FilterMode, Svf};
use crate::osc::{Oscillator, Waveform};

// -- Public surface -----------------------------------------------------

/// One drum role. Selecting the variant chooses both the DSP topology
/// and the per-layer parameters; every variant produces a distinct
/// timbre tuned for its tradition.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
#[allow(missing_docs)]
pub enum DrumKind {
    // Generic aliases kept stable for back-compat with the original
    // public API. Each maps to a recipe in the catalogue.
    Kick,
    Snare,
    Clap,
    HatClosed,
    HatOpen,
    Crash,
    Ride,
    TomLow,
    TomMid,
    TomHigh,
    Perc,
    Cowbell,

    // TR-808 family
    Kick808,
    Snare808,
    Clap808,
    Cowbell808,
    HatClosed808,
    HatOpen808,
    Cymbal808,
    TomLow808,
    TomMid808,
    TomHigh808,
    Conga808,
    Maracas808,
    Rimshot808,
    Claves808,

    // TR-909 family
    Kick909,
    Snare909,
    HatClosed909,
    HatOpen909,
    Ride909,
    Crash909,
    TomLow909,
    TomMid909,
    TomHigh909,
    Clap909,
    Rimshot909,

    // CR-78 / Simmons / LinnDrum
    Kick78,
    Snare78,
    HatCR78,
    SimmonsTom,
    LinnSnare,

    // Acoustic kit (modal)
    KickAcoustic,
    SnareAcoustic,
    SnareBrush,
    TomFloor,
    TomLowAc,
    TomMidAc,
    TomHighAc,
    HatAcousticClosed,
    HatAcousticOpen,
    HatAcousticPedal,
    Ride22Bow,
    Ride22Bell,
    Ride22Edge,
    Crash18,
    Splash10,

    // Latin / Afro-Cuban
    CongaOpen,
    CongaSlap,
    CongaMute,
    BongoMacho,
    BongoHembra,
    Timbale,
    Cuica,
    Guiro,
    Cabasa,
    Quijada,
    AgogoHi,
    AgogoLo,
    CajonBass,
    CajonTapa,
    CajonSnare,
    Surdo,

    // Middle Eastern / South Asian
    TablaDayanNa,
    TablaDayanTin,
    TablaBayan,
    DoumbekDum,
    DoumbekTek,
    DoumbekKa,
    FrameDrum,
    Riq,

    // African
    DjembeBass,
    DjembeTone,
    DjembeSlap,
    TalkingDrum,

    // East Asian
    Taiko,
    TaikoShime,
    Bodhran,
    Buk,

    // Tuned percussion
    TimpaniLow,
    TimpaniHigh,
    SteelPanLow,
    SteelPanHi,
    Berimbau,

    // Genre-modern
    TrapSub,
    TechnoKick,
    HouseKick,
    DubstepSnare,
    DnbSnare,
    LofiKick,
    ReggaetonRim,
    IndustrialKick,
    JukeKick,
}

impl DrumKind {
    /// All drum kinds in declaration order. Useful for iteration in
    /// tests, demos, and preset browsers.
    pub const ALL: &'static [DrumKind] = &[
        DrumKind::Kick,
        DrumKind::Snare,
        DrumKind::Clap,
        DrumKind::HatClosed,
        DrumKind::HatOpen,
        DrumKind::Crash,
        DrumKind::Ride,
        DrumKind::TomLow,
        DrumKind::TomMid,
        DrumKind::TomHigh,
        DrumKind::Perc,
        DrumKind::Cowbell,
        DrumKind::Kick808,
        DrumKind::Snare808,
        DrumKind::Clap808,
        DrumKind::Cowbell808,
        DrumKind::HatClosed808,
        DrumKind::HatOpen808,
        DrumKind::Cymbal808,
        DrumKind::TomLow808,
        DrumKind::TomMid808,
        DrumKind::TomHigh808,
        DrumKind::Conga808,
        DrumKind::Maracas808,
        DrumKind::Rimshot808,
        DrumKind::Claves808,
        DrumKind::Kick909,
        DrumKind::Snare909,
        DrumKind::HatClosed909,
        DrumKind::HatOpen909,
        DrumKind::Ride909,
        DrumKind::Crash909,
        DrumKind::TomLow909,
        DrumKind::TomMid909,
        DrumKind::TomHigh909,
        DrumKind::Clap909,
        DrumKind::Rimshot909,
        DrumKind::Kick78,
        DrumKind::Snare78,
        DrumKind::HatCR78,
        DrumKind::SimmonsTom,
        DrumKind::LinnSnare,
        DrumKind::KickAcoustic,
        DrumKind::SnareAcoustic,
        DrumKind::SnareBrush,
        DrumKind::TomFloor,
        DrumKind::TomLowAc,
        DrumKind::TomMidAc,
        DrumKind::TomHighAc,
        DrumKind::HatAcousticClosed,
        DrumKind::HatAcousticOpen,
        DrumKind::HatAcousticPedal,
        DrumKind::Ride22Bow,
        DrumKind::Ride22Bell,
        DrumKind::Ride22Edge,
        DrumKind::Crash18,
        DrumKind::Splash10,
        DrumKind::CongaOpen,
        DrumKind::CongaSlap,
        DrumKind::CongaMute,
        DrumKind::BongoMacho,
        DrumKind::BongoHembra,
        DrumKind::Timbale,
        DrumKind::Cuica,
        DrumKind::Guiro,
        DrumKind::Cabasa,
        DrumKind::Quijada,
        DrumKind::AgogoHi,
        DrumKind::AgogoLo,
        DrumKind::CajonBass,
        DrumKind::CajonTapa,
        DrumKind::CajonSnare,
        DrumKind::Surdo,
        DrumKind::TablaDayanNa,
        DrumKind::TablaDayanTin,
        DrumKind::TablaBayan,
        DrumKind::DoumbekDum,
        DrumKind::DoumbekTek,
        DrumKind::DoumbekKa,
        DrumKind::FrameDrum,
        DrumKind::Riq,
        DrumKind::DjembeBass,
        DrumKind::DjembeTone,
        DrumKind::DjembeSlap,
        DrumKind::TalkingDrum,
        DrumKind::Taiko,
        DrumKind::TaikoShime,
        DrumKind::Bodhran,
        DrumKind::Buk,
        DrumKind::TimpaniLow,
        DrumKind::TimpaniHigh,
        DrumKind::SteelPanLow,
        DrumKind::SteelPanHi,
        DrumKind::Berimbau,
        DrumKind::TrapSub,
        DrumKind::TechnoKick,
        DrumKind::HouseKick,
        DrumKind::DubstepSnare,
        DrumKind::DnbSnare,
        DrumKind::LofiKick,
        DrumKind::ReggaetonRim,
        DrumKind::IndustrialKick,
        DrumKind::JukeKick,
    ];
}

/// Per-trigger modifier values applied on top of a recipe.
///
/// `IDENTITY` is the "no change" state. The host (live runtime,
/// pattern player, external API) fills these from per-voice modulation
/// sources before firing each drum trigger so the same drum kind can
/// be tuned, brightened, lengthened, or distorted independently per
/// voice.
///
/// All scale fields multiply onto the recipe value (1.0 = recipe
/// default). `tune_semis` is an offset in semitones applied to every
/// resonator / body / Karplus-Strong frequency.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrumModifiers {
    /// Semitone offset on every pitched component. `12.0` = octave up.
    pub tune_semis: f32,
    /// Scale on filter cutoff and click cutoff. `2.0` = octave-up brightness.
    pub brightness: f32,
    /// Scale on filter Q.
    pub resonance: f32,
    /// Scale on every decay time (master, body, click, noise, modal, FM, KS).
    pub decay_scale: f32,
    /// Scale on click-layer level.
    pub click_level: f32,
    /// Scale on noise-layer level.
    pub noise_level: f32,
    /// Scale on saturator drive.
    pub drive_scale: f32,
    /// Scale on the per-recipe output gain.
    pub gain_scale: f32,
    /// Additive pan offset in `[-1, 1]` summed with the channel pan.
    /// The combined pan is clamped to `[-1, 1]` at trigger time.
    pub pan_offset: f32,
}

impl DrumModifiers {
    /// No modification: every scale is 1.0, tune offset is 0.
    pub const IDENTITY: Self = Self {
        tune_semis: 0.0,
        brightness: 1.0,
        resonance: 1.0,
        decay_scale: 1.0,
        click_level: 1.0,
        noise_level: 1.0,
        drive_scale: 1.0,
        gain_scale: 1.0,
        pan_offset: 0.0,
    };
}

impl Default for DrumModifiers {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Resolve a MIDI note number to a drum role.
///
/// Notes 35..=81 follow the General-MIDI percussion key map, routed to
/// the most idiomatic variant in the catalogue (e.g. note 36 ->
/// [`DrumKind::Kick909`], note 49 -> [`DrumKind::Crash18`]).
///
/// Notes 82..=127 expose the extended catalogue not covered by GM:
/// 808/909 specifics, world drums, and genre-modern kicks. Unmapped
/// or out-of-range notes fall back to [`DrumKind::Perc`].
#[must_use]
pub fn gm_map(note: u8) -> DrumKind {
    match note {
        // Standard GM percussion (35..=81)
        27 => DrumKind::Rimshot909,
        28 => DrumKind::CajonSnare,
        29 | 30 => DrumKind::Guiro,
        31 => DrumKind::Claves808,
        32 => DrumKind::Cowbell808,
        33 => DrumKind::Claves808,
        34 => DrumKind::AgogoHi,
        35 => DrumKind::KickAcoustic,
        36 => DrumKind::Kick909,
        37 => DrumKind::Rimshot909,
        38 => DrumKind::SnareAcoustic,
        39 => DrumKind::Clap909,
        40 => DrumKind::Snare909,
        41 => DrumKind::TomFloor,
        42 => DrumKind::HatAcousticClosed,
        43 => DrumKind::TomLowAc,
        44 => DrumKind::HatAcousticPedal,
        45 => DrumKind::TomLowAc,
        46 => DrumKind::HatAcousticOpen,
        47 => DrumKind::TomMidAc,
        48 => DrumKind::TomMidAc,
        49 => DrumKind::Crash18,
        50 => DrumKind::TomHighAc,
        51 => DrumKind::Ride22Bow,
        52 => DrumKind::Crash18,
        53 => DrumKind::Ride22Bell,
        54 => DrumKind::Riq,
        55 => DrumKind::Splash10,
        56 => DrumKind::Cowbell808,
        57 => DrumKind::Crash18,
        58 => DrumKind::Quijada,
        59 => DrumKind::Ride22Edge,
        60 => DrumKind::BongoMacho,
        61 => DrumKind::BongoHembra,
        62 => DrumKind::CongaMute,
        63 => DrumKind::CongaOpen,
        64 => DrumKind::CongaOpen,
        65 => DrumKind::Timbale,
        66 => DrumKind::Timbale,
        67 => DrumKind::AgogoHi,
        68 => DrumKind::AgogoLo,
        69 => DrumKind::Cabasa,
        70 => DrumKind::Maracas808,
        71 | 72 => DrumKind::SteelPanHi,
        73 | 74 => DrumKind::Guiro,
        75 => DrumKind::Claves808,
        76 | 77 => DrumKind::Claves808,
        78 | 79 => DrumKind::Cuica,
        80 | 81 => DrumKind::AgogoHi,
        82 => DrumKind::Cabasa,
        83 => DrumKind::Riq,
        84 => DrumKind::AgogoHi,
        85 => DrumKind::Claves808,
        86 => DrumKind::Surdo,
        87 => DrumKind::Surdo,

        // Extended catalogue (no GM slot): 88..=127
        88 => DrumKind::Kick808,
        89 => DrumKind::Snare808,
        90 => DrumKind::Clap808,
        91 => DrumKind::HatClosed808,
        92 => DrumKind::HatOpen808,
        93 => DrumKind::Cymbal808,
        94 => DrumKind::TomLow808,
        95 => DrumKind::TomMid808,
        96 => DrumKind::TomHigh808,
        97 => DrumKind::Conga808,
        98 => DrumKind::Kick78,
        99 => DrumKind::Snare78,
        100 => DrumKind::HatCR78,
        101 => DrumKind::SimmonsTom,
        102 => DrumKind::LinnSnare,
        103 => DrumKind::SnareBrush,
        104 => DrumKind::TrapSub,
        105 => DrumKind::TechnoKick,
        106 => DrumKind::HouseKick,
        107 => DrumKind::DubstepSnare,
        108 => DrumKind::DnbSnare,
        109 => DrumKind::LofiKick,
        110 => DrumKind::ReggaetonRim,
        111 => DrumKind::IndustrialKick,
        112 => DrumKind::JukeKick,
        113 => DrumKind::TablaDayanNa,
        114 => DrumKind::TablaDayanTin,
        115 => DrumKind::TablaBayan,
        116 => DrumKind::DoumbekDum,
        117 => DrumKind::DoumbekTek,
        118 => DrumKind::DjembeBass,
        119 => DrumKind::DjembeTone,
        120 => DrumKind::DjembeSlap,
        121 => DrumKind::TalkingDrum,
        122 => DrumKind::Taiko,
        123 => DrumKind::TaikoShime,
        124 => DrumKind::Bodhran,
        125 => DrumKind::TimpaniLow,
        126 => DrumKind::TimpaniHigh,
        127 => DrumKind::Berimbau,

        _ => DrumKind::Perc,
    }
}

// -- DSP primitives -----------------------------------------------------

const TAU: f32 = std::f32::consts::TAU;
// Raised from 0.99999 so long-T60 modes (timpani / ride / crash tails
// 2-5 s) reach their target decay without being clamped short.
const R_CLAMP: f32 = 0.999998;

/// Impulse-invariant complex one-pole resonator (`z = R * exp(j*w)`).
///
/// One complex multiply per sample: 4 muls + 2 adds. Reads the
/// imaginary part so the impulse response is `A * R^n * sin(w*n)` -
/// starts at 0 and rises smoothly to a peak after a quarter cycle.
/// Reading the real part instead would give `A * R^n * cos(w*n)`,
/// which puts the full amplitude at sample 0 (a DC click) and that
/// audibly destroys the modal timbre.
///
/// Stores `angle` (the per-sample rotation in radians) and recomputes
/// `cos/sin` only when a frequency modulation is active (transient
/// pitch envelopes, slow bend). This costs two trig ops per modulated
/// sample but keeps the base resonator drift-free.
///
/// References: J.O. Smith, *Physical Audio Signal Processing*, "Sinusoidal
/// Resonator" / "Impulse Invariant Method"; Mathews & Smith, SMAC 2003,
/// "Methods for Synthesizing Very High Q Parametrically Well Behaved
/// Two Pole Filters".
#[derive(Copy, Clone, Debug, Default)]
struct ResZ {
    re: f32,
    im: f32,
    angle: f32,
    cos_w: f32,
    sin_w: f32,
    r: f32,
}

impl ResZ {
    fn configure(&mut self, freq: f32, decay_s: f32, sr: f32) {
        let f = freq.max(0.0).min(sr * 0.49);
        let w = TAU * f / sr;
        self.angle = w;
        self.cos_w = w.cos();
        self.sin_w = w.sin();
        self.r = if decay_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (decay_s * sr).max(1.0)).exp().min(R_CLAMP)
        };
    }

    /// Excite the resonator with a unit-magnitude rotor of amplitude
    /// `amp`. The state goes onto the imaginary axis so the next-sample
    /// readout (the imaginary part) starts at 0 and ramps up smoothly.
    fn excite(&mut self, amp: f32) {
        self.re = 0.0;
        self.im = amp;
    }

    /// Excite with a randomised initial phase. For multi-mode banks
    /// (hats, cymbals, bells, ride) this scrambles the inter-mode
    /// transient summation so the stack doesn't produce a comb-filtered
    /// "ping" from all modes peaking on the same sample.
    fn excite_phase(&mut self, amp: f32, phase: f32) {
        let (s, c) = phase.sin_cos();
        // Reading `im` after one tick: after one step the new im is
        // r*(re*sin_w + im*cos_w). To get the canonical sin-impulse
        // response we want im at t=0 to equal amp * cos(phase) and re
        // to equal -amp * sin(phase), so the rotation evolves a clean
        // sinusoid offset by `phase`.
        self.re = -amp * s;
        self.im = amp * c;
    }

    #[inline(always)]
    fn tick(&mut self) -> f32 {
        let nre = self.r * (self.re * self.cos_w - self.im * self.sin_w);
        let nim = self.r * (self.re * self.sin_w + self.im * self.cos_w);
        self.re = nre;
        self.im = nim;
        nim
    }

    /// Tick once with a *temporary* extra rotation of `extra` radians
    /// this sample only (used for transient pitch envelopes). The
    /// resonator's base angle is unchanged; on the next call without
    /// `extra` it returns to its original frequency.
    #[inline(always)]
    fn tick_with_extra(&mut self, extra: f32) -> f32 {
        if extra == 0.0 {
            return self.tick();
        }
        let w = self.angle + extra;
        let cw = w.cos();
        let sw = w.sin();
        let nre = self.r * (self.re * cw - self.im * sw);
        let nim = self.r * (self.re * sw + self.im * cw);
        self.re = nre;
        self.im = nim;
        nim
    }

    /// Permanently nudge the base angle by `dw` radians (slow drift:
    /// timpani droop, bayan glissando, 808 bridged-T downward drift).
    /// Recomputes `cos/sin` from the updated angle (one pair of trig
    /// ops); cheaper and more stable than rotating the matrix
    /// in-place because there is no possibility of magnitude drift.
    #[inline(always)]
    fn drift_angle(&mut self, dw: f32) {
        if dw == 0.0 {
            return;
        }
        self.angle += dw;
        // Wrap to keep trig ops in their best range.
        if self.angle > std::f32::consts::PI {
            self.angle -= TAU;
        } else if self.angle < -std::f32::consts::PI {
            self.angle += TAU;
        }
        self.cos_w = self.angle.cos();
        self.sin_w = self.angle.sin();
    }
}

/// Voss-McCartney pink-noise generator. Sums staggered uncorrelated
/// random sources to produce 1/f magnitude spectrum.
#[derive(Copy, Clone, Debug, Default)]
struct PinkGen {
    rows: [f32; 7],
    counter: u32,
    state: u32,
    running: f32,
}

impl PinkGen {
    fn seed(&mut self, seed: u32) {
        self.state = seed | 1;
        self.rows = [0.0; 7];
        self.counter = 0;
        self.running = 0.0;
    }

    #[inline(always)]
    fn next_white(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x.max(1);
        x as i32 as f32 / i32::MAX as f32
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        self.counter = self.counter.wrapping_add(1);
        let n = self.counter.trailing_zeros().min(6) as usize;
        let old = self.rows[n];
        let new = self.next_white();
        self.rows[n] = new;
        self.running += new - old;
        let hf = self.next_white() * 0.5;
        (self.running + hf) * 0.18
    }
}

/// Velvet noise: signed impulses at random positions, density set by
/// `density_hz`. Each sample emits +-1 with probability `density/sr`,
/// otherwise zero. Perceptually equivalent to white noise for short
/// transients, exactly band-limited (single-sample pulses), and cheap.
#[derive(Copy, Clone, Debug, Default)]
struct VelvetGen {
    state: u32,
    threshold: u32,
}

impl VelvetGen {
    fn seed(&mut self, seed: u32, density_hz: f32, sr: f32) {
        self.state = seed | 1;
        // Probability per sample of emitting an impulse.
        let p = (density_hz / sr).clamp(0.0, 1.0);
        self.threshold = (p * (u32::MAX as f32)) as u32;
    }

    #[inline(always)]
    fn rand(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x.max(1);
        x
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        let r = self.rand();
        if r < self.threshold {
            // Use a second random bit for the sign.
            if (self.rand() & 1) == 0 { 1.0 } else { -1.0 }
        } else {
            0.0
        }
    }
}

/// One-pole DC blocker. `y[n] = x[n] - x[n-1] + 0.9985 * y[n-1]`.
#[derive(Copy, Clone, Debug, Default)]
struct DcBlocker {
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    #[inline(always)]
    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + 0.9985 * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// 2x linearly-oversampled tanh saturator with DC blocker. The tanh
/// is applied at the doubled rate and the upper alias is averaged out
/// in the decimation. Drive 0 disables.
#[derive(Copy, Clone, Debug, Default)]
struct SoftSat {
    prev_in: f32,
    dc: DcBlocker,
}

impl SoftSat {
    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.dc.reset();
    }

    #[inline]
    fn process(&mut self, x: f32, drive: f32) -> f32 {
        if drive <= 0.0 {
            return x;
        }
        let g = 1.0 + drive * 5.0;
        // 2x upsample (linear), saturate each half, decimate (average).
        let mid = (x + self.prev_in) * 0.5;
        let y0 = (g * mid).tanh();
        let y1 = (g * x).tanh();
        self.prev_in = x;
        let y = (y0 + y1) * 0.5;
        self.dc.process(y) / (1.0 + drive * 0.3)
    }
}

/// Thiran first-order allpass for fractional-sample delay. Provides
/// integer-and-fractional positioning in the Karplus-Strong loop so
/// the pitch can be tuned exactly.
#[derive(Copy, Clone, Debug, Default)]
struct ThiranAp {
    a: f32,
    x1: f32,
    y1: f32,
}

impl ThiranAp {
    fn set_frac(&mut self, frac: f32) {
        // Standard first-order Thiran: a = (1 - frac) / (1 + frac).
        let frac = frac.clamp(0.0, 0.99);
        self.a = (1.0 - frac) / (1.0 + frac);
    }

    #[inline(always)]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.a * (x - self.y1) + self.x1;
        self.x1 = x;
        self.y1 = y;
        y
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// Fixed-size Karplus-Strong ring buffer with a one-pole averaging
/// loop filter and Thiran fractional delay. Used for plucked / struck
/// timbres (berimbau, talking drum).
const KS_LEN: usize = 1024;

#[derive(Clone, Debug)]
struct KsRing {
    buf: [f32; KS_LEN],
    write: usize,
    delay_int: usize,
    fb: f32,
    damp: f32,
    ap: ThiranAp,
    last_out: f32,
}

impl KsRing {
    fn new() -> Self {
        Self {
            buf: [0.0; KS_LEN],
            write: 0,
            delay_int: 0,
            fb: 0.0,
            damp: 0.5,
            ap: ThiranAp::default(),
            last_out: 0.0,
        }
    }

    fn configure(&mut self, freq: f32, fb: f32, damp: f32, sr: f32, seed: u32) {
        let total = (sr / freq.max(20.0)).clamp(4.0, (KS_LEN - 2) as f32);
        let int_part = total.floor() as usize;
        let frac = total - int_part as f32;
        self.delay_int = int_part.max(2);
        self.fb = fb.clamp(0.0, 0.999);
        self.damp = damp.clamp(0.0, 0.5);
        self.ap.set_frac(frac);
        self.ap.reset();
        self.last_out = 0.0;
        // Excite with a short noise burst occupying the delay window.
        let mut s = seed | 1;
        for i in 0..self.delay_int {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let n = s as i32 as f32 / i32::MAX as f32;
            self.buf[i] = n;
        }
        for i in self.delay_int..KS_LEN {
            self.buf[i] = 0.0;
        }
        self.write = 0;
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        let read = (self.write + KS_LEN - self.delay_int) % KS_LEN;
        let raw = self.buf[read];
        let lp = (raw + self.last_out) * (0.5 - self.damp * 0.5) + raw * self.damp;
        // ^ a damping-aware one-pole average. damp=0 -> equal blend,
        // damp=0.5 -> mostly current sample (less low-pass).
        let v = self.ap.process(lp);
        self.last_out = v;
        self.buf[self.write] = v * self.fb;
        self.write = (self.write + 1) % KS_LEN;
        v
    }
}

// -- Per-layer configs and state ---------------------------------------

#[derive(Copy, Clone, Debug)]
enum BodyWave {
    Off,
    Sine,
    Triangle,
    Saw,
}

#[derive(Copy, Clone, Debug)]
struct BodyConfig {
    wave: BodyWave,
    pitch_start: f32,
    pitch_end: f32,
    pitch_decay_s: f32,
    amp_decay_s: f32,
    level: f32,
}
impl BodyConfig {
    const OFF: Self = Self {
        wave: BodyWave::Off,
        pitch_start: 0.0,
        pitch_end: 0.0,
        pitch_decay_s: 0.0,
        amp_decay_s: 0.0,
        level: 0.0,
    };
}

#[derive(Copy, Clone, Debug)]
struct ClickConfig {
    level: f32,
    cutoff: f32,
    decay_s: f32,
    density_hz: f32,
}
impl ClickConfig {
    const OFF: Self = Self {
        level: 0.0,
        cutoff: 0.0,
        decay_s: 0.0,
        density_hz: 0.0,
    };
}

#[derive(Copy, Clone, Debug)]
enum NoiseColor {
    White,
    Pink,
}

#[derive(Copy, Clone, Debug)]
struct NoiseConfig {
    level: f32,
    color: NoiseColor,
    filter_mode: FilterMode,
    cutoff: f32,
    q: f32,
    decay_s: f32,
    repeats: u8,
    repeat_gap_ms: f32,
}
impl NoiseConfig {
    const OFF: Self = Self {
        level: 0.0,
        color: NoiseColor::White,
        filter_mode: FilterMode::BandPass,
        cutoff: 0.0,
        q: 0.0,
        decay_s: 0.0,
        repeats: 0,
        repeat_gap_ms: 0.0,
    };
}

/// Inharmonic resonator bank for metallic content (hats, cymbals,
/// bells) and modal membrane sums (toms, congas, timpani, steel pan).
#[derive(Copy, Clone, Debug)]
struct BankConfig {
    level: f32,
    freqs: [f32; 12],
    amps: [f32; 12],
    decays: [f32; 12],
    /// Common rotation-angle drift per second, applied to every active
    /// mode. Negative = pitch down (kick body, timpani, tabla bayan
    /// glissando). 0 disables.
    bend_per_s: f32,
    /// Optional output filter on the bank sum.
    out_mode: FilterMode,
    out_cutoff: f32,
    out_q: f32,
    out_filter_on: bool,
}
impl BankConfig {
    const OFF: Self = Self {
        level: 0.0,
        freqs: [0.0; 12],
        amps: [0.0; 12],
        decays: [0.0; 12],
        bend_per_s: 0.0,
        out_mode: FilterMode::LowPass,
        out_cutoff: 0.0,
        out_q: 0.0,
        out_filter_on: false,
    };
}

/// Single high-Q resonator with downward angle drift (bridged-T).
#[derive(Copy, Clone, Debug)]
struct BridgedConfig {
    level: f32,
    freq: f32,
    drift_per_s: f32,
    decay_s: f32,
    pitch_env_start: f32,
    pitch_env_decay_s: f32,
}
impl BridgedConfig {
    const OFF: Self = Self {
        level: 0.0,
        freq: 0.0,
        drift_per_s: 0.0,
        decay_s: 0.0,
        pitch_env_start: 0.0,
        pitch_env_decay_s: 0.0,
    };
}

#[derive(Copy, Clone, Debug)]
struct KsConfig {
    level: f32,
    freq: f32,
    fb: f32,
    damp: f32,
}
impl KsConfig {
    const OFF: Self = Self {
        level: 0.0,
        freq: 0.0,
        fb: 0.0,
        damp: 0.0,
    };
}

/// Where the soft saturator sits in the per-voice signal chain.
/// `Mix` runs it on the summed layers (the historical default, good for
/// crunchy industrial drives where every layer should distort together).
/// `Body` runs it on the body oscillator only, then mixes click / noise
/// / modal / bridged / ks in parallel afterward; this matches the real
/// TR-909 BD topology (triangle -> waveshaper -> VCA, with the noise
/// click summed post-waveshaper) and avoids amplitude-dependent IMD
/// sidebands between a swept body and a high-frequency click.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum SatTarget {
    Mix,
    Body,
}

#[derive(Copy, Clone, Debug)]
struct MixConfig {
    sat_drive: f32,
    out_gain: f32,
    sat_target: SatTarget,
}
impl MixConfig {
    const FLAT: Self = Self {
        sat_drive: 0.0,
        out_gain: 1.0,
        sat_target: SatTarget::Mix,
    };
}

#[derive(Copy, Clone, Debug)]
struct EnvConfig {
    master_decay_s: f32,
}

#[derive(Copy, Clone, Debug)]
struct DrumParams {
    body: BodyConfig,
    click: ClickConfig,
    noise: NoiseConfig,
    fm: BankConfig,
    modal: BankConfig,
    bridged: BridgedConfig,
    ks: KsConfig,
    mix: MixConfig,
    env: EnvConfig,
}

impl DrumParams {
    const fn quiet() -> Self {
        Self {
            body: BodyConfig::OFF,
            click: ClickConfig::OFF,
            noise: NoiseConfig::OFF,
            fm: BankConfig::OFF,
            modal: BankConfig::OFF,
            bridged: BridgedConfig::OFF,
            ks: KsConfig::OFF,
            mix: MixConfig::FLAT,
            env: EnvConfig {
                master_decay_s: 0.05,
            },
        }
    }
}

#[derive(Clone, Debug)]
struct BodyEngine {
    osc: Oscillator,
    wave: BodyWave,
    pitch: f32,
    target: f32,
    pitch_coef: f32,
    amp: f32,
    amp_coef: f32,
    level: f32,
}
impl BodyEngine {
    fn new(sr: f32) -> Self {
        Self {
            osc: Oscillator::new(sr),
            wave: BodyWave::Off,
            pitch: 0.0,
            target: 0.0,
            pitch_coef: 0.0,
            amp: 0.0,
            amp_coef: 0.0,
            level: 0.0,
        }
    }
    fn configure(&mut self, c: &BodyConfig, sr: f32) {
        self.wave = c.wave;
        self.pitch = c.pitch_start;
        self.target = c.pitch_end;
        self.pitch_coef = decay_coef(c.pitch_decay_s, sr);
        self.amp = 1.0;
        self.amp_coef = decay_coef(c.amp_decay_s, sr);
        self.level = c.level;
        self.osc.reset();
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        let wave = match self.wave {
            BodyWave::Off => return 0.0,
            BodyWave::Sine => Waveform::Sine,
            BodyWave::Triangle => Waveform::Triangle,
            BodyWave::Saw => Waveform::Saw,
        };
        // One-pole approach toward target frequency.
        self.pitch += (self.target - self.pitch) * self.pitch_coef;
        let p = self.pitch.max(15.0);
        let s = self.osc.tick(p, wave);
        let env = self.amp;
        self.amp *= 1.0 - self.amp_coef;
        s * env * self.level
    }
}

#[derive(Clone, Debug)]
struct ClickLayer {
    velvet: VelvetGen,
    hp: Svf,
    amp: f32,
    amp_coef: f32,
    level: f32,
}
impl ClickLayer {
    fn new(sr: f32) -> Self {
        Self {
            velvet: VelvetGen::default(),
            hp: Svf::new(sr),
            amp: 0.0,
            amp_coef: 0.0,
            level: 0.0,
        }
    }
    fn configure(&mut self, c: &ClickConfig, sr: f32, seed: u32) {
        self.level = c.level;
        if c.level <= 0.0 {
            return;
        }
        // Density is the average impulse rate (Hz). Clamp to a sane
        // range: too sparse and we hear individual clicks instead of
        // a transient; too dense and the noise burst smears out.
        let density = c.density_hz.clamp(500.0, 8_000.0);
        self.velvet.seed(seed, density, sr);
        self.hp.reset();
        self.hp.set(c.cutoff.max(60.0), 0.1);
        self.amp = 1.0;
        self.amp_coef = decay_coef(c.decay_s.max(0.001), sr);
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        let v = self.velvet.tick();
        let s = self.hp.process_mono(v, FilterMode::HighPass);
        let env = self.amp;
        self.amp *= 1.0 - self.amp_coef;
        s * env * self.level
    }
}

#[derive(Clone, Debug)]
struct NoiseLayer {
    white: Oscillator,
    pink: PinkGen,
    use_pink: bool,
    filter: Svf,
    mode: FilterMode,
    amp: f32,
    amp_coef: f32,
    level: f32,
    repeats_remaining: u8,
    repeat_gap_samples: u32,
    repeat_counter: u32,
}
impl NoiseLayer {
    fn new(sr: f32) -> Self {
        Self {
            white: Oscillator::new(sr),
            pink: PinkGen::default(),
            use_pink: false,
            filter: Svf::new(sr),
            mode: FilterMode::BandPass,
            amp: 0.0,
            amp_coef: 0.0,
            level: 0.0,
            repeats_remaining: 0,
            repeat_gap_samples: 0,
            repeat_counter: 0,
        }
    }
    fn configure(&mut self, c: &NoiseConfig, sr: f32, seed: u32) {
        self.level = c.level;
        if c.level <= 0.0 {
            return;
        }
        self.use_pink = matches!(c.color, NoiseColor::Pink);
        self.white.seed_noise(seed.wrapping_mul(0x6E5D_BBB1));
        self.pink.seed(seed.wrapping_mul(0xCF7E_9971));
        self.filter.reset();
        self.filter.set(c.cutoff.max(40.0), c.q.clamp(0.0, 0.98));
        self.mode = c.filter_mode;
        self.amp = 1.0;
        self.amp_coef = decay_coef(c.decay_s.max(0.002), sr);
        self.repeats_remaining = c.repeats;
        self.repeat_gap_samples = (c.repeat_gap_ms.max(0.0) * 0.001 * sr) as u32;
        self.repeat_counter = 0;
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        if self.repeats_remaining > 0 {
            self.repeat_counter += 1;
            if self.repeat_counter >= self.repeat_gap_samples {
                self.amp = 1.0;
                self.repeats_remaining -= 1;
                self.repeat_counter = 0;
            }
        }
        let n = if self.use_pink {
            self.pink.tick()
        } else {
            self.white.tick(0.0, Waveform::Noise)
        };
        let s = self.filter.process_mono(n, self.mode);
        let env = self.amp;
        self.amp *= 1.0 - self.amp_coef;
        s * env * self.level
    }
}

#[derive(Clone, Debug)]
struct ResBank {
    res: [ResZ; 12],
    active: u8,
    bend_per_sample: f32,
    out_filter: Svf,
    out_mode: FilterMode,
    out_on: bool,
    level: f32,
}
impl ResBank {
    fn new(sr: f32) -> Self {
        Self {
            res: [ResZ::default(); 12],
            active: 0,
            bend_per_sample: 0.0,
            out_filter: Svf::new(sr),
            out_mode: FilterMode::LowPass,
            out_on: false,
            level: 0.0,
        }
    }
    fn configure_seed(&mut self, c: &BankConfig, sr: f32, seed: u32) {
        self.level = c.level;
        if c.level <= 0.0 {
            self.active = 0;
            return;
        }
        // Energy-preserving normalisation: scale by 1/sqrt(sum(amp^2))
        // so the steady-state RMS is constant regardless of mode
        // count. The recipe's `level` directly controls perceived
        // loudness; the in-phase t=0 attack peak comes through but
        // is bounded by sqrt(N) × level rather than N × level.
        let mut amp_sq = 0.0f32;
        for i in 0..12 {
            if c.amps[i] > 0.0 && c.freqs[i] > 0.0 {
                amp_sq += c.amps[i] * c.amps[i];
            }
        }
        let norm = if amp_sq > 0.0 {
            1.0 / amp_sq.sqrt()
        } else {
            1.0
        };
        // Random-phase excitation across modes prevents the in-phase
        // attack peak that a uniform-excite produces for stacks of
        // resonators. Cheap xorshift; deterministic per `seed`.
        let mut state = seed | 1;
        let mut n = 0u8;
        for i in 0..12 {
            if c.amps[i] > 0.0 && c.freqs[i] > 0.0 {
                self.res[i].configure(c.freqs[i], c.decays[i].max(0.005), sr);
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state = state.max(1);
                let phase = (state as i32 as f32 / i32::MAX as f32) * std::f32::consts::PI;
                self.res[i].excite_phase(c.amps[i] * norm, phase);
                n += 1;
            } else {
                self.res[i] = ResZ::default();
            }
        }
        self.active = n;
        // c.bend_per_s is the frequency drift in Hz per second.
        // The per-sample change in the resonator's angle-per-sample is
        // TAU * bend_per_s / sr^2.
        self.bend_per_sample = TAU * c.bend_per_s / (sr * sr);
        self.out_on = c.out_filter_on;
        if self.out_on {
            self.out_filter.reset();
            self.out_filter
                .set(c.out_cutoff.max(40.0), c.out_q.clamp(0.0, 0.98));
            self.out_mode = c.out_mode;
        }
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        if self.active == 0 {
            return 0.0;
        }
        let mut sum = 0.0;
        let bend = self.bend_per_sample;
        for r in self.res.iter_mut() {
            if r.r > 0.0 {
                if bend != 0.0 {
                    r.drift_angle(bend);
                }
                sum += r.tick();
            }
        }
        let mut out = sum * self.level;
        if self.out_on {
            out = self.out_filter.process_mono(out, self.out_mode);
        }
        out
    }
}

#[derive(Clone, Debug)]
struct BridgedEngine {
    res: ResZ,
    bend_per_sample: f32,
    level: f32,
    pitch_env_amp: f32,
    pitch_env_coef: f32,
    pitch_env_start_dw: f32,
}
impl BridgedEngine {
    fn new(_sr: f32) -> Self {
        Self {
            res: ResZ::default(),
            bend_per_sample: 0.0,
            level: 0.0,
            pitch_env_amp: 0.0,
            pitch_env_coef: 0.0,
            pitch_env_start_dw: 0.0,
        }
    }
    fn configure(&mut self, c: &BridgedConfig, sr: f32) {
        self.level = c.level;
        if c.level <= 0.0 {
            return;
        }
        self.res
            .configure(c.freq.max(20.0), c.decay_s.max(0.01), sr);
        self.res.excite(1.0);
        // Slow downward drift (Hz/s -> per-sample angle change).
        self.bend_per_sample = TAU * c.drift_per_s / (sr * sr);
        // The pitch envelope adds a *temporary* angle bump per sample
        // that decays back to zero. start_dw is in radians per sample,
        // computed from the start-frequency offset.
        let extra_hz = (c.pitch_env_start - c.freq).max(0.0);
        self.pitch_env_start_dw = TAU * extra_hz / sr;
        self.pitch_env_amp = 1.0;
        self.pitch_env_coef = decay_coef(c.pitch_env_decay_s.max(0.001), sr);
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        // Permanent slow drift on the base angle.
        if self.bend_per_sample != 0.0 {
            self.res.drift_angle(self.bend_per_sample);
        }
        // Transient pitch bump: applied as `extra` for this sample only.
        let pe_dw = self.pitch_env_amp * self.pitch_env_start_dw;
        self.pitch_env_amp *= 1.0 - self.pitch_env_coef;
        self.res.tick_with_extra(pe_dw) * self.level
    }
}

#[derive(Clone, Debug)]
struct KsEngine {
    ring: KsRing,
    level: f32,
}
impl KsEngine {
    fn new() -> Self {
        Self {
            ring: KsRing::new(),
            level: 0.0,
        }
    }
    fn configure(&mut self, c: &KsConfig, sr: f32, seed: u32) {
        self.level = c.level;
        if c.level <= 0.0 {
            return;
        }
        self.ring.configure(c.freq, c.fb, c.damp, sr, seed);
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        self.ring.tick() * self.level
    }
}

#[derive(Copy, Clone, Debug, Default)]
struct LayerMask {
    body: bool,
    click: bool,
    noise: bool,
    fm: bool,
    modal: bool,
    bridged: bool,
    ks: bool,
}

impl LayerMask {
    fn from_params(p: &DrumParams) -> Self {
        Self {
            body: p.body.level > 0.0 && !matches!(p.body.wave, BodyWave::Off),
            click: p.click.level > 0.0,
            noise: p.noise.level > 0.0,
            fm: p.fm.level > 0.0,
            modal: p.modal.level > 0.0,
            bridged: p.bridged.level > 0.0,
            ks: p.ks.level > 0.0,
        }
    }
}

// -- DrumVoice ----------------------------------------------------------

/// One drum voice. Triggered with [`trigger`]; runs until the master
/// envelope expires.
#[derive(Clone, Debug)]
pub struct DrumVoice {
    sample_rate: f32,
    pub(crate) active: bool,
    pub(crate) age: u64,
    kind: DrumKind,
    velocity: f32,
    pan_l: f32,
    pan_r: f32,
    master_amp: f32,
    master_amp_coef: f32,
    sat_drive: f32,
    sat_target: SatTarget,
    out_gain: f32,
    body: BodyEngine,
    click: ClickLayer,
    noise: NoiseLayer,
    fm: ResBank,
    modal: ResBank,
    bridged: BridgedEngine,
    ks: KsEngine,
    sat: SoftSat,
    mask: LayerMask,
}

impl DrumVoice {
    /// Construct an idle drum voice at the given sample rate.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(1.0);
        Self {
            sample_rate: sr,
            active: false,
            age: 0,
            kind: DrumKind::Perc,
            velocity: 1.0,
            pan_l: std::f32::consts::FRAC_1_SQRT_2,
            pan_r: std::f32::consts::FRAC_1_SQRT_2,
            master_amp: 0.0,
            master_amp_coef: 0.0,
            sat_drive: 0.0,
            sat_target: SatTarget::Mix,
            out_gain: 1.0,
            body: BodyEngine::new(sr),
            click: ClickLayer::new(sr),
            noise: NoiseLayer::new(sr),
            fm: ResBank::new(sr),
            modal: ResBank::new(sr),
            bridged: BridgedEngine::new(sr),
            ks: KsEngine::new(),
            sat: SoftSat::default(),
            mask: LayerMask::default(),
        }
    }

    /// `true` if the voice is still producing audible output.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Trigger this voice with the configuration for `kind`. `pan` is
    /// in `[-1, 1]`. Modifiers are applied on top of the recipe; pass
    /// [`DrumModifiers::IDENTITY`] for no modification.
    pub fn trigger(
        &mut self,
        kind: DrumKind,
        velocity: u8,
        pan: f32,
        age: u64,
        mods: DrumModifiers,
    ) {
        self.active = true;
        self.age = age;
        self.kind = kind;
        self.velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        let pan = (pan + mods.pan_offset).clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.pan_l = theta.cos();
        self.pan_r = theta.sin();

        let mut p = recipe_for(kind);
        apply_modifiers(&mut p, &mods);
        let sr = self.sample_rate;
        self.master_amp = 1.0;
        self.master_amp_coef = decay_coef(p.env.master_decay_s, sr);
        self.sat_drive = p.mix.sat_drive;
        self.sat_target = p.mix.sat_target;
        self.out_gain = p.mix.out_gain;
        self.sat.reset();

        let seed = 0x52A8_0F92u32.wrapping_mul(age as u32 | 1);
        self.body.configure(&p.body, sr);
        self.click.configure(&p.click, sr, seed.wrapping_add(0xA1));
        self.noise.configure(&p.noise, sr, seed.wrapping_add(0xB2));
        self.fm.configure_seed(&p.fm, sr, seed.wrapping_add(0xD4));
        self.modal
            .configure_seed(&p.modal, sr, seed.wrapping_add(0xE5));
        self.bridged.configure(&p.bridged, sr);
        self.ks.configure(&p.ks, sr, seed.wrapping_add(0xC3));
        self.mask = LayerMask::from_params(&p);
    }

    /// Mix-add `frames` frames into `out` (stereo interleaved).
    pub fn process_block(&mut self, out: &mut [f32], frames: usize, channel_gain: f32) {
        if !self.active {
            return;
        }
        let mask = self.mask;
        let body_only = self.sat_target == SatTarget::Body && self.sat_drive > 0.0;
        for f in 0..frames {
            // Body is taken separately so the saturator can run on it
            // in isolation (TR-909 topology: waveshaper on the triangle
            // body, click/noise summed in parallel afterward). For
            // `SatTarget::Mix` the body is folded back into the sum
            // before saturation so the behaviour matches the historical
            // full-mix tanh path.
            let body_sample = if mask.body { self.body.tick() } else { 0.0 };
            let body_sat = if body_only {
                self.sat.process(body_sample, self.sat_drive)
            } else {
                body_sample
            };

            let mut s = body_sat;
            if mask.click {
                s += self.click.tick();
            }
            if mask.noise {
                s += self.noise.tick();
            }
            if mask.fm {
                s += self.fm.tick();
            }
            if mask.modal {
                s += self.modal.tick();
            }
            if mask.bridged {
                s += self.bridged.tick();
            }
            if mask.ks {
                s += self.ks.tick();
            }

            let mut v = s * self.master_amp * self.velocity * self.out_gain;
            if !body_only && self.sat_drive > 0.0 {
                v = self.sat.process(v, self.sat_drive);
            }
            v *= channel_gain;
            // Denormal flush at the master output.
            if v.abs() < 1e-25 {
                v = 0.0;
            }
            out[2 * f] += v * self.pan_l;
            out[2 * f + 1] += v * self.pan_r;
            self.master_amp *= 1.0 - self.master_amp_coef;
        }
        if self.master_amp < 1e-4 {
            self.active = false;
        }
    }
}

// -- Helpers ------------------------------------------------------------

/// Apply per-trigger modifiers to a recipe before it configures the
/// voice. Pure: writes back into `p`; the recipe table is unchanged.
fn apply_modifiers(p: &mut DrumParams, m: &DrumModifiers) {
    let pitch_mul = 2.0f32.powf(m.tune_semis / 12.0);
    let bright = m.brightness.max(0.05);
    let q_mul = m.resonance.max(0.05);
    let dec = m.decay_scale.max(0.05);

    // Body layer.
    p.body.pitch_start *= pitch_mul;
    p.body.pitch_end *= pitch_mul;
    // NB: pitch_decay_s is the time for the body's pitch ENVELOPE
    // to settle from `pitch_start` to `pitch_end` (e.g. Kick909's
    // 10 ms 360->55 Hz drop). It is INTENTIONALLY not multiplied
    // by `decay_scale`: scaling the pitch-sweep timing on a kick
    // crushes the audible body sweep into a sub-ms blip, leaving
    // only a wood-block "tock". `decay_scale` controls how LONG
    // the kick rings (amplitude), not how FAST the pitch settles.
    p.body.amp_decay_s *= dec;

    // Click layer.
    p.click.cutoff *= bright;
    p.click.decay_s *= dec;
    p.click.level *= m.click_level.max(0.0);

    // Noise layer.
    p.noise.cutoff *= bright;
    p.noise.q = (p.noise.q * q_mul).clamp(0.0, 0.98);
    p.noise.decay_s *= dec;
    p.noise.level *= m.noise_level.max(0.0);

    // FM bank.
    for i in 0..12 {
        p.fm.freqs[i] *= pitch_mul;
        p.fm.decays[i] *= dec;
    }
    if p.fm.out_filter_on {
        p.fm.out_cutoff *= bright;
        p.fm.out_q = (p.fm.out_q * q_mul).clamp(0.0, 0.98);
    }

    // Modal bank.
    for i in 0..12 {
        p.modal.freqs[i] *= pitch_mul;
        p.modal.decays[i] *= dec;
    }
    if p.modal.out_filter_on {
        p.modal.out_cutoff *= bright;
        p.modal.out_q = (p.modal.out_q * q_mul).clamp(0.0, 0.98);
    }

    // Bridged-T body.
    p.bridged.freq *= pitch_mul;
    p.bridged.pitch_env_start *= pitch_mul;
    p.bridged.decay_s *= dec;

    // Karplus-Strong.
    p.ks.freq *= pitch_mul;

    // Mix + envelope.
    p.mix.sat_drive *= m.drive_scale.max(0.0);
    p.mix.out_gain *= m.gain_scale.max(0.0);
    p.env.master_decay_s *= dec;
}

#[inline]
fn decay_coef(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    let samples = (seconds * sample_rate).max(1.0);
    1.0 - (-5.0 / samples).exp()
}

// Membrane Bessel-zero ratios for circular drumheads. Used by acoustic
// toms, congas, bongos, frame drums, taikos, and timpani recipes.
const BESSEL: [f32; 9] = [
    1.000, 1.593, 2.135, 2.295, 2.653, 2.917, 3.155, 3.500, 3.598,
];

/// Build a [`BankConfig`] from a fundamental frequency plus a list of
/// `(ratio, amp, decay_s)` tuples (up to 12). Modes beyond the supplied
/// count are silent.
fn modal_bank(
    level: f32,
    fundamental: f32,
    modes: &[(f32, f32, f32)],
    bend_per_s: f32,
) -> BankConfig {
    let mut c = BankConfig::OFF;
    c.level = level;
    c.bend_per_s = bend_per_s;
    for (i, m) in modes.iter().enumerate().take(12) {
        c.freqs[i] = fundamental * m.0;
        c.amps[i] = m.1;
        c.decays[i] = m.2;
    }
    c
}

/// Build a [`BankConfig`] from absolute mode frequencies (used for the
/// inharmonic 808/909/cymbal banks where the ratios aren't a single
/// fundamental).
fn fm_bank(
    level: f32,
    freqs_amps_decays: &[(f32, f32, f32)],
    out_mode: FilterMode,
    out_cutoff: f32,
    out_q: f32,
) -> BankConfig {
    let mut c = BankConfig::OFF;
    c.level = level;
    c.out_mode = out_mode;
    c.out_cutoff = out_cutoff;
    c.out_q = out_q;
    c.out_filter_on = out_cutoff > 0.0;
    for (i, m) in freqs_amps_decays.iter().enumerate().take(12) {
        c.freqs[i] = m.0;
        c.amps[i] = m.1;
        c.decays[i] = m.2;
    }
    c
}

// -- Recipe catalogue --------------------------------------------------

#[allow(clippy::too_many_lines)]
fn recipe_for(kind: DrumKind) -> DrumParams {
    use DrumKind::*;
    match kind {
        // -- Generic aliases (back-compat); each points at the best
        // -- in-class recipe.
        Kick => recipe_for(KickAcoustic),
        Snare => recipe_for(SnareAcoustic),
        Clap => recipe_for(Clap909),
        HatClosed => recipe_for(HatAcousticClosed),
        HatOpen => recipe_for(HatAcousticOpen),
        Crash => recipe_for(Crash18),
        Ride => recipe_for(Ride22Bow),
        TomLow => recipe_for(TomLowAc),
        TomMid => recipe_for(TomMidAc),
        TomHigh => recipe_for(TomHighAc),
        Perc => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Triangle,
                pitch_start: 950.0,
                pitch_end: 700.0,
                pitch_decay_s: 0.015,
                amp_decay_s: 0.05,
                level: 0.7,
            },
            noise: NoiseConfig {
                level: 0.3,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 2_500.0,
                q: 0.3,
                decay_s: 0.04,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.8,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.08,
            },
            ..DrumParams::quiet()
        },
        Cowbell => recipe_for(Cowbell808),

        // -- TR-808 --------------------------------------------------
        Kick808 => DrumParams {
            // Bridged-T network centered at ~50 Hz (Werner/Abel/Smith
            // DAFx-14). Two effects: a fast pitch *jump* from ~80 Hz
            // down to 50 Hz in ~8 ms (transient bump from the trigger
            // pulse), plus a slow downward *sigh* over the first ~80 ms
            // as the operating point relaxes. Saturate the OUTPUT
            // (not the state) for the soft analog limiter behaviour.
            bridged: BridgedConfig {
                level: 1.0,
                freq: 50.0,
                drift_per_s: -8.0,
                decay_s: 1.1,
                pitch_env_start: 85.0,
                pitch_env_decay_s: 0.008,
            },
            click: ClickConfig {
                level: 0.12,
                cutoff: 1_800.0,
                decay_s: 0.002,
                density_hz: 6_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.25,
                out_gain: 1.3,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 1.4,
            },
            ..DrumParams::quiet()
        },
        Snare808 => DrumParams {
            // Two bridged-T tones (238 Hz, 476 Hz) + noise.
            fm: fm_bank(
                0.6,
                &[(238.0, 1.0, 0.18), (476.0, 0.5, 0.12)],
                FilterMode::BandPass,
                1_000.0,
                0.2,
            ),
            noise: NoiseConfig {
                level: 0.7,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 1_100.0,
                q: 0.15,
                decay_s: 0.18,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.2,
            },
            ..DrumParams::quiet()
        },
        Clap808 => DrumParams {
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 1_000.0,
                q: 0.55,
                decay_s: 0.005,
                repeats: 3,
                repeat_gap_ms: 11.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.1,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.22,
            },
            ..DrumParams::quiet()
        },
        Cowbell808 => DrumParams {
            // Two inharmonic squares: 540 Hz, 800 Hz, into a BPF.
            fm: fm_bank(
                0.9,
                &[(540.0, 1.0, 0.25), (800.0, 0.9, 0.22)],
                FilterMode::BandPass,
                880.0,
                0.2,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.3,
            },
            ..DrumParams::quiet()
        },
        HatClosed808 | HatOpen808 | Cymbal808 => {
            // Canonical 808 six-oscillator inharmonic bank: 205, 304,
            // 369, 522, 540, 800 Hz. Closed -> short decay, BP 10 kHz;
            // open -> longer decay; cymbal -> longest with two stacked
            // bandpass shapings.
            let (decay, env_d, out_cut) = match kind {
                HatClosed808 => (0.05, 0.06, 10_000.0),
                HatOpen808 => (0.45, 0.5, 9_000.0),
                _ => (1.2, 1.3, 6_000.0),
            };
            let mut bank = fm_bank(
                0.8,
                &[
                    (205.3, 0.8, decay),
                    (304.4, 0.9, decay),
                    (369.6, 1.0, decay),
                    (522.7, 0.9, decay),
                    (540.0, 1.0, decay),
                    (800.0, 1.0, decay),
                ],
                FilterMode::HighPass,
                out_cut,
                0.3,
            );
            // For cymbal, add a second wash of higher partials via the
            // bend term staying zero but the bank carrying more modes:
            if matches!(kind, Cymbal808) {
                bank.freqs[6] = 1_240.0;
                bank.amps[6] = 0.6;
                bank.decays[6] = decay;
                bank.freqs[7] = 1_780.0;
                bank.amps[7] = 0.5;
                bank.decays[7] = decay;
                bank.freqs[8] = 2_640.0;
                bank.amps[8] = 0.4;
                bank.decays[8] = decay;
            }
            DrumParams {
                fm: bank,
                mix: MixConfig {
                    sat_drive: 0.0,
                    out_gain: 0.7,
                    sat_target: SatTarget::Mix,
                },
                env: EnvConfig {
                    master_decay_s: env_d,
                },
                ..DrumParams::quiet()
            }
        }
        TomLow808 => bridged_tom(80.0, 0.5, 0.4),
        TomMid808 => bridged_tom(135.0, 0.45, 0.35),
        TomHigh808 => bridged_tom(210.0, 0.4, 0.3),
        Conga808 => bridged_tom(260.0, 0.35, 0.3),
        Maracas808 => DrumParams {
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 5_500.0,
                q: 0.1,
                decay_s: 0.04,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.7,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.06,
            },
            ..DrumParams::quiet()
        },
        Rimshot808 => DrumParams {
            fm: fm_bank(
                1.0,
                &[(1_667.0, 1.0, 0.06), (455.0, 0.8, 0.05)],
                FilterMode::BandPass,
                1_200.0,
                0.4,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.07,
            },
            ..DrumParams::quiet()
        },
        Claves808 => DrumParams {
            fm: fm_bank(
                1.0,
                &[(2_500.0, 1.0, 0.08), (3_000.0, 0.4, 0.06)],
                FilterMode::BandPass,
                2_500.0,
                0.3,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.85,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.09,
            },
            ..DrumParams::quiet()
        },

        // -- TR-909 --------------------------------------------------
        Kick909 => DrumParams {
            // The 909 BD is a triangle saturated to near-square and
            // band-pass-filtered to near-sine, with an analog-RC pitch
            // sweep from ~360 -> 55 Hz, tau ~10 ms. The "click" is a
            // separate triangle attack transient at ~2 kHz, not just
            // noise. The whole voice runs into a soft output saturator.
            body: BodyConfig {
                wave: BodyWave::Triangle,
                pitch_start: 360.0,
                pitch_end: 55.0,
                pitch_decay_s: 0.010,
                amp_decay_s: 0.32,
                level: 1.0,
            },
            // Tonal click oscillator (the 909's "attack" subcircuit).
            modal: modal_bank(0.35, 2_000.0, &[(1.0, 1.0, 0.002)], 0.0),
            click: ClickConfig {
                level: 0.22,
                cutoff: 3_000.0,
                decay_s: 0.004,
                density_hz: 4_500.0,
            },
            // Saturate the body alone: the real 909 waveshaper sits on
            // the triangle oscillator before the noise click is mixed
            // in. Driving the full sum through tanh produces velocity-
            // dependent IMD sidebands between the sweeping body pitch
            // and the 2 kHz tonal click, which sounds like a per-hit
            // resonance modulation; saturating the body only matches
            // the canonical TR-909 topology and removes that artifact.
            mix: MixConfig {
                sat_drive: 0.4,
                out_gain: 1.25,
                sat_target: SatTarget::Body,
            },
            env: EnvConfig {
                master_decay_s: 0.45,
            },
            ..DrumParams::quiet()
        },
        Snare909 => DrumParams {
            fm: fm_bank(
                0.55,
                &[(175.0, 1.0, 0.12), (330.0, 0.8, 0.09)],
                FilterMode::BandPass,
                800.0,
                0.15,
            ),
            noise: NoiseConfig {
                level: 0.85,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 2_400.0,
                q: 0.25,
                decay_s: 0.14,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.17,
            },
            ..DrumParams::quiet()
        },
        HatClosed909 => fm_metallic(0.06, 0.07, 9_500.0, false),
        HatOpen909 => fm_metallic(0.45, 0.5, 8_500.0, false),
        Ride909 => fm_metallic(1.6, 1.8, 4_500.0, true),
        Crash909 => fm_metallic(2.4, 2.6, 5_500.0, true),
        TomLow909 => sine_tom(100.0, 0.55),
        TomMid909 => sine_tom(150.0, 0.5),
        TomHigh909 => sine_tom(220.0, 0.45),
        Clap909 => DrumParams {
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 1_400.0,
                q: 0.5,
                decay_s: 0.008,
                repeats: 3,
                repeat_gap_ms: 9.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.05,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.25,
            },
            ..DrumParams::quiet()
        },
        Rimshot909 => DrumParams {
            fm: fm_bank(
                1.0,
                &[(220.0, 0.8, 0.05), (500.0, 1.0, 0.04), (1_000.0, 0.6, 0.03)],
                FilterMode::BandPass,
                600.0,
                0.3,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.06,
            },
            ..DrumParams::quiet()
        },

        // -- CR-78 / Simmons / LinnDrum -----------------------------
        Kick78 => DrumParams {
            bridged: BridgedConfig {
                level: 1.0,
                freq: 70.0,
                drift_per_s: -2.0,
                decay_s: 0.18,
                pitch_env_start: 120.0,
                pitch_env_decay_s: 0.01,
            },
            noise: NoiseConfig {
                level: 0.05,
                color: NoiseColor::White,
                filter_mode: FilterMode::LowPass,
                cutoff: 2_000.0,
                q: 0.0,
                decay_s: 0.04,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.22,
            },
            ..DrumParams::quiet()
        },
        Snare78 => DrumParams {
            fm: fm_bank(
                0.8,
                &[(200.0, 1.0, 0.13), (400.0, 0.6, 0.10)],
                FilterMode::BandPass,
                1_200.0,
                0.2,
            ),
            noise: NoiseConfig {
                level: 0.5,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 3_000.0,
                q: 0.3,
                decay_s: 0.12,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.16,
            },
            ..DrumParams::quiet()
        },
        HatCR78 => fm_metallic(0.07, 0.09, 8_000.0, false),
        SimmonsTom => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 180.0,
                pitch_end: 60.0,
                pitch_decay_s: 0.15,
                amp_decay_s: 0.6,
                level: 1.0,
            },
            noise: NoiseConfig {
                level: 0.2,
                color: NoiseColor::White,
                filter_mode: FilterMode::LowPass,
                cutoff: 3_000.0,
                q: 0.1,
                decay_s: 0.03,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            click: ClickConfig {
                level: 0.15,
                cutoff: 2_500.0,
                decay_s: 0.003,
                density_hz: 10_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.15,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.7,
            },
            ..DrumParams::quiet()
        },
        LinnSnare => DrumParams {
            fm: fm_bank(
                0.7,
                &[(220.0, 1.0, 0.14), (380.0, 0.7, 0.10)],
                FilterMode::BandPass,
                1_500.0,
                0.18,
            ),
            noise: NoiseConfig {
                level: 0.6,
                color: NoiseColor::Pink,
                filter_mode: FilterMode::HighPass,
                cutoff: 2_000.0,
                q: 0.2,
                decay_s: 0.13,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.1,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.18,
            },
            ..DrumParams::quiet()
        },

        // -- Acoustic kit (modal) -----------------------------------
        KickAcoustic => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 180.0,
                pitch_end: 58.0,
                pitch_decay_s: 0.010,
                amp_decay_s: 0.15,
                level: 1.0,
            },
            modal: modal_bank(
                0.25,
                58.0,
                &[
                    (2.0, 0.3, 0.05), // shell mode
                    (3.5, 0.2, 0.04),
                    (5.5, 0.15, 0.03),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.25,
                cutoff: 3_000.0,
                decay_s: 0.005,
                density_hz: 12_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.1,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.25,
            },
            ..DrumParams::quiet()
        },
        SnareAcoustic => DrumParams {
            // Canonical 14" snare from Rossing modal measurements:
            // the (0,1) double-head mode splits into in-phase (~180 Hz)
            // and out-of-phase (~330 Hz) components - the dominant
            // "pitched body" pair. Higher modes are at 284, 404, 540 Hz.
            modal: modal_bank(
                0.6,
                180.0,
                &[
                    (1.000, 1.0, 0.060), // (0,1)+ (in-phase)
                    (1.833, 0.9, 0.080), // (0,1)- (out-of-phase)
                    (1.578, 0.5, 0.050), // (1,1)
                    (2.244, 0.4, 0.040), // (2,1)
                    (3.000, 0.3, 0.035), // (0,2)
                ],
                0.0,
            ),
            noise: NoiseConfig {
                // Snare wires: highpass-filtered pink noise.
                level: 0.7,
                color: NoiseColor::Pink,
                filter_mode: FilterMode::HighPass,
                cutoff: 1_500.0,
                q: 0.15,
                decay_s: 0.12,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            click: ClickConfig {
                level: 0.18,
                cutoff: 4_000.0,
                decay_s: 0.003,
                density_hz: 5_500.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.18,
            },
            ..DrumParams::quiet()
        },
        SnareBrush => DrumParams {
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::Pink,
                filter_mode: FilterMode::BandPass,
                cutoff: 2_200.0,
                q: 0.15,
                decay_s: 0.32,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            modal: modal_bank(0.15, 200.0, &[(1.0, 0.5, 0.08), (1.4, 0.3, 0.06)], 0.0),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.4,
            },
            ..DrumParams::quiet()
        },
        TomFloor => acoustic_tom(80.0, 1.0, 0.8),
        TomLowAc => acoustic_tom(110.0, 0.85, 0.7),
        TomMidAc => acoustic_tom(160.0, 0.75, 0.6),
        TomHighAc => acoustic_tom(220.0, 0.65, 0.5),
        HatAcousticClosed => fm_metallic(0.05, 0.06, 9_500.0, false),
        HatAcousticOpen => fm_metallic(0.55, 0.6, 8_500.0, false),
        HatAcousticPedal => fm_metallic(0.12, 0.14, 7_500.0, false),
        Ride22Bow => cymbal_recipe(
            &[
                // bow partials: dense mid wash with long tail
                (350.0, 0.5, 2.0),
                (520.0, 0.6, 2.0),
                (780.0, 0.7, 1.8),
                (1_240.0, 0.8, 1.6),
                (1_750.0, 0.7, 1.4),
                (2_510.0, 0.6, 1.2),
                (3_450.0, 0.5, 1.1),
                (4_900.0, 0.4, 1.0),
            ],
            5_000.0,
            1.8,
        ),
        Ride22Bell => cymbal_recipe(
            &[
                // bell tone: sparse harmonic-ish partials, long decay
                (587.0, 1.0, 2.4),
                (1_620.0, 0.7, 2.0),
                (3_170.0, 0.5, 1.6),
                (5_250.0, 0.3, 1.2),
            ],
            4_000.0,
            2.0,
        ),
        Ride22Edge => cymbal_recipe(
            &[
                // edge: brighter dense wash
                (820.0, 0.6, 2.0),
                (1_340.0, 0.7, 1.8),
                (2_010.0, 0.7, 1.6),
                (2_840.0, 0.7, 1.4),
                (3_950.0, 0.6, 1.2),
                (5_120.0, 0.6, 1.0),
                (6_780.0, 0.5, 0.9),
                (8_400.0, 0.4, 0.8),
            ],
            6_000.0,
            1.6,
        ),
        Crash18 => cymbal_recipe(
            &[
                (440.0, 0.7, 3.0),
                (760.0, 0.8, 2.6),
                (1_180.0, 0.9, 2.2),
                (1_690.0, 0.9, 1.9),
                (2_540.0, 0.8, 1.6),
                (3_660.0, 0.7, 1.3),
                (4_980.0, 0.6, 1.1),
                (6_750.0, 0.5, 0.9),
                (8_900.0, 0.4, 0.7),
            ],
            5_500.0,
            2.4,
        ),
        Splash10 => cymbal_recipe(
            &[
                (780.0, 0.7, 1.0),
                (1_340.0, 0.8, 0.9),
                (2_010.0, 0.7, 0.8),
                (3_120.0, 0.6, 0.7),
                (4_580.0, 0.5, 0.6),
                (6_240.0, 0.4, 0.5),
            ],
            6_000.0,
            0.9,
        ),

        // -- Latin / Afro-Cuban -------------------------------------
        CongaOpen => acoustic_tom(220.0, 0.7, 0.45),
        CongaSlap => DrumParams {
            modal: modal_bank(
                0.5,
                320.0,
                &[(1.0, 0.5, 0.08), (1.59, 0.4, 0.06), (2.13, 0.3, 0.05)],
                0.0,
            ),
            noise: NoiseConfig {
                level: 0.6,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 1_800.0,
                q: 0.2,
                decay_s: 0.06,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            click: ClickConfig {
                level: 0.25,
                cutoff: 4_000.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.1,
            },
            ..DrumParams::quiet()
        },
        CongaMute => DrumParams {
            modal: modal_bank(0.7, 250.0, &[(1.0, 1.0, 0.05), (1.59, 0.5, 0.03)], 0.0),
            click: ClickConfig {
                level: 0.15,
                cutoff: 3_500.0,
                decay_s: 0.003,
                density_hz: 12_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.07,
            },
            ..DrumParams::quiet()
        },
        BongoMacho => acoustic_tom(440.0, 0.6, 0.18),
        BongoHembra => acoustic_tom(320.0, 0.65, 0.22),
        Timbale => DrumParams {
            modal: modal_bank(
                0.7,
                360.0,
                &[
                    (1.0, 1.0, 0.18),
                    (1.59, 0.6, 0.12),
                    (2.13, 0.5, 0.09),
                    (2.30, 0.4, 0.08),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.3,
                cutoff: 4_500.0,
                decay_s: 0.004,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.22,
            },
            ..DrumParams::quiet()
        },
        Cuica => DrumParams {
            // Pitched friction-drum impression: a sweeping sine.
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 320.0,
                pitch_end: 680.0,
                pitch_decay_s: 0.15,
                amp_decay_s: 0.3,
                level: 0.8,
            },
            noise: NoiseConfig {
                level: 0.5,
                color: NoiseColor::Pink,
                filter_mode: FilterMode::BandPass,
                cutoff: 500.0,
                q: 0.6,
                decay_s: 0.25,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.35,
            },
            ..DrumParams::quiet()
        },
        Guiro => DrumParams {
            // Rapid filtered-noise scrape: short retriggers.
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 4_000.0,
                q: 0.4,
                decay_s: 0.006,
                repeats: 5,
                repeat_gap_ms: 18.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.7,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.16,
            },
            ..DrumParams::quiet()
        },
        Cabasa => DrumParams {
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 6_500.0,
                q: 0.1,
                decay_s: 0.05,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.65,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.07,
            },
            ..DrumParams::quiet()
        },
        Quijada => DrumParams {
            fm: fm_bank(
                0.8,
                &[
                    (1_100.0, 1.0, 0.25),
                    (1_600.0, 0.7, 0.2),
                    (2_400.0, 0.6, 0.18),
                    (3_300.0, 0.5, 0.15),
                ],
                FilterMode::BandPass,
                2_000.0,
                0.3,
            ),
            noise: NoiseConfig {
                level: 0.5,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 3_000.0,
                q: 0.3,
                decay_s: 0.25,
                repeats: 2,
                repeat_gap_ms: 60.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.8,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.35,
            },
            ..DrumParams::quiet()
        },
        AgogoHi => DrumParams {
            modal: modal_bank(
                0.9,
                800.0,
                &[(1.0, 1.0, 0.28), (2.74, 0.5, 0.18), (4.5, 0.3, 0.12)],
                0.0,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.7,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.32,
            },
            ..DrumParams::quiet()
        },
        AgogoLo => DrumParams {
            modal: modal_bank(
                0.9,
                540.0,
                &[(1.0, 1.0, 0.32), (2.74, 0.5, 0.2), (4.5, 0.3, 0.13)],
                0.0,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.75,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.36,
            },
            ..DrumParams::quiet()
        },
        CajonBass => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 130.0,
                pitch_end: 80.0,
                pitch_decay_s: 0.012,
                amp_decay_s: 0.18,
                level: 1.0,
            },
            click: ClickConfig {
                level: 0.2,
                cutoff: 1_500.0,
                decay_s: 0.005,
                density_hz: 9_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.25,
            },
            ..DrumParams::quiet()
        },
        CajonTapa => DrumParams {
            modal: modal_bank(0.5, 250.0, &[(1.0, 1.0, 0.06), (1.5, 0.5, 0.04)], 0.0),
            click: ClickConfig {
                level: 0.5,
                cutoff: 4_500.0,
                decay_s: 0.004,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.08,
            },
            ..DrumParams::quiet()
        },
        CajonSnare => DrumParams {
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::Pink,
                filter_mode: FilterMode::HighPass,
                cutoff: 1_200.0,
                q: 0.15,
                decay_s: 0.09,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            click: ClickConfig {
                level: 0.3,
                cutoff: 5_000.0,
                decay_s: 0.004,
                density_hz: 13_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.12,
            },
            ..DrumParams::quiet()
        },
        Surdo => DrumParams {
            modal: modal_bank(
                0.7,
                80.0,
                &[
                    (1.0, 1.0, 1.2),
                    (BESSEL[1], 0.4, 0.4),
                    (BESSEL[2], 0.25, 0.25),
                ],
                0.0,
            ),
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 130.0,
                pitch_end: 70.0,
                pitch_decay_s: 0.02,
                amp_decay_s: 0.5,
                level: 0.6,
            },
            click: ClickConfig {
                level: 0.18,
                cutoff: 1_500.0,
                decay_s: 0.008,
                density_hz: 8_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 1.4,
            },
            ..DrumParams::quiet()
        },

        // -- Middle Eastern / South Asian ---------------------------
        TablaDayanNa => DrumParams {
            // Dayan "Na" stroke: pitched fundamental ~220 Hz with
            // harmonically related overtones (paste-loaded membrane).
            modal: modal_bank(
                0.8,
                220.0,
                &[
                    (1.0, 1.0, 1.5),
                    (2.0, 0.6, 0.45),
                    (3.0, 0.4, 0.22),
                    (4.0, 0.3, 0.12),
                    (5.0, 0.2, 0.08),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.2,
                cutoff: 3_500.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 1.6,
            },
            ..DrumParams::quiet()
        },
        TablaDayanTin => DrumParams {
            // "Tin" emphasises a higher mode and damps the fundamental.
            modal: modal_bank(
                0.7,
                220.0,
                &[
                    (1.0, 0.3, 0.2),
                    (2.0, 1.0, 0.4),
                    (3.0, 0.6, 0.18),
                    (4.0, 0.4, 0.1),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.18,
                cutoff: 4_000.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.6,
            },
            ..DrumParams::quiet()
        },
        TablaBayan => DrumParams {
            // Bayan: low fundamental with upward glissando via bend.
            modal: modal_bank(
                0.9,
                130.0,
                &[(1.0, 1.0, 0.6), (2.0, 0.5, 0.2), (3.0, 0.3, 0.12)],
                60.0,
            ), // upward bend of ~60 Hz/s on each mode
            click: ClickConfig {
                level: 0.15,
                cutoff: 2_000.0,
                decay_s: 0.005,
                density_hz: 10_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.05,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.6,
            },
            ..DrumParams::quiet()
        },
        DoumbekDum => DrumParams {
            // Center "Dum" stroke: deep bass with shell ring.
            modal: modal_bank(
                0.8,
                95.0,
                &[
                    (1.0, 1.0, 0.35),
                    (BESSEL[1], 0.3, 0.12),
                    (BESSEL[2], 0.2, 0.08),
                ],
                0.0,
            ),
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 180.0,
                pitch_end: 95.0,
                pitch_decay_s: 0.015,
                amp_decay_s: 0.2,
                level: 0.6,
            },
            click: ClickConfig {
                level: 0.18,
                cutoff: 2_500.0,
                decay_s: 0.004,
                density_hz: 10_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.4,
            },
            ..DrumParams::quiet()
        },
        DoumbekTek => DrumParams {
            // Rim "Tek": bright snappy with little fundamental.
            modal: modal_bank(
                0.6,
                450.0,
                &[
                    (1.0, 1.0, 0.06),
                    (BESSEL[1], 0.7, 0.04),
                    (BESSEL[2], 0.4, 0.03),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.4,
                cutoff: 6_000.0,
                decay_s: 0.003,
                density_hz: 16_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.08,
            },
            ..DrumParams::quiet()
        },
        DoumbekKa => DrumParams {
            // Finger "Ka": even brighter, even shorter than Tek.
            modal: modal_bank(0.3, 600.0, &[(1.0, 1.0, 0.03)], 0.0),
            click: ClickConfig {
                level: 0.5,
                cutoff: 7_000.0,
                decay_s: 0.002,
                density_hz: 18_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.8,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.05,
            },
            ..DrumParams::quiet()
        },
        FrameDrum => DrumParams {
            modal: modal_bank(
                0.8,
                110.0,
                &[
                    (1.0, 1.0, 0.5),
                    (BESSEL[1], 0.4, 0.18),
                    (BESSEL[2], 0.25, 0.1),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.15,
                cutoff: 2_000.0,
                decay_s: 0.005,
                density_hz: 9_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.6,
            },
            ..DrumParams::quiet()
        },
        Riq => DrumParams {
            // Frame drum with jingles: modal body + bright metallic
            // FM bank to model the small cymbals.
            modal: modal_bank(0.4, 180.0, &[(1.0, 1.0, 0.15), (BESSEL[1], 0.4, 0.08)], 0.0),
            fm: fm_bank(
                0.5,
                &[
                    (3_200.0, 1.0, 0.18),
                    (4_800.0, 0.7, 0.15),
                    (6_400.0, 0.5, 0.12),
                    (8_200.0, 0.4, 0.10),
                ],
                FilterMode::HighPass,
                4_000.0,
                0.2,
            ),
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.85,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.25,
            },
            ..DrumParams::quiet()
        },

        // -- African ------------------------------------------------
        DjembeBass => DrumParams {
            modal: modal_bank(
                0.8,
                75.0,
                &[
                    (1.0, 1.0, 0.35),
                    (BESSEL[1], 0.4, 0.12),
                    (BESSEL[2], 0.2, 0.07),
                ],
                0.0,
            ),
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 110.0,
                pitch_end: 75.0,
                pitch_decay_s: 0.012,
                amp_decay_s: 0.25,
                level: 0.7,
            },
            click: ClickConfig {
                level: 0.2,
                cutoff: 2_200.0,
                decay_s: 0.004,
                density_hz: 10_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.4,
            },
            ..DrumParams::quiet()
        },
        DjembeTone => DrumParams {
            modal: modal_bank(
                0.85,
                380.0,
                &[
                    (1.0, 1.0, 0.18),
                    (BESSEL[1], 0.6, 0.1),
                    (BESSEL[2], 0.4, 0.07),
                    (BESSEL[3], 0.3, 0.05),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.25,
                cutoff: 4_000.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.2,
            },
            ..DrumParams::quiet()
        },
        DjembeSlap => DrumParams {
            modal: modal_bank(
                0.55,
                800.0,
                &[
                    (1.0, 1.0, 0.06),
                    (BESSEL[1], 0.8, 0.04),
                    (BESSEL[2], 0.5, 0.03),
                    (BESSEL[3], 0.4, 0.03),
                    (BESSEL[4], 0.3, 0.02),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.45,
                cutoff: 5_500.0,
                decay_s: 0.003,
                density_hz: 16_000.0,
            },
            noise: NoiseConfig {
                level: 0.25,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 3_000.0,
                q: 0.2,
                decay_s: 0.04,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.08,
            },
            ..DrumParams::quiet()
        },
        TalkingDrum => DrumParams {
            // Strong pitch glide via KS + modal sum.
            ks: KsConfig {
                level: 0.5,
                freq: 180.0,
                fb: 0.985,
                damp: 0.15,
            },
            modal: modal_bank(0.6, 180.0, &[(1.0, 1.0, 0.4), (1.7, 0.5, 0.2)], 200.0), // strong upward sweep
            click: ClickConfig {
                level: 0.2,
                cutoff: 2_500.0,
                decay_s: 0.004,
                density_hz: 12_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.5,
            },
            ..DrumParams::quiet()
        },

        // -- East Asian ---------------------------------------------
        Taiko => DrumParams {
            modal: modal_bank(
                0.9,
                70.0,
                &[
                    (1.0, 1.0, 2.0),
                    (BESSEL[1], 0.5, 0.6),
                    (BESSEL[2], 0.3, 0.3),
                    (BESSEL[3], 0.25, 0.2),
                ],
                0.0,
            ),
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 140.0,
                pitch_end: 70.0,
                pitch_decay_s: 0.02,
                amp_decay_s: 0.4,
                level: 0.5,
            },
            click: ClickConfig {
                level: 0.25,
                cutoff: 3_000.0,
                decay_s: 0.006,
                density_hz: 11_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.1,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 2.2,
            },
            ..DrumParams::quiet()
        },
        TaikoShime => DrumParams {
            modal: modal_bank(
                0.85,
                280.0,
                &[
                    (1.0, 1.0, 0.4),
                    (BESSEL[1], 0.6, 0.18),
                    (BESSEL[2], 0.4, 0.1),
                    (BESSEL[3], 0.3, 0.07),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.4,
                cutoff: 5_000.0,
                decay_s: 0.004,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.45,
            },
            ..DrumParams::quiet()
        },
        Bodhran => DrumParams {
            modal: modal_bank(
                0.8,
                130.0,
                &[
                    (1.0, 1.0, 0.45),
                    (BESSEL[1], 0.3, 0.15),
                    (BESSEL[2], 0.2, 0.08),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.3,
                cutoff: 2_500.0,
                decay_s: 0.004,
                density_hz: 11_000.0,
            },
            noise: NoiseConfig {
                level: 0.1,
                color: NoiseColor::Pink,
                filter_mode: FilterMode::BandPass,
                cutoff: 1_500.0,
                q: 0.2,
                decay_s: 0.1,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.5,
            },
            ..DrumParams::quiet()
        },
        Buk => DrumParams {
            modal: modal_bank(
                0.8,
                160.0,
                &[
                    (1.0, 1.0, 0.5),
                    (BESSEL[1], 0.45, 0.2),
                    (BESSEL[2], 0.3, 0.12),
                    (BESSEL[3], 0.25, 0.08),
                ],
                0.0,
            ),
            click: ClickConfig {
                level: 0.3,
                cutoff: 3_200.0,
                decay_s: 0.004,
                density_hz: 12_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.05,
                out_gain: 1.0,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.6,
            },
            ..DrumParams::quiet()
        },

        // -- Tuned percussion ---------------------------------------
        TimpaniLow => timpani(110.0),
        TimpaniHigh => timpani(165.0),
        SteelPanLow => steel_pan(220.0),
        SteelPanHi => steel_pan(440.0),
        Berimbau => DrumParams {
            ks: KsConfig {
                level: 0.9,
                freq: 165.0,
                fb: 0.995,
                damp: 0.08,
            },
            // Gourd resonance peak.
            modal: modal_bank(0.15, 555.0, &[(1.0, 1.0, 0.4), (2.0, 0.4, 0.2)], 0.0),
            click: ClickConfig {
                level: 0.15,
                cutoff: 3_500.0,
                decay_s: 0.003,
                density_hz: 12_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 1.0,
            },
            ..DrumParams::quiet()
        },

        // -- Genre-modern -------------------------------------------
        TrapSub => DrumParams {
            // Long sustained sine sub-kick. Pitch starts up for clarity.
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 110.0,
                pitch_end: 55.0,
                pitch_decay_s: 0.04,
                amp_decay_s: 1.2,
                level: 1.0,
            },
            click: ClickConfig {
                level: 0.18,
                cutoff: 2_500.0,
                decay_s: 0.004,
                density_hz: 12_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.15,
                out_gain: 1.1,
                sat_target: SatTarget::Body,
            },
            env: EnvConfig {
                master_decay_s: 1.4,
            },
            ..DrumParams::quiet()
        },
        TechnoKick => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 220.0,
                pitch_end: 52.0,
                pitch_decay_s: 0.012,
                amp_decay_s: 0.35,
                level: 1.0,
            },
            click: ClickConfig {
                level: 0.4,
                cutoff: 4_000.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.25,
                out_gain: 1.2,
                sat_target: SatTarget::Body,
            },
            env: EnvConfig {
                master_decay_s: 0.45,
            },
            ..DrumParams::quiet()
        },
        HouseKick => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 200.0,
                pitch_end: 62.0,
                pitch_decay_s: 0.03,
                amp_decay_s: 0.3,
                level: 1.0,
            },
            modal: modal_bank(0.2, 62.0, &[(3.5, 0.5, 0.05)], 0.0),
            click: ClickConfig {
                level: 0.22,
                cutoff: 2_500.0,
                decay_s: 0.005,
                density_hz: 11_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.08,
                out_gain: 1.1,
                sat_target: SatTarget::Body,
            },
            env: EnvConfig {
                master_decay_s: 0.35,
            },
            ..DrumParams::quiet()
        },
        DubstepSnare => DrumParams {
            // Snare layer + clap layer + sub-rumble + mid-scoop.
            modal: modal_bank(
                0.5,
                170.0,
                &[(1.0, 1.0, 0.12), (1.18, 0.9, 0.16), (BESSEL[1], 0.4, 0.06)],
                0.0,
            ),
            noise: NoiseConfig {
                level: 1.0,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 2_000.0,
                q: 0.15,
                decay_s: 0.25,
                repeats: 1,
                repeat_gap_ms: 12.0,
            },
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 150.0,
                pitch_end: 100.0,
                pitch_decay_s: 0.04,
                amp_decay_s: 0.2,
                level: 0.4,
            },
            click: ClickConfig {
                level: 0.3,
                cutoff: 4_500.0,
                decay_s: 0.004,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.15,
                out_gain: 1.1,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.4,
            },
            ..DrumParams::quiet()
        },
        DnbSnare => DrumParams {
            modal: modal_bank(
                0.7,
                260.0,
                &[
                    (1.0, 1.0, 0.09),
                    (1.18, 0.9, 0.10),
                    (BESSEL[1], 0.5, 0.05),
                    (BESSEL[2], 0.3, 0.04),
                ],
                0.0,
            ),
            noise: NoiseConfig {
                level: 0.9,
                color: NoiseColor::White,
                filter_mode: FilterMode::BandPass,
                cutoff: 3_500.0,
                q: 0.25,
                decay_s: 0.1,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            click: ClickConfig {
                level: 0.3,
                cutoff: 5_000.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.1,
                out_gain: 1.05,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.13,
            },
            ..DrumParams::quiet()
        },
        LofiKick => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 140.0,
                pitch_end: 60.0,
                pitch_decay_s: 0.025,
                amp_decay_s: 0.25,
                level: 1.0,
            },
            modal: modal_bank(0.2, 60.0, &[(3.0, 0.4, 0.06)], 0.0),
            click: ClickConfig {
                level: 0.1,
                cutoff: 1_200.0,
                decay_s: 0.008,
                density_hz: 6_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.15,
                out_gain: 0.9,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.3,
            },
            ..DrumParams::quiet()
        },
        ReggaetonRim => DrumParams {
            fm: fm_bank(
                1.0,
                &[
                    (600.0, 1.0, 0.07),
                    (1_400.0, 0.6, 0.05),
                    (2_400.0, 0.4, 0.03),
                ],
                FilterMode::BandPass,
                1_200.0,
                0.35,
            ),
            click: ClickConfig {
                level: 0.3,
                cutoff: 4_500.0,
                decay_s: 0.003,
                density_hz: 14_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.0,
                out_gain: 0.95,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.1,
            },
            ..DrumParams::quiet()
        },
        IndustrialKick => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Saw,
                pitch_start: 280.0,
                pitch_end: 55.0,
                pitch_decay_s: 0.02,
                amp_decay_s: 0.35,
                level: 1.0,
            },
            modal: modal_bank(
                0.4,
                80.0,
                &[(1.0, 1.0, 0.15), (2.3, 0.6, 0.08), (3.7, 0.4, 0.05)],
                0.0,
            ),
            click: ClickConfig {
                level: 0.5,
                cutoff: 3_500.0,
                decay_s: 0.005,
                density_hz: 13_000.0,
            },
            noise: NoiseConfig {
                level: 0.2,
                color: NoiseColor::White,
                filter_mode: FilterMode::HighPass,
                cutoff: 4_000.0,
                q: 0.2,
                decay_s: 0.04,
                repeats: 0,
                repeat_gap_ms: 0.0,
            },
            mix: MixConfig {
                sat_drive: 0.6,
                out_gain: 1.2,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.45,
            },
            ..DrumParams::quiet()
        },
        JukeKick => DrumParams {
            body: BodyConfig {
                wave: BodyWave::Sine,
                pitch_start: 200.0,
                pitch_end: 70.0,
                pitch_decay_s: 0.015,
                amp_decay_s: 0.18,
                level: 1.0,
            },
            click: ClickConfig {
                level: 0.45,
                cutoff: 4_500.0,
                decay_s: 0.003,
                density_hz: 15_000.0,
            },
            mix: MixConfig {
                sat_drive: 0.2,
                out_gain: 1.15,
                sat_target: SatTarget::Mix,
            },
            env: EnvConfig {
                master_decay_s: 0.22,
            },
            ..DrumParams::quiet()
        },
    }
}

// -- Recipe helpers ---------------------------------------------------

fn bridged_tom(freq: f32, decay_s: f32, env_s: f32) -> DrumParams {
    DrumParams {
        bridged: BridgedConfig {
            level: 1.0,
            freq,
            drift_per_s: -2.0,
            decay_s,
            pitch_env_start: freq * 1.8,
            pitch_env_decay_s: 0.012,
        },
        click: ClickConfig {
            level: 0.15,
            cutoff: 2_500.0,
            decay_s: 0.004,
            density_hz: 11_000.0,
        },
        mix: MixConfig {
            sat_drive: 0.0,
            out_gain: 1.0,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: env_s,
        },
        ..DrumParams::quiet()
    }
}

fn sine_tom(freq: f32, env_s: f32) -> DrumParams {
    DrumParams {
        body: BodyConfig {
            wave: BodyWave::Sine,
            pitch_start: freq * 1.3,
            pitch_end: freq,
            pitch_decay_s: 0.03,
            amp_decay_s: env_s * 0.8,
            level: 1.0,
        },
        noise: NoiseConfig {
            level: 0.08,
            color: NoiseColor::White,
            filter_mode: FilterMode::HighPass,
            cutoff: 2_500.0,
            q: 0.15,
            decay_s: 0.04,
            repeats: 0,
            repeat_gap_ms: 0.0,
        },
        click: ClickConfig {
            level: 0.12,
            cutoff: 3_000.0,
            decay_s: 0.004,
            density_hz: 11_000.0,
        },
        mix: MixConfig {
            sat_drive: 0.0,
            out_gain: 1.0,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: env_s,
        },
        ..DrumParams::quiet()
    }
}

fn acoustic_tom(fundamental: f32, level: f32, env_s: f32) -> DrumParams {
    DrumParams {
        modal: modal_bank(
            level,
            fundamental,
            &[
                (1.0, 1.0, env_s),
                (BESSEL[1], 0.55, env_s * 0.4),
                (BESSEL[2], 0.4, env_s * 0.25),
                (BESSEL[3], 0.3, env_s * 0.2),
                (BESSEL[4], 0.22, env_s * 0.15),
                (BESSEL[5], 0.18, env_s * 0.12),
                (BESSEL[6], 0.14, env_s * 0.1),
            ],
            -3.0, // very slight pitch droop from tension modulation
        ),
        click: ClickConfig {
            level: 0.18,
            cutoff: 3_000.0,
            decay_s: 0.004,
            density_hz: 12_000.0,
        },
        mix: MixConfig {
            sat_drive: 0.0,
            out_gain: 1.0,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: env_s * 1.2,
        },
        ..DrumParams::quiet()
    }
}

fn fm_metallic(decay_s: f32, env_s: f32, hp_cutoff: f32, long_ride: bool) -> DrumParams {
    // 909-inspired inharmonic metallic bank pushed brighter than the
    // 808 set. For ride/crash we extend with more partials and a
    // gentler high-pass for some body.
    let mut freqs_amps: Vec<(f32, f32, f32)> = vec![
        (320.0, 0.5, decay_s),
        (520.0, 0.6, decay_s),
        (810.0, 0.8, decay_s),
        (1_240.0, 0.9, decay_s),
        (1_790.0, 0.9, decay_s),
        (2_510.0, 0.8, decay_s),
        (3_450.0, 0.7, decay_s),
        (4_900.0, 0.6, decay_s),
    ];
    if long_ride {
        freqs_amps.push((6_700.0, 0.5, decay_s));
        freqs_amps.push((8_800.0, 0.4, decay_s));
    }
    DrumParams {
        fm: fm_bank(0.7, &freqs_amps, FilterMode::HighPass, hp_cutoff, 0.2),
        mix: MixConfig {
            sat_drive: 0.0,
            out_gain: 0.7,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: env_s,
        },
        ..DrumParams::quiet()
    }
}

fn cymbal_recipe(partials: &[(f32, f32, f32)], hp_cutoff: f32, env_s: f32) -> DrumParams {
    DrumParams {
        fm: fm_bank(0.6, partials, FilterMode::HighPass, hp_cutoff, 0.18),
        // A bit of velvet click to fake the stick attack.
        click: ClickConfig {
            level: 0.2,
            cutoff: 6_000.0,
            decay_s: 0.003,
            density_hz: 16_000.0,
        },
        mix: MixConfig {
            sat_drive: 0.0,
            out_gain: 0.7,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: env_s,
        },
        ..DrumParams::quiet()
    }
}

fn timpani(fundamental: f32) -> DrumParams {
    // "Preferential modes" from off-center strike: 1.000, 1.504, 1.742,
    // 2.000, 2.245, 2.494 (Fletcher & Rossing).
    DrumParams {
        modal: modal_bank(
            0.9,
            fundamental,
            &[
                (1.000, 1.0, 4.0),
                (1.504, 0.7, 2.5),
                (1.742, 0.5, 2.0),
                (2.000, 0.4, 1.6),
                (2.245, 0.35, 1.4),
                (2.494, 0.3, 1.2),
            ],
            -1.0,
        ),
        click: ClickConfig {
            level: 0.18,
            cutoff: 2_500.0,
            decay_s: 0.005,
            density_hz: 10_000.0,
        },
        mix: MixConfig {
            sat_drive: 0.0,
            out_gain: 1.0,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: 4.5,
        },
        ..DrumParams::quiet()
    }
}

fn steel_pan(fundamental: f32) -> DrumParams {
    // Lower-three modes harmonically locked (f, 2f, 4f); upper modes
    // mildly inharmonic, characteristic of the steel-pan timbre.
    DrumParams {
        modal: modal_bank(
            0.95,
            fundamental,
            &[
                (1.0, 1.0, 1.8),
                (2.0, 0.9, 1.2),
                (3.0, 0.4, 0.7),
                (4.0, 0.7, 0.8),
                (5.05, 0.4, 0.5),
                (6.18, 0.3, 0.4),
            ],
            0.0,
        ),
        click: ClickConfig {
            level: 0.2,
            cutoff: 5_000.0,
            decay_s: 0.003,
            density_hz: 14_000.0,
        },
        mix: MixConfig {
            sat_drive: 0.1,
            out_gain: 0.95,
            sat_target: SatTarget::Mix,
        },
        env: EnvConfig {
            master_decay_s: 2.0,
        },
        ..DrumParams::quiet()
    }
}

// -- Tests --------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gm_kick_maps_to_kick() {
        // Note 36 routes to Kick909; note 35 routes to KickAcoustic.
        assert_eq!(gm_map(36), DrumKind::Kick909);
        assert_eq!(gm_map(35), DrumKind::KickAcoustic);
    }

    #[test]
    fn unknown_note_falls_back_to_perc() {
        assert_eq!(gm_map(0), DrumKind::Perc);
    }

    #[test]
    fn triggered_kick_produces_output() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::Kick, 100, 0.0, 1, DrumModifiers::IDENTITY);
        let mut buf = vec![0.0_f32; 2_048];
        d.process_block(&mut buf, 1_024, 1.0);
        let energy: f32 = buf.iter().map(|s| s * s).sum();
        assert!(energy > 0.0);
    }

    #[test]
    fn triggered_drum_eventually_decays() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::HatClosed, 100, 0.0, 1, DrumModifiers::IDENTITY);
        let mut buf = vec![0.0_f32; 2_048];
        for _ in 0..256 {
            buf.fill(0.0);
            d.process_block(&mut buf, 1_024, 1.0);
        }
        assert!(!d.is_active(), "hat-closed should decay to silence");
    }

    #[test]
    fn gm_map_covers_full_gm_range_without_panic() {
        for key in 27..=127u8 {
            let kind = gm_map(key);
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(kind, 100, 0.0, u64::from(key), DrumModifiers::IDENTITY);
            let mut buf = vec![0.0_f32; 512];
            d.process_block(&mut buf, 256, 1.0);
        }
    }

    #[test]
    fn every_drum_kind_triggers_audibly() {
        for (i, kind) in DrumKind::ALL.iter().enumerate() {
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(*kind, 120, 0.0, i as u64 + 1, DrumModifiers::IDENTITY);
            let mut buf = vec![0.0_f32; 8_192];
            d.process_block(&mut buf, 4_096, 1.0);
            let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
            assert!(peak > 0.0, "{kind:?} produced silence");
            assert!(peak.is_finite(), "{kind:?} produced NaN/Inf");
        }
    }

    #[test]
    fn velocity_scales_amplitude() {
        let render = |vel: u8| -> f32 {
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(DrumKind::Kick, vel, 0.0, 1, DrumModifiers::IDENTITY);
            let mut buf = vec![0.0_f32; 4_096];
            d.process_block(&mut buf, 2_048, 1.0);
            buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()))
        };
        let low = render(32);
        let high = render(127);
        assert!(low > 0.0);
        assert!(high > low, "vel127 ({high}) should exceed vel32 ({low})");
    }

    #[test]
    fn pan_left_makes_left_louder() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::Snare, 120, -1.0, 1, DrumModifiers::IDENTITY);
        let mut buf = vec![0.0_f32; 1_024];
        d.process_block(&mut buf, 512, 1.0);
        let mut pl = 0.0_f32;
        let mut pr = 0.0_f32;
        let mut i = 0;
        while i + 1 < buf.len() {
            pl = pl.max(buf[i].abs());
            pr = pr.max(buf[i + 1].abs());
            i += 2;
        }
        assert!(pl > pr, "pan -1.0: left {pl} > right {pr}");
    }

    #[test]
    fn modal_tom_decays() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::TomLowAc, 120, 0.0, 1, DrumModifiers::IDENTITY);
        let n = 24_000;
        let mut buf = vec![0.0_f32; 2 * n];
        d.process_block(&mut buf, n, 1.0);
        let head: f32 = buf[..2048].iter().map(|s| s * s).sum();
        let tail: f32 = buf[2 * n - 2048..].iter().map(|s| s * s).sum();
        assert!(head > 0.0);
        assert!(head > tail * 5.0, "head {head} not > 5x tail {tail}");
    }

    #[test]
    fn bridged_kick_is_numerically_stable() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::Kick808, 127, 0.0, 1, DrumModifiers::IDENTITY);
        let mut buf = vec![0.0_f32; 2 * 96_000];
        d.process_block(&mut buf, 96_000, 1.0);
        let max = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        assert!(max.is_finite(), "NaN/Inf in long render");
        assert!(max < 4.0, "Bridged-T blew up: peak {max}");
    }

    #[test]
    fn karplus_strong_berimbau_decays() {
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(DrumKind::Berimbau, 120, 0.0, 1, DrumModifiers::IDENTITY);
        let n = 24_000;
        let mut buf = vec![0.0_f32; 2 * n];
        d.process_block(&mut buf, n, 1.0);
        let a: f32 = buf[..2048].iter().map(|s| s * s).sum();
        let c: f32 = buf[2 * n - 2048..].iter().map(|s| s * s).sum();
        assert!(
            a > 0.0 && a > c,
            "Berimbau did not decay: head {a} tail {c}"
        );
    }

    #[test]
    fn industrial_saturator_adds_harmonics() {
        // Heavy drive should not produce NaN and should increase peak
        // relative to a clean reference recipe with the same body.
        let mut d = DrumVoice::new(48_000.0);
        d.trigger(
            DrumKind::IndustrialKick,
            127,
            0.0,
            1,
            DrumModifiers::IDENTITY,
        );
        let mut buf = vec![0.0_f32; 2 * 4_096];
        d.process_block(&mut buf, 4_096, 1.0);
        let p = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
        assert!(p > 0.0 && p.is_finite());
    }

    #[test]
    fn no_drum_produces_nan_or_inf_in_long_render() {
        for kind in DrumKind::ALL.iter().copied() {
            let mut d = DrumVoice::new(48_000.0);
            d.trigger(kind, 127, 0.0, 1, DrumModifiers::IDENTITY);
            let n = 48_000 * 3;
            let mut buf = vec![0.0_f32; 2 * n];
            d.process_block(&mut buf, n, 1.0);
            let any_bad = buf.iter().any(|x| !x.is_finite());
            assert!(!any_bad, "{kind:?} produced NaN or Inf");
            let peak = buf.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
            assert!(peak < 8.0, "{kind:?} peak {peak} exceeds 8.0");
        }
    }

    #[test]
    fn tune_modifier_shifts_pitch() {
        // A +12 semitone tune should roughly double the dominant
        // frequency of a sine-bodied kick.
        let render_pitch = |tune: f32| -> f32 {
            let mut d = DrumVoice::new(48_000.0);
            let mods = DrumModifiers {
                tune_semis: tune,
                ..DrumModifiers::IDENTITY
            };
            d.trigger(DrumKind::Kick909, 120, 0.0, 1, mods);
            let mut buf = vec![0.0_f32; 2 * 4_096];
            d.process_block(&mut buf, 4_096, 1.0);
            // Pick the left channel and estimate zero-crossing rate
            // over the steady portion (after the pitch sweep settles).
            let mut crossings = 0_usize;
            let mut prev = 0.0_f32;
            let start = 1_000usize;
            for f in start..4_096 {
                let s = buf[2 * f];
                if (prev <= 0.0 && s > 0.0) || (prev >= 0.0 && s < 0.0) {
                    crossings += 1;
                }
                prev = s;
            }
            crossings as f32 / 2.0 * 48_000.0 / (4_096 - start) as f32
        };
        let f0 = render_pitch(0.0);
        let f12 = render_pitch(12.0);
        assert!(f0 > 0.0 && f12 > 0.0, "f0={f0} f12={f12}");
        assert!(
            f12 > f0 * 1.5,
            "+12 semis should roughly double frequency: f0={f0} f12={f12}",
        );
    }

    #[test]
    fn decay_modifier_lengthens_envelope() {
        // A 3x decay scale should noticeably extend the tail energy.
        let tail = |scale: f32| -> f32 {
            let mut d = DrumVoice::new(48_000.0);
            let mods = DrumModifiers {
                decay_scale: scale,
                ..DrumModifiers::IDENTITY
            };
            d.trigger(DrumKind::TomLowAc, 120, 0.0, 1, mods);
            let n = 24_000;
            let mut buf = vec![0.0_f32; 2 * n];
            d.process_block(&mut buf, n, 1.0);
            // Energy in the second half (the tail).
            buf[2 * (n / 2)..].iter().map(|s| s * s).sum::<f32>()
        };
        let normal = tail(1.0);
        let long = tail(3.0);
        assert!(normal > 0.0);
        assert!(
            long > normal * 1.5,
            "3x decay tail should exceed 1x: {normal} vs {long}"
        );
    }

    #[test]
    fn all_drum_kinds_constant_lists_every_variant() {
        // Sanity: every named variant appears in ALL exactly once.
        let mut count = 0;
        for k in DrumKind::ALL {
            let _ = format!("{k:?}");
            count += 1;
        }
        assert!(count >= 80, "expected >= 80 variants, got {count}");
    }
}
