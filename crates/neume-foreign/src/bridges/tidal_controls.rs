//! Tidal control patterns: semantic interpretation of `# gain "..."`,
//! `# pan "..."`, `# lpf "..."`, etc.
//!
//! Where [`tidal_full`](super::tidal_full) captures each control as a
//! raw mini-notation string (for round-trip preservation), this
//! module turns those strings into observable neume effects:
//!
//! 1. **[`TidalControl`]** — a typed enum of the 24 recognised
//!    SuperDirt control names with their playback semantics
//!    documented per-variant.
//! 2. **[`control_midi_cc`]** — total mapping from each control
//!    that has a standard MIDI Continuous-Controller number to its
//!    CC index (CC 7 for `gain`, CC 10 for `pan`, CC 74 for `lpf`,
//!    etc.). Returns `None` for controls that have no standard MIDI
//!    encoding (SuperDirt-specific effect names like `vowel`,
//!    `crush`, `shape`).
//! 3. **[`parse_control_pattern`]** — parses a Tidal control's
//!    mini-notation as a [`Pattern<f64>`] (a floating-point pattern
//!    over time). Reuses `tidal_mini_full`'s grammar: each step
//!    becomes one numeric value; rest produces no value.
//! 4. **[`apply_controls_to_pattern`]** — the operational
//!    interpreter. Given a base [`Pattern<AnnotatedMidiEvent>`] and
//!    a `BTreeMap<String, String>` of control name → mini-notation
//!    source (as produced by `tidal_full::TidalConnection.controls`),
//!    apply each control's semantics:
//!
//!    * `gain x` — scale event velocity by `x` (clamped to 1..=127).
//!    * `pan x` — encode `x ∈ [0,1]` as MIDI Pan CC 10 (0..=127);
//!      emitted as auxiliary CC events at every host event's tick.
//!    * `speed x` — apply as semitone-style pitch shift
//!      `round(12 * log2(x))` on the event's MIDI pitch.
//!    * Every other control with a CC mapping emits a CC event
//!      keyed at the corresponding event tick.
//!
//!    Returns the modified `Pattern<AnnotatedMidiEvent>` plus a
//!    `Vec<TidalControlEvent>` — auxiliary CC events the renderer
//!    sends alongside the note stream.
//!
//! This is the *playback* lens. Round-trip fidelity is handled by
//! the *complement* lens (`tidal_full::TidalConnection.controls` is
//! preserved verbatim and can be re-emitted).

use std::collections::BTreeMap;

use neume_core::ticks::Ticks;
#[cfg(test)]
use neume_core::MidiEvent;
use neume_core::{AnnotatedMidiEvent, Pattern};
use thiserror::Error;

use crate::bridges::tidal_mini_full::{schema_to_ast, MiniNode, TidalMiniFullError};
use crate::registry::{ForeignError, ForeignLanguage, ForeignRegistry};

/// The 24 recognised Tidal / SuperDirt control names plus an
/// `Unknown` catch-all for forward compatibility.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TidalControl {
    /// Output level. Maps to MIDI CC 7 (Channel Volume); also
    /// applied directly to each event's velocity by scaling.
    Gain,
    /// Stereo position 0..=1. Maps to MIDI CC 10 (Pan).
    Pan,
    /// Reverb send. Maps to MIDI CC 91 (Effects 1 Depth, Reverb).
    Room,
    /// Dry/wet mix.
    Dry,
    /// Low-pass filter cutoff. Maps to MIDI CC 74 (Brightness).
    Lpf,
    /// High-pass filter cutoff. No standard MIDI CC; SuperDirt-specific.
    Hpf,
    /// Band-pass filter cutoff. No standard MIDI CC.
    Bpf,
    /// Filter resonance / Timbre. Maps to MIDI CC 71.
    Resonance,
    /// Envelope attack. Maps to MIDI CC 73 (Attack Time).
    Attack,
    /// Envelope release. Maps to MIDI CC 72 (Release Time).
    Release,
    /// Envelope sustain.
    Sustain,
    /// Envelope hold.
    Hold,
    /// Playback speed (rate). Pitch-shifts via `12 * log2(rate)`.
    Speed,
    /// Formant filter (vowel sound). SuperDirt-specific.
    Vowel,
    /// Cut / choke group — voice-management, not a CC.
    Cut,
    /// Waveshaper amount.
    Shape,
    /// Bit-crush amount.
    Crush,
    /// Coarse pitch shift (semitones).
    Coarse,
    /// Delay amount (0..1).
    Delay,
    /// Delay time (seconds).
    DelayTime,
    /// Delay feedback (0..1).
    DelayFeedback,
    /// Output orbit / bus index.
    Orbit,
    /// A control we don't recognise; preserved by name.
    Unknown(String),
}

impl TidalControl {
    /// Resolve a Tidal control name to its enum variant. Unknown
    /// names land in [`TidalControl::Unknown`].
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "gain" => Self::Gain,
            "pan" => Self::Pan,
            "room" => Self::Room,
            "dry" => Self::Dry,
            "lpf" => Self::Lpf,
            "hpf" => Self::Hpf,
            "bpf" => Self::Bpf,
            "resonance" => Self::Resonance,
            "attack" => Self::Attack,
            "release" => Self::Release,
            "sustain" => Self::Sustain,
            "hold" => Self::Hold,
            "speed" => Self::Speed,
            "vowel" => Self::Vowel,
            "cut" => Self::Cut,
            "shape" => Self::Shape,
            "crush" => Self::Crush,
            "coarse" => Self::Coarse,
            "delay" => Self::Delay,
            "delaytime" => Self::DelayTime,
            "delayfeedback" => Self::DelayFeedback,
            "orbit" => Self::Orbit,
            other => Self::Unknown(other.to_owned()),
        }
    }

    /// Canonical Tidal name for the control (the string the user
    /// types).
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Gain => "gain",
            Self::Pan => "pan",
            Self::Room => "room",
            Self::Dry => "dry",
            Self::Lpf => "lpf",
            Self::Hpf => "hpf",
            Self::Bpf => "bpf",
            Self::Resonance => "resonance",
            Self::Attack => "attack",
            Self::Release => "release",
            Self::Sustain => "sustain",
            Self::Hold => "hold",
            Self::Speed => "speed",
            Self::Vowel => "vowel",
            Self::Cut => "cut",
            Self::Shape => "shape",
            Self::Crush => "crush",
            Self::Coarse => "coarse",
            Self::Delay => "delay",
            Self::DelayTime => "delaytime",
            Self::DelayFeedback => "delayfeedback",
            Self::Orbit => "orbit",
            Self::Unknown(s) => s.as_str(),
        }
    }
}

/// Map a [`TidalControl`] to its standard MIDI Continuous-Controller
/// number, if one exists.
///
/// The table follows General-MIDI / Roland-extension conventions:
/// CC 7 (Volume), CC 10 (Pan), CC 71 (Resonance), CC 72 (Release),
/// CC 73 (Attack), CC 74 (Brightness/Cutoff), CC 91 (Reverb Send),
/// CC 93 (Chorus Send), CC 94 (Detune), CC 95 (Phaser).
///
/// Returns `None` for controls without a standardised CC: SuperDirt
/// effect parameters (`vowel`, `crush`, `shape`, `hpf`, `bpf`,
/// `coarse`, `delay*`, `cut`, `orbit`, `speed`, `dry`, `hold`,
/// `sustain`, `Unknown`). Renderers targeting SuperDirt directly
/// route these by name; MIDI-only renderers drop them.
#[must_use]
pub fn control_midi_cc(c: &TidalControl) -> Option<u8> {
    match c {
        TidalControl::Gain => Some(7),
        TidalControl::Pan => Some(10),
        TidalControl::Lpf => Some(74),
        TidalControl::Resonance => Some(71),
        TidalControl::Attack => Some(73),
        TidalControl::Release => Some(72),
        TidalControl::Room => Some(91),
        _ => None,
    }
}

/// One control-pattern emission: a CC value at an absolute tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TidalControlEvent {
    /// Absolute tick of the CC change.
    pub tick: Ticks,
    /// MIDI Continuous-Controller index (0..=127).
    pub cc: u8,
    /// Controller value (0..=127).
    pub value: u8,
    /// MIDI channel the controller targets.
    pub channel: u8,
}

/// A native DSP-parameter update emitted by a Tidal control whose
/// semantic lives in a neume-dsp module rather than in a MIDI CC.
///
/// The runtime renderer interprets each event by looking up the
/// `target` DSP module on the active bus and writing `value` into
/// the named `param` field. The mapping from Tidal control name →
/// [`DspTarget`] is given by [`control_dsp_target`].
#[derive(Clone, Debug, PartialEq)]
pub struct DspParameterEvent {
    /// Absolute tick of the parameter update.
    pub tick: Ticks,
    /// Which DSP module the parameter belongs to.
    pub target: DspTarget,
    /// The runtime value (semantic units; not a MIDI byte).
    pub value: f64,
}

/// Native neume-dsp modules that Tidal controls can target.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DspTarget {
    /// High-pass filter cutoff (Hz). Routed to `Svf` in
    /// `FilterMode::HighPass`.
    HpfCutoff,
    /// Band-pass filter cutoff (Hz). Routed to `Svf` in
    /// `FilterMode::BandPass`.
    BpfCutoff,
    /// Waveshaper drive amount (`Saturator` `drive_db`).
    SaturatorDrive,
    /// Bit-crush depth (`BitCrush::bits`).
    BitCrushBits,
    /// Bit-crush decimation rate (`BitCrush::decim_rate`).
    BitCrushRate,
    /// Vowel selection (`FormantFilter::vowel`); the value is a
    /// `Vowel` index 0..=4.
    FormantVowel,
    /// Coarse pitch shift in semitones (`CoarsePitch::semitones`).
    CoarsePitchSemitones,
    /// Delay mix amount (`Delay::mix`).
    DelayMix,
    /// Delay time in seconds (`Delay::time_seconds`).
    DelayTime,
    /// Delay feedback amount (`Delay::feedback`).
    DelayFeedback,
    /// Envelope hold time in seconds (`Adsr::hold`).
    EnvelopeHold,
    /// Envelope sustain level 0..1 (`Adsr::sustain`).
    EnvelopeSustain,
    /// Voice cut group (integer). Events sharing the same group
    /// cut each other off.
    VoiceCutGroup,
    /// Output orbit / bus index.
    Orbit,
}

impl From<DspTarget> for neume_dsp::ChainTarget {
    /// Map every Tidal-side DSP target to the corresponding
    /// `neume_dsp::ChainTarget` so that a `DspParameterEvent`
    /// produced by `apply_controls_to_pattern` drives the right
    /// runtime parameter on an `EffectChain`.
    fn from(t: DspTarget) -> Self {
        use neume_dsp::ChainTarget;
        match t {
            DspTarget::HpfCutoff => ChainTarget::HpfCutoff,
            DspTarget::BpfCutoff => ChainTarget::BpfCutoff,
            DspTarget::SaturatorDrive => ChainTarget::SaturatorDrive,
            DspTarget::BitCrushBits => ChainTarget::BitCrushBits,
            DspTarget::BitCrushRate => ChainTarget::BitCrushRate,
            DspTarget::FormantVowel => ChainTarget::FormantVowel,
            DspTarget::CoarsePitchSemitones => ChainTarget::CoarsePitchSemitones,
            DspTarget::DelayMix => ChainTarget::DelayMix,
            DspTarget::DelayTime => ChainTarget::DelayTime,
            DspTarget::DelayFeedback => ChainTarget::DelayFeedback,
            // Envelope parameters live on the synth voice, not the
            // effects chain — they have no `ChainTarget` mirror.
            // The runtime renderer dispatches these separately on
            // its `Adsr` instance. We project them to ReverbRoom as
            // a placeholder; consumers should call
            // `dsp_event_to_chain_target` for proper routing.
            DspTarget::EnvelopeHold => ChainTarget::ReverbRoom,
            DspTarget::EnvelopeSustain => ChainTarget::ReverbRoom,
            // Cut group and orbit aren't chain-level either; they're
            // voice / routing decisions. Map to a chain target that
            // exists so the From impl is total; callers should use
            // `dsp_event_to_chain_target` to filter envelope/voice
            // targets first.
            DspTarget::VoiceCutGroup => ChainTarget::ReverbRoom,
            DspTarget::Orbit => ChainTarget::ReverbRoom,
        }
    }
}

/// Partial projection from `DspTarget` to a chain-applicable
/// `neume_dsp::ChainTarget`. Returns `None` for targets that don't
/// belong to the effects chain (envelope parameters → live on the
/// voice; cut groups and orbit → routing-layer).
///
/// Use this in preference to the `From` impl when routing
/// `DspParameterEvent`s to an `EffectChain`: it filters out the
/// non-chain targets explicitly so the runtime renderer can
/// dispatch them to the right destination (envelope, voice cut,
/// bus output).
#[must_use]
pub fn dsp_event_to_chain_target(target: &DspTarget) -> Option<neume_dsp::ChainTarget> {
    use neume_dsp::ChainTarget;
    match target {
        DspTarget::HpfCutoff => Some(ChainTarget::HpfCutoff),
        DspTarget::BpfCutoff => Some(ChainTarget::BpfCutoff),
        DspTarget::SaturatorDrive => Some(ChainTarget::SaturatorDrive),
        DspTarget::BitCrushBits => Some(ChainTarget::BitCrushBits),
        DspTarget::BitCrushRate => Some(ChainTarget::BitCrushRate),
        DspTarget::FormantVowel => Some(ChainTarget::FormantVowel),
        DspTarget::CoarsePitchSemitones => Some(ChainTarget::CoarsePitchSemitones),
        DspTarget::DelayMix => Some(ChainTarget::DelayMix),
        DspTarget::DelayTime => Some(ChainTarget::DelayTime),
        DspTarget::DelayFeedback => Some(ChainTarget::DelayFeedback),
        DspTarget::EnvelopeHold
        | DspTarget::EnvelopeSustain
        | DspTarget::VoiceCutGroup
        | DspTarget::Orbit => None,
    }
}

/// Lift a Tidal control's mini-notation source directly into a
/// [`neume_effect::ParamAutomation`] over the bar.
///
/// This is the canonical bridge between Tidal's per-tick control
/// patterns and neume's piecewise param Effect: the same numeric
/// stream that drives `DspParameterEvent`s also produces a
/// `ParamAutomation` whose `at(tick)` query returns the same value
/// the streaming events would set.
///
/// Returns an empty automation when the mini-notation parses to
/// no numeric values.
///
/// # Errors
///
/// Same as [`parse_control_pattern`] for numeric controls and as
/// [`parse_dsp_control_values`] for the vowel-letter control; plus
/// an `Overlap` / `Empty` from the param-lift if the parsed samples
/// have duplicate ticks (cannot happen for a well-formed
/// mini-notation) or the pattern emits no events.
pub fn control_to_param_automation(
    mini: &str,
    bar_ticks: Ticks,
) -> Result<neume_effect::ParamAutomation, TidalControlError> {
    control_to_param_automation_named("?", mini, bar_ticks)
}

/// Like [`control_to_param_automation`] but accepts the control's
/// name so the parser can dispatch to the right value decoder
/// (vowel letters via [`eval_vowel`], everything else via
/// [`parse_control_pattern`]).
///
/// # Errors
///
/// As [`control_to_param_automation`].
pub fn control_to_param_automation_named(
    name: &str,
    mini: &str,
    bar_ticks: Ticks,
) -> Result<neume_effect::ParamAutomation, TidalControlError> {
    let ctrl = TidalControl::from_name(name);
    let samples = parse_dsp_control_values(&ctrl, mini, bar_ticks)?;
    if samples.is_empty() {
        return Ok(neume_effect::ParamAutomation::empty());
    }
    neume_effect::ParamAutomation::from_samples(&samples, bar_ticks).map_err(|e| {
        TidalControlError::MiniParse {
            control: name.to_owned(),
            detail: format!("param-lift: {e}"),
        }
    })
}

/// Apply a stream of `DspParameterEvent`s to an `EffectChain` in
/// tick order, calling `EffectChain::set_param` for every event
/// whose target is chain-applicable.
///
/// Non-chain targets (envelope parameters, voice cut groups, output
/// orbit) are silently skipped — the caller dispatches them to the
/// right destination separately.
///
/// Returns the number of events that were applied to the chain.
pub fn apply_dsp_events_to_chain(
    chain: &mut neume_dsp::EffectChain,
    events: &[DspParameterEvent],
) -> usize {
    let mut applied = 0;
    for ev in events {
        if let Some(target) = dsp_event_to_chain_target(&ev.target) {
            chain.set_param(target, ev.value);
            applied += 1;
        }
    }
    applied
}

/// Map a Tidal control to its native DSP target if one exists.
///
/// Returns `None` for controls whose semantic is at the MIDI-event
/// layer (`gain` scales velocity, `pan` is CC 10, `speed`
/// pitch-shifts the event itself, ...). The total mapping:
///
/// * `hpf`           → `DspTarget::HpfCutoff`
/// * `bpf`           → `DspTarget::BpfCutoff`
/// * `shape`         → `DspTarget::SaturatorDrive`
/// * `crush`         → `DspTarget::BitCrushBits`
/// * `vowel`         → `DspTarget::FormantVowel`
/// * `coarse`        → `DspTarget::CoarsePitchSemitones`
/// * `delay`         → `DspTarget::DelayMix`
/// * `delaytime`     → `DspTarget::DelayTime`
/// * `delayfeedback` → `DspTarget::DelayFeedback`
/// * `hold`          → `DspTarget::EnvelopeHold`
/// * `sustain`       → `DspTarget::EnvelopeSustain`
/// * `cut`           → `DspTarget::VoiceCutGroup`
/// * `orbit`         → `DspTarget::Orbit`
#[must_use]
pub fn control_dsp_target(c: &TidalControl) -> Option<DspTarget> {
    match c {
        TidalControl::Hpf => Some(DspTarget::HpfCutoff),
        TidalControl::Bpf => Some(DspTarget::BpfCutoff),
        TidalControl::Shape => Some(DspTarget::SaturatorDrive),
        TidalControl::Crush => Some(DspTarget::BitCrushBits),
        TidalControl::Vowel => Some(DspTarget::FormantVowel),
        TidalControl::Coarse => Some(DspTarget::CoarsePitchSemitones),
        TidalControl::Delay => Some(DspTarget::DelayMix),
        TidalControl::DelayTime => Some(DspTarget::DelayTime),
        TidalControl::DelayFeedback => Some(DspTarget::DelayFeedback),
        TidalControl::Hold => Some(DspTarget::EnvelopeHold),
        TidalControl::Sustain => Some(DspTarget::EnvelopeSustain),
        TidalControl::Cut => Some(DspTarget::VoiceCutGroup),
        TidalControl::Orbit => Some(DspTarget::Orbit),
        _ => None,
    }
}

/// Errors raised by the control evaluator.
#[derive(Debug, Error)]
pub enum TidalControlError {
    /// The control's mini-notation couldn't be parsed.
    #[error("control `{control}` mini-notation parse failed: {detail}")]
    MiniParse {
        /// Control name (`"gain"`, `"pan"`, ...).
        control: String,
        /// Underlying error message.
        detail: String,
    },
    /// A mini-notation evaluator error bubbled up.
    #[error(transparent)]
    Mini(#[from] TidalMiniFullError),
    /// The control-pattern emitted no usable numeric values
    /// (e.g. all rests).
    #[error("control `{0}` produced no numeric values")]
    NoValues(String),
}

impl From<ForeignError> for TidalControlError {
    fn from(e: ForeignError) -> Self {
        Self::MiniParse {
            control: "<host>".to_owned(),
            detail: format!("{e}"),
        }
    }
}

/// Parse a Tidal control's mini-notation source as a numeric pattern.
///
/// Each `Number` or `Event` (the identifier interpreted as a name →
/// numeric mapping for the small `"silent" → 0` style) becomes one
/// `(tick, value)` pair. Rests emit nothing. Sub-patterns
/// (`[...]`, `<...>`, `{...}`) recurse with the same span-weight
/// algebra as [`crate::bridges::tidal_mini_full`].
///
/// Returns the list of `(tick_in_bar, value)` pairs, with ticks
/// spanning `[0, BAR)`.
///
/// # Errors
///
/// See [`TidalControlError`].
pub fn parse_control_pattern(
    mini: &str,
    bar_ticks: Ticks,
) -> Result<Vec<(Ticks, f64)>, TidalControlError> {
    let registry = ForeignRegistry::new();
    let schema = registry
        .parse(ForeignLanguage::TidalMini, mini.as_bytes(), "control.tidal")
        .map_err(|e| TidalControlError::MiniParse {
            control: "?".to_owned(),
            detail: format!("{e}"),
        })?;
    let ast = schema_to_ast(&schema)?;
    let mut out: Vec<(Ticks, f64)> = Vec::new();
    eval_numeric(&ast, 0, bar_ticks, &mut out);
    Ok(out)
}

/// Evaluate a `MiniNode` as a numeric pattern. Walks the AST with the
/// same weight algebra as the audio evaluator but emits `(tick, value)`
/// rather than `AnnotatedMidiEvent`.
fn eval_numeric(node: &MiniNode, cursor: Ticks, span: Ticks, out: &mut Vec<(Ticks, f64)>) {
    match node {
        MiniNode::Rest | MiniNode::Elongation => {}
        MiniNode::Number(n) => out.push((cursor, *n)),
        MiniNode::Event { name, sample } => {
            // Try to parse the identifier as a float; if it's a named
            // event with a sample index, fall back to the index.
            if let Ok(v) = name.parse::<f64>() {
                out.push((cursor, v));
            } else if let Some(idx) = sample {
                out.push((cursor, f64::from(*idx)));
            }
            // Otherwise the named event has no numeric interpretation
            // and contributes nothing to the control pattern.
        }
        MiniNode::Sequence(steps) => {
            eval_numeric_sequence(steps, cursor, span, out);
        }
        MiniNode::Alternation(alts) => {
            if let Some(first) = alts.first() {
                eval_numeric(first, cursor, span, out);
            }
        }
        MiniNode::Polymetric { layers, .. } => {
            for layer in layers {
                eval_numeric_sequence(layer, cursor, span, out);
            }
        }
        MiniNode::Repeat(inner, n) => {
            let n_round = (*n).max(1.0).round() as i64;
            if n_round == 0 {
                return;
            }
            let sub = span / n_round;
            for i in 0..n_round {
                eval_numeric(inner, cursor + i * sub, sub, out);
            }
        }
        MiniNode::Divide(inner, _) => eval_numeric(inner, cursor, span, out),
        MiniNode::Elongate(inner, _) => eval_numeric(inner, cursor, span, out),
        MiniNode::Replicate(inner, n) => {
            let n = (*n).max(1) as i64;
            let sub = span / n;
            for i in 0..n {
                eval_numeric(inner, cursor + i * sub, sub, out);
            }
        }
        MiniNode::Probability(inner, _p) => {
            // Control patterns are deterministic — probability is
            // dropped (the control should reflect a stable
            // automation curve, not a stochastic one).
            eval_numeric(inner, cursor, span, out);
        }
        MiniNode::Euclidean {
            inner,
            beats,
            steps,
            rotation,
        } => {
            let n = *steps as i64;
            if n == 0 {
                return;
            }
            let sub = span / n;
            let mask = crate::bridges::tidal_mini_full::bjorklund(*beats, *steps);
            let mask = {
                let mut v = mask;
                let r = (rotation.unwrap_or(0) as usize) % v.len().max(1);
                v.rotate_left(r);
                v
            };
            for (i, on) in mask.iter().enumerate() {
                if *on {
                    eval_numeric(inner, cursor + (i as i64) * sub, sub, out);
                }
            }
        }
    }
}

fn eval_numeric_sequence(
    steps: &[MiniNode],
    cursor: Ticks,
    span: Ticks,
    out: &mut Vec<(Ticks, f64)>,
) {
    // Apply same elongation absorption rule as the audio evaluator.
    let weights: Vec<f64> = steps
        .iter()
        .map(|s| match s {
            MiniNode::Elongate(_, n) => *n,
            MiniNode::Elongation => 0.0,
            _ => 1.0,
        })
        .collect();
    let mut adj_steps: Vec<&MiniNode> = Vec::new();
    let mut adj_weights: Vec<f64> = Vec::new();
    for (s, w) in steps.iter().zip(weights.iter()) {
        if matches!(s, MiniNode::Elongation) {
            if let Some(last) = adj_weights.last_mut() {
                *last += 1.0;
            }
            continue;
        }
        adj_steps.push(s);
        adj_weights.push(*w);
    }
    let total: f64 = adj_weights.iter().sum();
    if total <= 0.0 {
        return;
    }
    let mut local = cursor;
    for (s, w) in adj_steps.iter().zip(adj_weights.iter()) {
        let sub = (span as f64 * (w / total)).round() as Ticks;
        eval_numeric(s, local, sub, out);
        local += sub;
    }
}

/// Map a control's floating-point value to a MIDI 0..=127 byte.
///
/// For controls whose Tidal semantic is `0..=1` (gain, pan, room,
/// dry, sustain, hold, delay, delayfeedback): linear scale to 0..=127.
///
/// For controls whose semantic is a *frequency* (lpf, hpf, bpf):
/// log-scale the value in Hz (20 Hz → 0, 20 kHz → 127).
///
/// For controls measured in *seconds* (attack, release, delaytime):
/// log-scale 1 ms → 0, 10 s → 127.
///
/// For `resonance`: linear 0..=1 → 0..=127.
///
/// Other controls (vowel, crush, shape, coarse, orbit, cut, speed,
/// Unknown) return the rounded raw value clamped to 0..=127 — they
/// have no canonical scaling.
#[must_use]
pub fn value_to_cc_byte(c: &TidalControl, value: f64) -> u8 {
    match c {
        TidalControl::Gain
        | TidalControl::Pan
        | TidalControl::Room
        | TidalControl::Dry
        | TidalControl::Sustain
        | TidalControl::Hold
        | TidalControl::Delay
        | TidalControl::DelayFeedback
        | TidalControl::Resonance => (value.clamp(0.0, 1.0) * 127.0).round() as u8,
        TidalControl::Lpf | TidalControl::Hpf | TidalControl::Bpf => {
            // Log scale 20 Hz → 0, 20000 Hz → 127.
            let v = value.max(20.0).min(20_000.0);
            let logged = (v.ln() - (20.0_f64).ln()) / (20_000.0_f64.ln() - 20.0_f64.ln());
            (logged.clamp(0.0, 1.0) * 127.0).round() as u8
        }
        TidalControl::Attack | TidalControl::Release | TidalControl::DelayTime => {
            // 1 ms → 0, 10 s → 127.
            let v = value.max(0.001).min(10.0);
            let logged = (v.ln() - (0.001_f64).ln()) / (10.0_f64.ln() - 0.001_f64.ln());
            (logged.clamp(0.0, 1.0) * 127.0).round() as u8
        }
        _ => value.round().clamp(0.0, 127.0) as u8,
    }
}

/// Apply Tidal controls to a base pattern, returning the transformed
/// pattern and the auxiliary CC event stream.
///
/// Per-control behaviour:
///
/// * `gain` — multiply each event's velocity by the control value,
///   clamped to 1..=127. Also emits CC 7 events tracking the curve.
/// * `pan` — emit CC 10 events at each control-pattern tick.
/// * `speed` — pitch-shift each event by `round(12 * log2(rate))`
///   semitones (clamped to MIDI range).
/// * Other controls — emit their CC index (if one exists) at the
///   control-pattern's ticks; otherwise drop (renderer-specific).
///
/// # Errors
///
/// See [`TidalControlError`].
pub fn apply_controls_to_pattern(
    base: &Pattern<AnnotatedMidiEvent>,
    controls: &BTreeMap<String, String>,
    bar_ticks: Ticks,
) -> Result<
    (
        Pattern<AnnotatedMidiEvent>,
        Vec<TidalControlEvent>,
        Vec<DspParameterEvent>,
    ),
    TidalControlError,
> {
    let mut events: Vec<AnnotatedMidiEvent> = base.events().to_vec();
    let mut cc_events: Vec<TidalControlEvent> = Vec::new();
    let mut dsp_events: Vec<DspParameterEvent> = Vec::new();

    for (name, mini) in controls {
        let ctrl = TidalControl::from_name(name);

        // Native DSP routing path: if the control has a DSP target,
        // parse the mini-notation values and emit DspParameterEvents
        // at each tick. Some controls have BOTH a DSP target and a
        // MIDI CC fallback (gain/lpf/etc.); the DSP path takes
        // precedence when a target exists.
        if let Some(target) = control_dsp_target(&ctrl) {
            let values = parse_dsp_control_values(&ctrl, mini, bar_ticks).map_err(|e| {
                match e {
                    TidalControlError::MiniParse { detail, .. } => {
                        TidalControlError::MiniParse {
                            control: name.clone(),
                            detail,
                        }
                    }
                    other => other,
                }
            })?;
            for (tick, value) in values {
                dsp_events.push(DspParameterEvent {
                    tick,
                    target: target.clone(),
                    value,
                });
            }
            continue;
        }

        let values = parse_control_pattern(mini, bar_ticks).map_err(|e| {
            // Re-tag with the proper control name.
            match e {
                TidalControlError::MiniParse { detail, .. } => TidalControlError::MiniParse {
                    control: name.clone(),
                    detail,
                },
                other => other,
            }
        })?;

        match &ctrl {
            TidalControl::Gain => {
                // Scale velocity per event by the nearest preceding
                // control value. If no value covers an event's tick,
                // leave the event untouched.
                events = events
                    .iter()
                    .map(|ev| {
                        if let Some(g) = nearest_value_at(&values, ev.event.start_tick) {
                            let new_vel = (f64::from(ev.event.velocity) * g)
                                .round()
                                .clamp(1.0, 127.0)
                                as u8;
                            let mut new_midi = ev.event;
                            new_midi.velocity = new_vel;
                            AnnotatedMidiEvent::new(
                                new_midi,
                                ev.decoration.clone(),
                                ev.sample.clone(),
                            )
                        } else {
                            ev.clone()
                        }
                    })
                    .collect();
                emit_cc_events(&ctrl, &values, &events, &mut cc_events);
            }
            TidalControl::Speed => {
                // Pitch-shift each event by 12 * log2(rate) semitones,
                // anchored at the nearest preceding control value.
                events = events
                    .iter()
                    .map(|ev| {
                        if let Some(rate) = nearest_value_at(&values, ev.event.start_tick) {
                            if rate > 0.0 {
                                let semis =
                                    (12.0 * rate.log2()).round() as i32;
                                let new_pitch = (i32::from(ev.event.pitch) + semis).clamp(0, 127)
                                    as u8;
                                let mut new_midi = ev.event;
                                new_midi.pitch = new_pitch;
                                AnnotatedMidiEvent::new(
                                    new_midi,
                                    ev.decoration.clone(),
                                    ev.sample.clone(),
                                )
                            } else {
                                ev.clone()
                            }
                        } else {
                            ev.clone()
                        }
                    })
                    .collect();
            }
            _ => {
                emit_cc_events(&ctrl, &values, &events, &mut cc_events);
            }
        }
    }

    cc_events.sort_by_key(|e| (e.tick, e.cc));
    dsp_events.sort_by_key(|e| e.tick);
    Ok((
        Pattern::from_events(events, base.name.clone()),
        cc_events,
        dsp_events,
    ))
}

/// Parse a DSP-targeted control's mini-notation values, interpreting
/// non-numeric tokens (notably the vowel-letter string `"a"`/`"e"`/
/// `"i"`/`"o"`/`"u"` for `vowel`) per the target's semantics.
///
/// For `vowel`, identifier tokens are mapped to the vowel index
/// 0..=4 by [`neume_dsp::Vowel::from_str`]. Numeric values pass
/// through as-is.
///
/// For every other DSP target, values are numeric (Hz, seconds,
/// 0..=1, integer cut groups, ...) and the standard
/// [`parse_control_pattern`] applies.
fn parse_dsp_control_values(
    ctrl: &TidalControl,
    mini: &str,
    bar_ticks: Ticks,
) -> Result<Vec<(Ticks, f64)>, TidalControlError> {
    if !matches!(ctrl, TidalControl::Vowel) {
        return parse_control_pattern(mini, bar_ticks);
    }
    // Vowel-specific: re-parse the mini-notation but allow identifier
    // tokens to map to their vowel index. Reuse the tidal_mini AST.
    let registry = ForeignRegistry::new();
    let schema = registry
        .parse(ForeignLanguage::TidalMini, mini.as_bytes(), "vowel.tidal")
        .map_err(|e| TidalControlError::MiniParse {
            control: ctrl.name().to_owned(),
            detail: format!("{e}"),
        })?;
    let ast = schema_to_ast(&schema)?;
    let mut out: Vec<(Ticks, f64)> = Vec::new();
    eval_vowel(&ast, 0, bar_ticks, &mut out);
    Ok(out)
}

fn eval_vowel(node: &MiniNode, cursor: Ticks, span: Ticks, out: &mut Vec<(Ticks, f64)>) {
    match node {
        MiniNode::Rest | MiniNode::Elongation => {}
        MiniNode::Number(n) => out.push((cursor, *n)),
        MiniNode::Event { name, sample: _ } => {
            // Map vowel letter to index 0..=4. Anything else collapses
            // to vowel 0 (the default vowel `a`).
            let idx = match name.trim().to_ascii_lowercase().as_str() {
                "a" => 0.0,
                "e" => 1.0,
                "i" => 2.0,
                "o" => 3.0,
                "u" => 4.0,
                _ => name.parse::<f64>().unwrap_or(0.0),
            };
            out.push((cursor, idx));
        }
        MiniNode::Sequence(steps) => {
            let weights: Vec<f64> = steps
                .iter()
                .map(|s| match s {
                    MiniNode::Elongate(_, n) => *n,
                    MiniNode::Elongation => 0.0,
                    _ => 1.0,
                })
                .collect();
            let total: f64 = weights.iter().sum();
            if total <= 0.0 {
                return;
            }
            let mut local = cursor;
            for (s, w) in steps.iter().zip(weights.iter()) {
                if matches!(s, MiniNode::Elongation) {
                    continue;
                }
                let sub = (span as f64 * (w / total)).round() as Ticks;
                eval_vowel(s, local, sub, out);
                local += sub;
            }
        }
        MiniNode::Alternation(alts) => {
            if let Some(first) = alts.first() {
                eval_vowel(first, cursor, span, out);
            }
        }
        MiniNode::Polymetric { layers, .. } => {
            for layer in layers {
                let mut subspan = span;
                if !layer.is_empty() {
                    subspan /= layer.len() as Ticks;
                }
                let mut local = cursor;
                for s in layer {
                    eval_vowel(s, local, subspan, out);
                    local += subspan;
                }
            }
        }
        MiniNode::Repeat(inner, n) => {
            let n_round = (*n).max(1.0).round() as i64;
            if n_round == 0 {
                return;
            }
            let sub = span / n_round;
            for i in 0..n_round {
                eval_vowel(inner, cursor + i * sub, sub, out);
            }
        }
        MiniNode::Divide(inner, _)
        | MiniNode::Elongate(inner, _)
        | MiniNode::Probability(inner, _) => eval_vowel(inner, cursor, span, out),
        MiniNode::Replicate(inner, n) => {
            let n = (*n).max(1) as i64;
            let sub = span / n;
            for i in 0..n {
                eval_vowel(inner, cursor + i * sub, sub, out);
            }
        }
        MiniNode::Euclidean {
            inner,
            beats,
            steps,
            rotation,
        } => {
            let mask = crate::bridges::tidal_mini_full::bjorklund(*beats, *steps);
            let mask = {
                let mut v = mask;
                let r = (rotation.unwrap_or(0) as usize) % v.len().max(1);
                v.rotate_left(r);
                v
            };
            let n = *steps as i64;
            if n == 0 {
                return;
            }
            let sub = span / n;
            for (i, on) in mask.iter().enumerate() {
                if *on {
                    eval_vowel(inner, cursor + (i as i64) * sub, sub, out);
                }
            }
        }
    }
}

fn nearest_value_at(values: &[(Ticks, f64)], tick: Ticks) -> Option<f64> {
    let mut best: Option<(Ticks, f64)> = None;
    for (t, v) in values {
        if *t <= tick {
            best = Some((*t, *v));
        } else {
            break;
        }
    }
    best.map(|(_, v)| v)
}

fn emit_cc_events(
    ctrl: &TidalControl,
    values: &[(Ticks, f64)],
    events: &[AnnotatedMidiEvent],
    out: &mut Vec<TidalControlEvent>,
) {
    let Some(cc) = control_midi_cc(ctrl) else {
        return;
    };
    // Find the channel from the first event; default to 0.
    let channel = events.first().map(|e| e.event.channel).unwrap_or(0);
    for (tick, value) in values {
        out.push(TidalControlEvent {
            tick: *tick,
            cc,
            value: value_to_cc_byte(ctrl, *value),
            channel,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::{BAR, QUARTER};
    use neume_core::Event;

    fn mk_event(start: Ticks, pitch: u8, vel: u8) -> AnnotatedMidiEvent {
        AnnotatedMidiEvent::from_midi(MidiEvent::new(start, QUARTER, pitch, vel, 0).unwrap())
    }

    #[test]
    fn from_name_covers_all_recognised_controls() {
        for n in [
            "gain",
            "pan",
            "room",
            "dry",
            "lpf",
            "hpf",
            "bpf",
            "resonance",
            "attack",
            "release",
            "sustain",
            "hold",
            "speed",
            "vowel",
            "cut",
            "shape",
            "crush",
            "coarse",
            "delay",
            "delaytime",
            "delayfeedback",
            "orbit",
        ] {
            let c = TidalControl::from_name(n);
            assert!(!matches!(c, TidalControl::Unknown(_)), "missing: {n}");
            assert_eq!(c.name(), n);
        }
        assert!(matches!(
            TidalControl::from_name("nonexistent"),
            TidalControl::Unknown(_)
        ));
    }

    #[test]
    fn cc_mapping_covers_standard_midi() {
        assert_eq!(control_midi_cc(&TidalControl::Gain), Some(7));
        assert_eq!(control_midi_cc(&TidalControl::Pan), Some(10));
        assert_eq!(control_midi_cc(&TidalControl::Lpf), Some(74));
        assert_eq!(control_midi_cc(&TidalControl::Resonance), Some(71));
        assert_eq!(control_midi_cc(&TidalControl::Attack), Some(73));
        assert_eq!(control_midi_cc(&TidalControl::Release), Some(72));
        assert_eq!(control_midi_cc(&TidalControl::Room), Some(91));
        // Controls without a standard CC.
        assert!(control_midi_cc(&TidalControl::Vowel).is_none());
        assert!(control_midi_cc(&TidalControl::Crush).is_none());
        assert!(control_midi_cc(&TidalControl::Hpf).is_none());
    }

    #[test]
    fn parse_control_pattern_evaluates_numeric_steps() {
        // "0.5 1.0 0.25" → three numeric values across the bar.
        let values = parse_control_pattern("0.5 1.0 0.25", BAR).unwrap();
        assert_eq!(values.len(), 3);
        assert_eq!(values[0].1, 0.5);
        assert_eq!(values[1].1, 1.0);
        assert_eq!(values[2].1, 0.25);
    }

    #[test]
    fn parse_control_pattern_with_rest_skips() {
        let values = parse_control_pattern("0.5 ~ 0.75", BAR).unwrap();
        // Rest at slot 1 produces no value; only 2 emitted.
        assert_eq!(values.len(), 2);
    }

    #[test]
    fn value_to_cc_byte_for_gain_scales_linearly() {
        assert_eq!(value_to_cc_byte(&TidalControl::Gain, 0.0), 0);
        assert_eq!(value_to_cc_byte(&TidalControl::Gain, 0.5), 64);
        assert_eq!(value_to_cc_byte(&TidalControl::Gain, 1.0), 127);
        // Out of range clamped.
        assert_eq!(value_to_cc_byte(&TidalControl::Gain, 2.0), 127);
        assert_eq!(value_to_cc_byte(&TidalControl::Gain, -1.0), 0);
    }

    #[test]
    fn value_to_cc_byte_for_lpf_log_scales_frequency() {
        // 20 Hz → 0, 20 kHz → 127, 632 Hz → ~middle.
        assert_eq!(value_to_cc_byte(&TidalControl::Lpf, 20.0), 0);
        assert_eq!(value_to_cc_byte(&TidalControl::Lpf, 20_000.0), 127);
        let mid = value_to_cc_byte(&TidalControl::Lpf, 632.0);
        // ln(632/20) / ln(20000/20) ≈ 0.5, so CC ≈ 64.
        assert!((50..=75).contains(&mid), "midpoint LPF = {mid}");
    }

    #[test]
    fn apply_gain_scales_event_velocity() {
        let base = Pattern::from_events(
            [mk_event(0, 60, 80), mk_event(QUARTER, 62, 80)],
            "p",
        );
        let mut ctrls = BTreeMap::new();
        ctrls.insert("gain".to_owned(), "0.5".to_owned());
        let (scaled, ccs, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        // Both events get their velocity halved.
        for ev in scaled.events() {
            assert_eq!(ev.event.velocity, 40);
        }
        // CC 7 events emitted at the control-pattern's ticks.
        assert!(ccs.iter().any(|e| e.cc == 7));
    }

    #[test]
    fn apply_pan_emits_cc10_events() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("pan".to_owned(), "0.0 1.0".to_owned());
        let (_, ccs, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let pan_events: Vec<&TidalControlEvent> =
            ccs.iter().filter(|e| e.cc == 10).collect();
        assert_eq!(pan_events.len(), 2);
        assert_eq!(pan_events[0].value, 0);
        assert_eq!(pan_events[1].value, 127);
    }

    #[test]
    fn apply_speed_pitch_shifts_events() {
        // speed 2.0 → 12 * log2(2) = 12 semitones up.
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("speed".to_owned(), "2".to_owned());
        let (shifted, _, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        assert_eq!(shifted.events()[0].event.pitch, 72);
    }

    #[test]
    fn apply_speed_half_pitch_drops_octave() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("speed".to_owned(), "0.5".to_owned());
        let (shifted, _, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        assert_eq!(shifted.events()[0].event.pitch, 48);
    }

    #[test]
    fn apply_lpf_emits_cc74_events_log_scaled() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("lpf".to_owned(), "20 20000".to_owned());
        let (_, ccs, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let lpf: Vec<&TidalControlEvent> = ccs.iter().filter(|e| e.cc == 74).collect();
        assert_eq!(lpf.len(), 2);
        assert_eq!(lpf[0].value, 0);   // 20 Hz → 0
        assert_eq!(lpf[1].value, 127); // 20 kHz → 127
    }

    #[test]
    fn apply_multiple_controls_combines_effects() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("gain".to_owned(), "0.5".to_owned());
        ctrls.insert("pan".to_owned(), "0.5".to_owned());
        ctrls.insert("lpf".to_owned(), "1000".to_owned());
        let (scaled, ccs, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        // Velocity scaled.
        assert_eq!(scaled.events()[0].event.velocity, 50);
        // CC events for each emitting control.
        let unique_ccs: std::collections::HashSet<u8> = ccs.iter().map(|e| e.cc).collect();
        assert!(unique_ccs.contains(&7));  // gain
        assert!(unique_ccs.contains(&10)); // pan
        assert!(unique_ccs.contains(&74)); // lpf
    }

    #[test]
    fn unknown_control_passes_through_without_panic() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("vendorx".to_owned(), "0.7".to_owned());
        let (out, ccs, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        // Pattern unchanged (no recognised semantic).
        assert_eq!(out.events()[0].event.velocity, 100);
        // No CC events emitted (Unknown has no MIDI CC).
        assert!(ccs.is_empty());
    }

    #[test]
    fn pattern_control_evolves_velocity_over_time() {
        // gain "0.5 1.0" — half-volume on the first half-bar event,
        // full-volume on the second.
        let base = Pattern::from_events(
            [mk_event(0, 60, 100), mk_event(BAR / 2, 62, 100)],
            "p",
        );
        let mut ctrls = BTreeMap::new();
        ctrls.insert("gain".to_owned(), "0.5 1.0".to_owned());
        let (scaled, _, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        assert_eq!(scaled.events()[0].event.velocity, 50);
        assert_eq!(scaled.events()[1].event.velocity, 100);
    }

    #[test]
    fn euclidean_control_pattern_emits_at_each_beat() {
        // gain "1.0(3,8)" — Euclidean rhythm on the gain pattern.
        // Should emit 3 CC events at the bjorklund positions.
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("gain".to_owned(), "1.0(3,8)".to_owned());
        let (_, ccs, _dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let gain_ccs: Vec<&TidalControlEvent> = ccs.iter().filter(|e| e.cc == 7).collect();
        assert_eq!(gain_ccs.len(), 3);
    }

    // ───────────────────────────────────────────────────────────────
    // DSP-routing tests — controls that target native neume-dsp
    // modules rather than MIDI CCs.
    // ───────────────────────────────────────────────────────────────

    #[test]
    fn dsp_target_table_covers_all_native_routes() {
        assert_eq!(
            control_dsp_target(&TidalControl::Hpf),
            Some(DspTarget::HpfCutoff)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Bpf),
            Some(DspTarget::BpfCutoff)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Shape),
            Some(DspTarget::SaturatorDrive)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Crush),
            Some(DspTarget::BitCrushBits)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Vowel),
            Some(DspTarget::FormantVowel)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Coarse),
            Some(DspTarget::CoarsePitchSemitones)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Delay),
            Some(DspTarget::DelayMix)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::DelayTime),
            Some(DspTarget::DelayTime)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::DelayFeedback),
            Some(DspTarget::DelayFeedback)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Hold),
            Some(DspTarget::EnvelopeHold)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Sustain),
            Some(DspTarget::EnvelopeSustain)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Cut),
            Some(DspTarget::VoiceCutGroup)
        );
        assert_eq!(
            control_dsp_target(&TidalControl::Orbit),
            Some(DspTarget::Orbit)
        );
        // MIDI-CC controls don't have a DSP target.
        assert!(control_dsp_target(&TidalControl::Gain).is_none());
        assert!(control_dsp_target(&TidalControl::Pan).is_none());
        assert!(control_dsp_target(&TidalControl::Lpf).is_none());
    }

    #[test]
    fn hpf_emits_dsp_events_not_cc() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("hpf".to_owned(), "200 800 2000".to_owned());
        let (_, ccs, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        // No CC events for hpf.
        assert!(ccs.is_empty(), "hpf should not emit MIDI CC");
        // Three DSP events at the three control-pattern ticks.
        let hpf_evs: Vec<&DspParameterEvent> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::HpfCutoff)
            .collect();
        assert_eq!(hpf_evs.len(), 3);
        assert_eq!(hpf_evs[0].value, 200.0);
        assert_eq!(hpf_evs[1].value, 800.0);
        assert_eq!(hpf_evs[2].value, 2000.0);
    }

    #[test]
    fn crush_emits_bit_crush_bits_events() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("crush".to_owned(), "4 8 16".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let crush_evs: Vec<&DspParameterEvent> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::BitCrushBits)
            .collect();
        assert_eq!(crush_evs.len(), 3);
        assert_eq!(crush_evs[0].value, 4.0);
        assert_eq!(crush_evs[1].value, 8.0);
        assert_eq!(crush_evs[2].value, 16.0);
    }

    #[test]
    fn vowel_parses_letter_aliases_to_indices() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("vowel".to_owned(), "a e i o u".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let vowels: Vec<f64> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::FormantVowel)
            .map(|e| e.value)
            .collect();
        assert_eq!(vowels, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn delay_routes_three_separate_parameters() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("delay".to_owned(), "0.4".to_owned());
        ctrls.insert("delaytime".to_owned(), "0.125".to_owned());
        ctrls.insert("delayfeedback".to_owned(), "0.6".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let targets: std::collections::HashSet<DspTarget> =
            dsps.iter().map(|e| e.target.clone()).collect();
        assert!(targets.contains(&DspTarget::DelayMix));
        assert!(targets.contains(&DspTarget::DelayTime));
        assert!(targets.contains(&DspTarget::DelayFeedback));
    }

    #[test]
    fn coarse_routes_to_coarse_pitch_semitones() {
        // Tidal's `coarse` is a positive-integer parameter (the
        // sample-rate-style downsample step count); negative
        // semitone shifts use other mechanisms. The DSP target
        // accepts the value as-is.
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("coarse".to_owned(), "0 7 12".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let vals: Vec<f64> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::CoarsePitchSemitones)
            .map(|e| e.value)
            .collect();
        assert_eq!(vals, vec![0.0, 7.0, 12.0]);
    }

    #[test]
    fn shape_routes_to_saturator_drive() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("shape".to_owned(), "0.3 0.8".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let vals: Vec<f64> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::SaturatorDrive)
            .map(|e| e.value)
            .collect();
        assert_eq!(vals, vec![0.3, 0.8]);
    }

    #[test]
    fn cut_and_orbit_route_to_their_targets() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("cut".to_owned(), "1 2 3".to_owned());
        ctrls.insert("orbit".to_owned(), "0".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        assert_eq!(
            dsps.iter().filter(|e| e.target == DspTarget::VoiceCutGroup).count(),
            3
        );
        assert_eq!(
            dsps.iter().filter(|e| e.target == DspTarget::Orbit).count(),
            1
        );
    }

    #[test]
    fn hold_and_sustain_route_to_envelope_targets() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("hold".to_owned(), "0.05".to_owned());
        ctrls.insert("sustain".to_owned(), "0.7".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        let hold_vals: Vec<f64> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::EnvelopeHold)
            .map(|e| e.value)
            .collect();
        let sustain_vals: Vec<f64> = dsps
            .iter()
            .filter(|e| e.target == DspTarget::EnvelopeSustain)
            .map(|e| e.value)
            .collect();
        assert_eq!(hold_vals, vec![0.05]);
        assert_eq!(sustain_vals, vec![0.7]);
    }

    #[test]
    fn dsp_event_to_chain_target_filters_non_chain_targets() {
        // Chain-applicable: every effects-chain target.
        assert!(dsp_event_to_chain_target(&DspTarget::HpfCutoff).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::BpfCutoff).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::SaturatorDrive).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::BitCrushBits).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::FormantVowel).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::CoarsePitchSemitones).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::DelayMix).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::DelayTime).is_some());
        assert!(dsp_event_to_chain_target(&DspTarget::DelayFeedback).is_some());
        // Non-chain: envelope, voice, routing.
        assert!(dsp_event_to_chain_target(&DspTarget::EnvelopeHold).is_none());
        assert!(dsp_event_to_chain_target(&DspTarget::EnvelopeSustain).is_none());
        assert!(dsp_event_to_chain_target(&DspTarget::VoiceCutGroup).is_none());
        assert!(dsp_event_to_chain_target(&DspTarget::Orbit).is_none());
    }

    #[test]
    fn apply_dsp_events_drives_effect_chain() {
        let mut chain = neume_dsp::EffectChain::new(48_000.0);
        let events = vec![
            DspParameterEvent {
                tick: 0,
                target: DspTarget::HpfCutoff,
                value: 500.0,
            },
            DspParameterEvent {
                tick: 100,
                target: DspTarget::BitCrushBits,
                value: 6.0,
            },
            DspParameterEvent {
                tick: 200,
                target: DspTarget::FormantVowel,
                value: 2.0,
            },
            // These get filtered out (non-chain).
            DspParameterEvent {
                tick: 300,
                target: DspTarget::EnvelopeHold,
                value: 0.1,
            },
            DspParameterEvent {
                tick: 400,
                target: DspTarget::VoiceCutGroup,
                value: 1.0,
            },
        ];
        let applied = apply_dsp_events_to_chain(&mut chain, &events);
        assert_eq!(applied, 3, "exactly the 3 chain-applicable events");
        // Chain processes finite audio after parameter updates.
        for _ in 0..100 {
            let (l, _) = chain.process_stereo(0.5, 0.5);
            assert!(l.is_finite());
        }
    }

    #[test]
    fn control_to_param_automation_lifts_mini_notation_to_piecewise_param() {
        // `gain "0.2 0.6 1.0"` over one bar: three quarter-bar
        // samples at ticks 0, BAR/3 (rounded to nearest tick step),
        // and 2*BAR/3.
        let auto = control_to_param_automation("0.2 0.6 1.0", BAR).unwrap();
        // Three segments tiling [0, BAR).
        assert_eq!(auto.segments().len(), 3);
        // Sample values preserved at their sample ticks (the
        // `parse_control_pattern` evaluator quantises ticks to
        // integer offsets via `(span * w/total).round()` — the
        // values at the start of each segment match the source).
        let first = auto.segments()[0];
        let second = auto.segments()[1];
        let third = auto.segments()[2];
        assert_eq!(first.value, 0.2);
        assert_eq!(second.value, 0.6);
        assert_eq!(third.value, 1.0);
        // The first segment starts at 0 and the last segment ends
        // at BAR.
        assert_eq!(first.range.start, 0);
        assert_eq!(third.range.end, BAR);
    }

    #[test]
    fn control_to_param_automation_empty_for_all_rests() {
        let auto = control_to_param_automation("~ ~ ~", BAR).unwrap();
        assert!(auto.is_empty());
    }

    #[test]
    fn control_to_param_automation_single_value_spans_whole_bar() {
        let auto = control_to_param_automation("0.5", BAR).unwrap();
        assert_eq!(auto.segments().len(), 1);
        assert_eq!(auto.segments()[0].range.start, 0);
        assert_eq!(auto.segments()[0].range.end, BAR);
        assert_eq!(auto.segments()[0].value, 0.5);
    }

    /// The lift satisfies hold-last semantics: between samples, the
    /// automation holds the most-recent value. This is the same
    /// semantic that `apply_controls_to_pattern` already gives
    /// per-event via `nearest_value_at`.
    #[test]
    fn control_to_param_automation_holds_last_value_between_samples() {
        let auto = control_to_param_automation("0.2 0.8", BAR).unwrap();
        // First segment value at any tick before the second sample
        // boundary.
        assert_eq!(auto.at(0), 0.2);
        assert_eq!(auto.at(BAR / 4), 0.2);
        // Second segment value past the boundary.
        assert_eq!(auto.at(BAR / 2), 0.8);
        assert_eq!(auto.at(3 * BAR / 4), 0.8);
    }

    #[test]
    fn end_to_end_tidal_source_to_chain_pipeline() {
        // Build a Tidal-like control map, apply it to a base pattern,
        // route the resulting DspParameterEvents to an EffectChain.
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("hpf".to_owned(), "200 1000".to_owned());
        ctrls.insert("crush".to_owned(), "4 8".to_owned());
        ctrls.insert("vowel".to_owned(), "a e".to_owned());
        ctrls.insert("delaytime".to_owned(), "0.125".to_owned());
        let (_, _, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();

        let mut chain = neume_dsp::EffectChain::new(48_000.0);
        let applied = apply_dsp_events_to_chain(&mut chain, &dsps);
        // Each control produces at least one event, all chain-targeted.
        assert!(applied >= 4, "expected ≥4 chain events; got {applied}");
        // Audio still finite after parameter updates.
        for _ in 0..1000 {
            let (l, _) = chain.process_stereo(0.3, 0.3);
            assert!(l.is_finite());
        }
    }

    /// **Operational closure of the categorical pipeline.**
    ///
    /// Verifies the full chain
    ///
    /// ```text
    /// Tidal source → control mini-notation
    ///   → control_to_param_automation
    ///     → ParamAutomation
    ///       → Effect::param_automation
    ///         → Term::perform + bind  (free monad over Effect)
    ///           → run(term, ParamHandler)
    ///             → registry of parameters
    ///               → per-tick value_at
    ///                 → EffectChain::set_param
    ///                   → process_stereo
    ///                     → finite audio output
    /// ```
    ///
    /// Each transition is a typed pure function with a documented
    /// law; the test composes them all and witnesses that the
    /// composition produces finite, parameter-modulated audio.
    #[test]
    fn full_term_handler_pipeline_from_tidal_to_audio() {
        use neume_effect::{run, Effect, ParamHandler, Term};

        // Step 1: lift two Tidal control patterns to ParamAutomation.
        let hpf_auto = control_to_param_automation_named("hpf", "200 800 2000", BAR).unwrap();
        let vowel_auto = control_to_param_automation_named("vowel", "a e i", BAR).unwrap();

        // Step 2: wrap into Param-family Effects.
        let hpf_eff = Effect::param_automation("hpf", &hpf_auto);
        let vowel_eff = Effect::param_automation("vowel", &vowel_auto);

        // Step 3: build a Term threading both Effects via bind.
        let term: Term<()> = Term::perform(hpf_eff, |_| ())
            .bind(move |_| Term::perform(vowel_eff, |_| ()));

        // Step 4: run the Term through ParamHandler.
        let mut handler = ParamHandler::new();
        run(term, &mut handler).expect("term runs to completion");

        // Step 5: verify the handler captured both parameters with
        // their automation curves.
        assert_eq!(handler.len(), 2);
        // hpf: 3 samples — at(0)=200, at(BAR/3-ish)=800, at(2*BAR/3-ish)=2000.
        let hpf_at_zero = handler.value_at("hpf", 0).unwrap();
        let hpf_at_end = handler.value_at("hpf", BAR - 1).unwrap();
        assert_eq!(hpf_at_zero, 200.0);
        assert_eq!(hpf_at_end, 2000.0); // last sample held to end.
        // vowel at end = 'i' (index 2).
        let vowel_at_end = handler.value_at("vowel", BAR - 1).unwrap();
        assert_eq!(vowel_at_end, 2.0);

        // Step 6: drive an EffectChain per audio block from the
        // handler's per-tick query.
        let mut chain = neume_dsp::EffectChain::new(48_000.0);
        // Iterate audio-block boundaries: 4 blocks of 0.125 BAR each
        // covering the full bar.
        let blocks_per_bar = 4;
        let block_size_ticks = BAR / blocks_per_bar;
        for block in 0..blocks_per_bar {
            let block_tick = block * block_size_ticks;
            // Per-block param resolve + chain update.
            if let Some(v) = handler.value_at("hpf", block_tick) {
                chain.set_param(neume_dsp::ChainTarget::HpfCutoff, v);
            }
            if let Some(v) = handler.value_at("vowel", block_tick) {
                chain.set_param(neume_dsp::ChainTarget::FormantVowel, v);
            }
            // Process 1024 samples per block — full audio-rate
            // exercise of the chain at the active parameters.
            for _ in 0..1024 {
                let (l, r) = chain.process_stereo(0.3, 0.3);
                assert!(
                    l.is_finite() && r.is_finite(),
                    "non-finite audio at block {block}"
                );
            }
        }
    }

    /// Composition law check: routing the same Tidal control through
    /// the discrete-event path (`apply_controls_to_pattern` →
    /// `DspParameterEvent`s) and the piecewise path
    /// (`control_to_param_automation` → `ParamHandler` →
    /// `value_at`) produces the same active value at every
    /// sample-aligned tick.
    ///
    /// This is the commutativity proof for the diagram:
    ///
    /// ```text
    /// mini-notation ─── parse_control_pattern ───→ Vec<(Tick, f64)>
    ///       │                                            │
    ///       │                                            │
    ///       │ ↓ DspParameterEvent stream                 │ ↓ from_samples
    ///       │   (per-event "set X at tick")              │   ParamAutomation
    ///       │                                            │
    ///       ▼                                            ▼
    /// EffectChain.set_param(target, value)        ParamAutomation.at(tick)
    ///         │                                          │
    ///         └──────── same active value ───────────────┘
    /// ```
    #[test]
    fn discrete_and_piecewise_paths_agree_at_sample_ticks() {
        let mini = "0.2 0.6 1.0";
        // Path A: discrete DspParameterEvent stream.
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        ctrls.insert("hpf".to_owned(), mini.to_owned());
        let (_, _, dsp_events) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        // Filter to hpf-target events in tick order.
        let mut hpf_events: Vec<&DspParameterEvent> = dsp_events
            .iter()
            .filter(|e| e.target == DspTarget::HpfCutoff)
            .collect();
        hpf_events.sort_by_key(|e| e.tick);

        // Path B: piecewise ParamAutomation.
        let auto = control_to_param_automation(mini, BAR).unwrap();

        // Both paths must agree on every sample-aligned tick.
        for ev in &hpf_events {
            assert_eq!(
                auto.at(ev.tick),
                ev.value,
                "diagram fails to commute at tick {}: discrete={} piecewise={}",
                ev.tick,
                ev.value,
                auto.at(ev.tick)
            );
        }
        // And the segment count matches the event count (one
        // segment per discrete sample).
        assert_eq!(auto.segments().len(), hpf_events.len());
    }

    #[test]
    fn mixed_cc_and_dsp_controls_route_independently() {
        let base = Pattern::from_events([mk_event(0, 60, 100)], "p");
        let mut ctrls = BTreeMap::new();
        // gain → CC, hpf → DSP, lpf → CC, crush → DSP.
        ctrls.insert("gain".to_owned(), "0.7".to_owned());
        ctrls.insert("hpf".to_owned(), "500".to_owned());
        ctrls.insert("lpf".to_owned(), "3000".to_owned());
        ctrls.insert("crush".to_owned(), "6".to_owned());
        let (scaled, ccs, dsps) = apply_controls_to_pattern(&base, &ctrls, BAR).unwrap();
        // CC events for gain and lpf.
        assert!(ccs.iter().any(|e| e.cc == 7));
        assert!(ccs.iter().any(|e| e.cc == 74));
        // DSP events for hpf and crush.
        assert!(dsps.iter().any(|e| e.target == DspTarget::HpfCutoff));
        assert!(dsps.iter().any(|e| e.target == DspTarget::BitCrushBits));
        // Gain still scaled the velocity.
        assert!(scaled.events()[0].event.velocity < 100);
    }
}
