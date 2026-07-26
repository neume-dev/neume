//! `PatternTransform` trait implementations for every built-in pattern transformation.
//!
//! Each transformation is reified as a unit struct implementing
//! [`crate::registry::PatternTransform`]. The registry built by [`default_registry`]
//! contains every name the historical `apply_transform` match dispatched on plus
//! the motif group-action and reduction transform names.

use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};
use std::sync::Arc;

use crate::registry::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
    PatternTransformRegistry, expect_f64, expect_i32, expect_list, expect_u32, opt_f64, opt_i64,
    opt_list, opt_symbol, opt_u64,
};
use crate::{GraceDirection, PatternTransformTarget, PhraseContour};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn bars_to_ticks(bars: i32, bar_ticks: Ticks) -> Ticks {
    Ticks::from(bars) * bar_ticks
}

// ---------------------------------------------------------------------------
// Pitch + timing primitives
// ---------------------------------------------------------------------------

/// `transpose(semitones: i32)` -- shift every pitch by `semitones`.
pub struct Transpose;
impl crate::registry::PatternTransform for Transpose {
    fn name(&self) -> &str {
        "transpose"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let n = expect_i32(args, 0, self.name())?;
        Ok((p.transpose(n), ctx.span))
    }
}

/// `octave(octaves: i32)` -- shift every pitch by `octaves * 12`.
pub struct Octave;
impl crate::registry::PatternTransform for Octave {
    fn name(&self) -> &str {
        "octave"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let n = expect_i32(args, 0, self.name())?;
        Ok((p.transpose(n * 12), ctx.span))
    }
}

/// `delay(amount: i32, unit?: :bars|:beats|:ticks)` -- shift the pattern
/// forward; the span grows by the offset so concatenations stay synced.
pub struct Delay;
impl crate::registry::PatternTransform for Delay {
    fn name(&self) -> &str {
        "delay"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let amount = expect_i32(args, 0, self.name())?;
        let (offset, extends_span) = match args.get(1) {
            None => (bars_to_ticks(amount, ctx.bar_ticks()), true),
            Some(PatternTransformArg::Symbol(unit) | PatternTransformArg::Str(unit))
                if unit == "bars" =>
            {
                (bars_to_ticks(amount, ctx.bar_ticks()), true)
            }
            Some(PatternTransformArg::Symbol(unit) | PatternTransformArg::Str(unit))
                if unit == "beats" =>
            {
                (
                    Ticks::from(amount).saturating_mul(Ticks::from(ctx.ppq)),
                    true,
                )
            }
            Some(PatternTransformArg::Symbol(unit) | PatternTransformArg::Str(unit))
                if unit == "ticks" =>
            {
                (Ticks::from(amount), false)
            }
            Some(other) => {
                return Err(PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 1,
                    message: format!("expected :bars, :beats, or :ticks, got {other:?}"),
                });
            }
        };
        Ok((
            p.shift(offset),
            if extends_span {
                ctx.span + offset
            } else {
                ctx.span
            },
        ))
    }
}

/// `repeat(n: u32)` -- repeat the pattern `n` times spaced by the input span.
pub struct Repeat;
impl crate::registry::PatternTransform for Repeat {
    fn name(&self) -> &str {
        "repeat"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let n = expect_u32(args, 0, self.name())?;
        let period = ctx.span.max(ctx.bar_ticks());
        Ok((p.repeat(n, period), ctx.span * Ticks::from(n)))
    }
}

/// `channel(n: u32)` -- route every event to MIDI channel `n & 0xF`.
pub struct Channel;
impl crate::registry::PatternTransform for Channel {
    fn name(&self) -> &str {
        "channel"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let n = expect_u32(args, 0, self.name())?;
        Ok((p.with_channel((n & 0x0F) as u8), ctx.span))
    }
}

// ---------------------------------------------------------------------------
// Humanise / swing / drift / accent / ghost
// ---------------------------------------------------------------------------

/// `humanize(timing: u32, velocity: u32, [seed: u64])`.
pub struct Humanize;
impl crate::registry::PatternTransform for Humanize {
    fn name(&self) -> &str {
        "humanize"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let timing = expect_u32(args, 0, self.name())?;
        let velocity = expect_u32(args, 1, self.name())?;
        let positional = opt_u64(args, 2);
        let pattern = ctx.explicit_seed(positional).map_or_else(
            || {
                crate::humanize::humanize_from_path(
                    p,
                    timing,
                    velocity,
                    &ctx.stochastic_path(self.name()),
                )
            },
            |seed| crate::humanize::humanize(p, timing, velocity, Some(seed)),
        );
        Ok((pattern, ctx.span))
    }
}

/// `swing(ticks: i32, [grid: i32 = ppq])`.
pub struct Swing;
impl crate::registry::PatternTransform for Swing {
    fn name(&self) -> &str {
        "swing"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let swing_ticks = i64::from(expect_i32(args, 0, self.name())?);
        let grid = args
            .get(1)
            .and_then(|a| match a {
                PatternTransformArg::Int(n) => Some(i64::from(*n)),
                PatternTransformArg::UInt(n) => Some(i64::from(*n)),
                PatternTransformArg::Float(f) => Some(*f as i64),
                _ => None,
            })
            .unwrap_or_else(|| Ticks::from(ctx.ppq));
        Ok((
            crate::swing::swing(p, swing_ticks, grid, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

/// `fade_in(start_bar: i32, end_bar: i32, min_velocity: u32)`.
pub struct FadeIn;
impl crate::registry::PatternTransform for FadeIn {
    fn name(&self) -> &str {
        "fade_in"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let start_bar = i64::from(expect_i32(args, 0, self.name())?);
        let end_bar = i64::from(expect_i32(args, 1, self.name())?);
        let min_velocity = expect_u32(args, 2, self.name())? as u8;
        Ok((
            crate::fade::fade_in(p, start_bar, end_bar, min_velocity, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

/// `fade_out(start_bar: i32, end_bar: i32, min_velocity: u32)`.
pub struct FadeOut;
impl crate::registry::PatternTransform for FadeOut {
    fn name(&self) -> &str {
        "fade_out"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let start_bar = i64::from(expect_i32(args, 0, self.name())?);
        let end_bar = i64::from(expect_i32(args, 1, self.name())?);
        let min_velocity = expect_u32(args, 2, self.name())? as u8;
        Ok((
            crate::fade::fade_out(p, start_bar, end_bar, min_velocity, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

/// `velocity_arc(start_bar, end_bar, peak_bar?, min_scale?)`.
pub struct VelocityArc;
impl crate::registry::PatternTransform for VelocityArc {
    fn name(&self) -> &str {
        "velocity_arc"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let start_bar = i64::from(expect_i32(args, 0, self.name())?);
        let end_bar = i64::from(expect_i32(args, 1, self.name())?);
        let peak_bar = args.get(2).and_then(|a| match a {
            PatternTransformArg::Int(n) => Some(i64::from(*n)),
            PatternTransformArg::UInt(n) => Some(i64::from(*n)),
            PatternTransformArg::Float(f) => Some(*f as i64),
            _ => None,
        });
        let min_scale = args
            .get(3)
            .and_then(|a| match a {
                PatternTransformArg::Float(f) => Some(*f),
                PatternTransformArg::Int(n) => Some(f64::from(*n)),
                PatternTransformArg::UInt(n) => Some(f64::from(*n)),
                _ => None,
            })
            .unwrap_or(0.5)
            .clamp(0.0, 2.0);
        Ok((
            crate::fade::velocity_arc(p, start_bar, end_bar, peak_bar, min_scale, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

/// `vinyl_drift(amount: f64, [seed: u64])`.
pub struct VinylDrift;
impl crate::registry::PatternTransform for VinylDrift {
    fn name(&self) -> &str {
        "vinyl_drift"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let amount = expect_u32(args, 0, self.name())?;
        let seed = Some(ctx.stochastic_seed(self.name(), opt_u64(args, 1)));
        let period = opt_u64(args, 2)
            .and_then(|value| Ticks::try_from(value).ok())
            .unwrap_or(0);
        Ok((
            crate::timing::apply_vinyl_drift_periodic(p, amount, seed, period),
            ctx.span,
        ))
    }
}

// ---------------------------------------------------------------------------
// Strip / accent / ghost / grace / approach / phrase / noise / push_pull
// ---------------------------------------------------------------------------

/// `strip(start_bar: i32, end_bar: i32)` -- delete events landing in
/// `[start_bar, end_bar)` (in bars).
pub struct Strip;
impl crate::registry::PatternTransform for Strip {
    fn name(&self) -> &str {
        "strip"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let start_bar = i64::from(expect_i32(args, 0, self.name())?);
        let end_bar = i64::from(expect_i32(args, 1, self.name())?);
        Ok((
            crate::strip::strip(p, start_bar, end_bar, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

/// `accent(offsets: [i32], [grid: i32 = ppq/4], [strength: f64 = 1.0])`.
pub struct Accent;
impl crate::registry::PatternTransform for Accent {
    fn name(&self) -> &str {
        "accent"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let offset_args = opt_list(args, 0);
        let offsets: Vec<i32> = offset_args
            .iter()
            .filter_map(|a| match a {
                PatternTransformArg::Int(n) => Some(*n),
                PatternTransformArg::UInt(n) => i32::try_from(*n).ok(),
                PatternTransformArg::Float(f) => Some(*f as i32),
                _ => None,
            })
            .collect();
        let grid = opt_i64(args, 1).unwrap_or_else(|| Ticks::from(ctx.ppq) / 4);
        let strength = opt_f64(args, 2).unwrap_or(1.0);
        Ok((
            crate::accent::apply_accent_pattern(p, &offsets, grid, strength, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

/// `ghost(positions: [i64], velocity: u32, [grid: i64 = ppq/4], [duration: i64?])`.
pub struct Ghost;
impl crate::registry::PatternTransform for Ghost {
    fn name(&self) -> &str {
        "ghost"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let pos_args = opt_list(args, 0);
        let positions: Vec<i64> = pos_args
            .iter()
            .filter_map(|a| match a {
                PatternTransformArg::Int(n) => Some(i64::from(*n)),
                PatternTransformArg::UInt(n) => Some(i64::from(*n)),
                PatternTransformArg::Float(f) => Some(*f as i64),
                _ => None,
            })
            .collect();
        let velocity = expect_u32(args, 1, self.name())? as u8;
        let grid = opt_i64(args, 2).unwrap_or_else(|| Ticks::from(ctx.ppq) / 4);
        let duration = opt_i64(args, 3);
        Ok((
            crate::ghost::ghost(p, &positions, velocity, grid, duration),
            ctx.span,
        ))
    }
}

fn parse_grace_direction(s: &str) -> GraceDirection {
    match s {
        "above" => GraceDirection::Above,
        "below" => GraceDirection::Below,
        "either" => GraceDirection::Either,
        _ => GraceDirection::Above,
    }
}

/// `grace(probability, interval, [pre_ticks], [velocity_drop], [direction], [seed])`.
pub struct Grace;
impl crate::registry::PatternTransform for Grace {
    fn name(&self) -> &str {
        "grace"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let probability = opt_f64(args, 0).unwrap_or(1.0).clamp(0.0, 1.0);
        let interval = opt_i64(args, 1).unwrap_or(1) as i32;
        let pre_ticks = opt_i64(args, 2);
        let velocity_drop = opt_i64(args, 3).unwrap_or(20) as i32;
        let direction = opt_symbol(args, 4).map_or(GraceDirection::Above, parse_grace_direction);
        let seed = Some(ctx.stochastic_seed(self.name(), opt_u64(args, 5)));
        Ok((
            crate::grace::add_grace_notes(
                p,
                probability,
                interval,
                pre_ticks,
                velocity_drop,
                direction,
                seed,
            ),
            ctx.span,
        ))
    }
}

/// `approach(target_pos, [offset = ppq/4], [velocity = 60], [duration = ppq/4], [every = 1], [direction = -1])`.
pub struct Approach;
impl crate::registry::PatternTransform for Approach {
    fn name(&self) -> &str {
        "approach"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let target_pos = opt_i64(args, 0).unwrap_or(0);
        let offset = opt_i64(args, 1).unwrap_or_else(|| Ticks::from(ctx.ppq) / 4);
        let velocity = opt_f64(args, 2).map_or(60_u8, |v| v.clamp(0.0, 127.0) as u8);
        let duration = opt_i64(args, 3).unwrap_or_else(|| Ticks::from(ctx.ppq) / 4);
        let every = opt_i64(args, 4).unwrap_or(1);
        let direction = opt_i64(args, 5).unwrap_or(-1) as i32;
        Ok((
            crate::approach::chromatic_approach(
                p, target_pos, offset, velocity, duration, every, direction,
            ),
            ctx.span,
        ))
    }
}

fn parse_phrase_contour(s: &str) -> PhraseContour {
    match s {
        "breathe" => PhraseContour::Breathe,
        "swell" => PhraseContour::Swell,
        "accent_one" | "accent-one" => PhraseContour::AccentOne,
        _ => PhraseContour::Breathe,
    }
}

/// `phrase(contour: Symbol, [phrase_bars: u32 = 1], [strength: f64 = 0.5])`.
pub struct Phrase;
impl crate::registry::PatternTransform for Phrase {
    fn name(&self) -> &str {
        "phrase"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let contour = opt_symbol(args, 0).map_or(PhraseContour::Breathe, parse_phrase_contour);
        let phrase_bars = opt_f64(args, 1).map_or(1, |v| v.max(1.0) as u32);
        let strength = opt_f64(args, 2).unwrap_or(0.5).clamp(0.0, 1.0);
        Ok((
            crate::phrase::apply_phrase_contour(p, phrase_bars, contour, strength, ctx.bar_ticks()),
            ctx.span,
        ))
    }
}

fn parse_transform_target(s: &str) -> PatternTransformTarget {
    match s {
        "onset" => PatternTransformTarget::Onset,
        "velocity" => PatternTransformTarget::Velocity,
        "pitch" => PatternTransformTarget::Pitch,
        _ => PatternTransformTarget::Velocity,
    }
}

/// `noise(target: Symbol, [amplitude: f64 = 1.0], [seed])`.
pub struct Noise;
impl crate::registry::PatternTransform for Noise {
    fn name(&self) -> &str {
        "noise"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let target =
            opt_symbol(args, 0).map_or(PatternTransformTarget::Velocity, parse_transform_target);
        let amplitude = opt_f64(args, 1).unwrap_or(1.0);
        let seed = Some(ctx.stochastic_seed(self.name(), opt_u64(args, 2)));
        Ok((
            crate::noise::uniform_noise(p, target, amplitude, seed),
            ctx.span,
        ))
    }
}

/// `push_pull(offsets: [(beat_idx, offset)], [grid_ticks])`.
pub struct PushPull;
impl crate::registry::PatternTransform for PushPull {
    fn name(&self) -> &str {
        "push_pull"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let pair_args = expect_list(args, 0, self.name())?;
        let offsets: std::collections::HashMap<i64, i64> = pair_args
            .iter()
            .filter_map(|item| match item {
                PatternTransformArg::Tuple(pair) if pair.len() == 2 => {
                    let k = match &pair[0] {
                        PatternTransformArg::Int(n) => i64::from(*n),
                        PatternTransformArg::UInt(n) => i64::from(*n),
                        PatternTransformArg::Float(f) => *f as i64,
                        _ => return None,
                    };
                    let v = match &pair[1] {
                        PatternTransformArg::Int(n) => i64::from(*n),
                        PatternTransformArg::UInt(n) => i64::from(*n),
                        PatternTransformArg::Float(f) => *f as i64,
                        _ => return None,
                    };
                    Some((k, v))
                }
                _ => None,
            })
            .collect();
        let grid = opt_i64(args, 1).unwrap_or_else(|| Ticks::from(ctx.ppq) / 4);
        Ok((crate::timing::push_pull_beats(p, &offsets, grid), ctx.span))
    }
}

// ---------------------------------------------------------------------------
// Build the default registry of every named built-in.
// ---------------------------------------------------------------------------

/// Construct a registry populated with every built-in transform.
#[must_use]
/// `color(notes: list<int>, chance: f64, seed?: u64)`: probabilistic
/// per-event pitch substitution.
pub struct Color;
impl crate::registry::PatternTransform for Color {
    fn name(&self) -> &str {
        "color"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let notes_list = expect_list(args, 0, self.name())?;
        let mut notes: Vec<u8> = Vec::with_capacity(notes_list.len());
        for v in notes_list {
            let n = match v {
                PatternTransformArg::Int(i) => i32::try_from(*i).ok(),
                _ => None,
            }
            .ok_or_else(|| PatternTransformError::BadArg {
                transform: self.name().to_owned(),
                position: 0,
                message: "expected list<int>".into(),
            })?;
            notes.push(n.clamp(0, 127) as u8);
        }
        let chance = expect_f64(args, 1, self.name())?;
        let seed = Some(ctx.stochastic_seed(self.name(), opt_u64(args, 2)));
        Ok((crate::color::color(p, &notes, chance, seed), ctx.span))
    }
}

/// `density(notes: list<int>, grid: u32, density: f64, velocity: u32,
/// seed?: u64)`: deterministic per-seed pattern emission.
///
/// As a registry PatternTransform, density *ignores* the input pattern and
/// produces its output from the parameters alone. Composes
/// downstream with regular `Pattern → Pattern` transforms.
pub struct Density;
impl crate::registry::PatternTransform for Density {
    fn name(&self) -> &str {
        "density"
    }
    fn apply(
        &self,
        _p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let notes_list = expect_list(args, 0, self.name())?;
        let mut notes: Vec<u8> = Vec::with_capacity(notes_list.len());
        for v in notes_list {
            let n = match v {
                PatternTransformArg::Int(i) => i32::try_from(*i).ok(),
                _ => None,
            }
            .ok_or_else(|| PatternTransformError::BadArg {
                transform: self.name().to_owned(),
                position: 0,
                message: "expected list<int>".into(),
            })?;
            notes.push(n.clamp(0, 127) as u8);
        }
        let grid = expect_u32(args, 1, self.name())?;
        let density_val = expect_f64(args, 2, self.name())?;
        let velocity = expect_u32(args, 3, self.name())?.min(127) as u8;
        let seed = Some(ctx.stochastic_seed(self.name(), opt_u64(args, 4)));
        Ok((
            crate::density::density(&notes, grid, density_val, velocity, seed),
            ctx.span,
        ))
    }
}

/// `note_walk(step: i32, [lo: i32, hi: i32], [seed: u64])`: walk
/// each event's pitch by `±step` semitones reflecting off `[lo, hi]`.
///
/// Use as a melodic-drift transform on a deterministic sequencer pattern,
/// e.g. `burble |> note_walk(2, [60, 80], 19)` lets the sequence
/// wander within a modal window without losing rhythmic identity.
///
/// Distinct from `random_walk`, which emits a continuous CV / pitch-
/// bend sequence ignoring the input pattern's pitches.
pub struct NoteWalk;
impl crate::registry::PatternTransform for NoteWalk {
    fn name(&self) -> &str {
        "note_walk"
    }
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let step = expect_i32(args, 0, self.name())?;
        let bounds = expect_list(args, 1, self.name())?;
        if bounds.len() != 2 {
            return Err(PatternTransformError::BadArg {
                transform: self.name().to_owned(),
                position: 1,
                message: format!("expected [lo, hi] list of length 2, got {}", bounds.len()),
            });
        }
        let pick_int = |i: usize| -> Result<i32, PatternTransformError> {
            match &bounds[i] {
                PatternTransformArg::Int(n) => Ok(*n),
                PatternTransformArg::UInt(n) => {
                    i32::try_from(*n).map_err(|_| PatternTransformError::BadArg {
                        transform: self.name().to_owned(),
                        position: 1,
                        message: format!("bound {i} does not fit in i32"),
                    })
                }
                _ => Err(PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 1,
                    message: format!("bound {i} must be an integer"),
                }),
            }
        };
        let lo = pick_int(0)?;
        let hi = pick_int(1)?;
        let seed = Some(ctx.stochastic_seed(self.name(), opt_u64(args, 2)));
        Ok((crate::note_walk::note_walk(p, step, lo, hi, seed), ctx.span))
    }
}

/// Construct a `PatternTransformRegistry` populated with every built-in transform.
///
/// Currently registered: the 19 transformation transforms (transpose,
/// octave, delay, repeat, channel, humanize, swing, fade_in,
/// fade_out, velocity_arc, vinyl_drift, strip, accent, ghost, grace,
/// approach, phrase, noise, push_pull), the two pattern-generation
/// transforms (color, density), the melodic-drift transform (note_walk), and
/// the context-taking harmonic quantizer (`chord`).
/// `random_walk`, `glide`, and `choice` exist as library functions
/// in this crate but are not registered as DSL transforms: `random_walk`
/// emits a CV sequence and `glide` emits pitch-bend events, neither
/// of which compose with the `Pattern<MidiEvent>` pipeline; `choice`
/// re-implements the existing `WeightedChoice` AST node and is
/// surfaced through the parser, not the transform registry. Names are
/// unique; later insertions override earlier ones with the same name.
#[must_use]
pub fn default_registry() -> PatternTransformRegistry {
    let mut reg = PatternTransformRegistry::new();
    register_builtin(&mut reg, Transpose);
    register_builtin(&mut reg, Octave);
    register_builtin(&mut reg, Delay);
    register_builtin(&mut reg, Repeat);
    register_builtin(&mut reg, Channel);
    register_builtin(&mut reg, Humanize);
    register_builtin(&mut reg, Swing);
    register_builtin(&mut reg, FadeIn);
    register_builtin(&mut reg, FadeOut);
    register_builtin(&mut reg, VelocityArc);
    register_builtin(&mut reg, VinylDrift);
    register_builtin(&mut reg, Strip);
    register_builtin(&mut reg, Accent);
    register_builtin(&mut reg, Ghost);
    register_builtin(&mut reg, Grace);
    register_builtin(&mut reg, Approach);
    register_builtin(&mut reg, Phrase);
    register_builtin(&mut reg, Noise);
    register_builtin(&mut reg, PushPull);
    register_builtin(&mut reg, Color);
    register_builtin(&mut reg, Density);
    register_builtin(&mut reg, NoteWalk);
    register_builtin(&mut reg, crate::chord::Chord);
    register_builtin(&mut reg, crate::punctuate::Punctuate);
    register_builtin(&mut reg, crate::interlock::Role);
    register_builtin(&mut reg, crate::solve::Solve);
    register_builtin(&mut reg, crate::euclid::Euclid);
    register_builtin(&mut reg, crate::euclid::Onsets);
    register_builtin(&mut reg, crate::series::Row);
    register_builtin(&mut reg, crate::series::SeriesTransform);
    register_builtin(&mut reg, crate::quantize::Quantize);
    register_builtin(&mut reg, crate::quantize::ModeWalk);
    register_builtin(&mut reg, crate::laya::Laya);
    register_builtin(&mut reg, crate::laya::Irama);
    register_builtin(&mut reg, crate::figuration::Figure);
    register_builtin(&mut reg, crate::ornament::Ornament);
    reg
}

fn register_builtin<T>(registry: &mut PatternTransformRegistry, transform: T)
where
    T: PatternTransform + 'static,
{
    registry
        .insert(Arc::new(transform))
        .expect("built-in pattern transform names are valid");
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::{BAR, Meter, PPQ};
    use neume_core::{QueryPattern, TickRange};
    use neume_stoch::SeedPath;

    fn ctx() -> PatternTransformContext {
        PatternTransformContext {
            span: BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "test".into(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        }
    }

    fn ev(t: i64, p: u8) -> MidiEvent {
        MidiEvent::new(t, 240, p, 100, 0).unwrap()
    }

    #[test]
    fn registry_default_has_expected_names() {
        let reg = default_registry();
        let names = reg.names();
        for name in [
            "transpose",
            "octave",
            "delay",
            "repeat",
            "channel",
            "humanize",
            "swing",
            "fade_in",
            "fade_out",
            "velocity_arc",
            "vinyl_drift",
            "strip",
            "accent",
            "ghost",
            "grace",
            "approach",
            "phrase",
            "noise",
            "push_pull",
            "chord",
        ] {
            assert!(names.iter().any(|n| n == name), "missing {name}");
        }
    }

    #[test]
    fn transpose_transform_matches_direct_call() {
        let reg = default_registry();
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60), ev(100, 62)], "p");
        let (out, span) = reg
            .apply("transpose", &p, &[PatternTransformArg::Int(5)], &ctx())
            .unwrap();
        assert_eq!(span, ctx().span);
        assert_eq!(out.events()[0].pitch(), 65);
        assert_eq!(out.events()[1].pitch(), 67);
    }

    #[test]
    fn registry_transform_lifts_through_query_map_span() {
        let registry = default_registry();
        let transform = Arc::clone(registry.get("transpose").expect("registered transpose"));
        let args = vec![PatternTransformArg::Int(5)];
        let context = ctx();
        let source = QueryPattern::from_pattern(
            &Pattern::from_events([ev(0, 60), ev(100, 62)], "query"),
            Some(BAR),
        );
        let lifted = source.map_span(move |pattern| {
            transform
                .apply(&pattern, &args, &context)
                .expect("validated transpose invocation")
                .0
        });
        assert_eq!(
            lifted
                .query(TickRange::new(0, BAR))
                .iter()
                .map(MidiEvent::pitch)
                .collect::<Vec<_>>(),
            [65, 67]
        );
    }

    #[test]
    fn delay_extends_span_by_offset() {
        let reg = default_registry();
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60)], "p");
        let (_out, span) = reg
            .apply("delay", &p, &[PatternTransformArg::Int(2)], &ctx())
            .unwrap();
        assert_eq!(span, ctx().span + Ticks::from(2) * ctx().bar_ticks());
    }

    #[test]
    fn delay_accepts_tick_units_for_process_phasing() {
        let reg = default_registry();
        let pattern = Pattern::from_events([ev(0, 60)], "p");
        let (shifted, span) = reg
            .apply(
                "delay",
                &pattern,
                &[
                    PatternTransformArg::Int(15),
                    PatternTransformArg::Symbol("ticks".to_owned()),
                ],
                &ctx(),
            )
            .unwrap();
        assert_eq!(shifted.events()[0].start_tick(), 15);
        assert_eq!(span, BAR);
    }

    #[test]
    fn fade_in_window_follows_transform_ctx_bar_ticks() {
        // A PatternTransformContext whose bar_ticks differs from the 4/4 BAR must place
        // the fade window at the meter-derived bar length. With a half
        // bar, the window [0, 2 bars) ends at BAR, so an event at BAR is
        // at/after the window end and keeps its velocity; the same event
        // under a full 4/4 bar would fall inside a [0, 2 * BAR) window and
        // be scaled down.
        let reg = default_registry();
        let half = BAR / 2;
        let p: Pattern<MidiEvent> = Pattern::from_events([ev(0, 60), ev(BAR, 60)], "p");
        let ctx_half = PatternTransformContext {
            span: half,
            cycle: Meter::new(2, 4).to_cycle(),
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "test".into(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        };
        let args = [
            PatternTransformArg::Int(0),
            PatternTransformArg::Int(2),
            PatternTransformArg::UInt(1),
        ];
        let (out, _) = reg.apply("fade_in", &p, &args, &ctx_half).unwrap();
        assert_eq!(out.events()[0].velocity(), 1);
        assert_eq!(out.events()[1].velocity(), 100);
        let (out_full, _) = reg.apply("fade_in", &p, &args, &ctx()).unwrap();
        assert!(out_full.events()[1].velocity() < 100);
    }

    #[test]
    fn unknown_transform_errors() {
        let reg = default_registry();
        let p: Pattern<MidiEvent> = Pattern::empty("");
        let err = reg.apply("nonexistent", &p, &[], &ctx()).unwrap_err();
        matches!(err, PatternTransformError::Unknown { .. });
    }

    #[test]
    fn missing_arg_errors() {
        let reg = default_registry();
        let p: Pattern<MidiEvent> = Pattern::empty("");
        let err = reg.apply("transpose", &p, &[], &ctx()).unwrap_err();
        matches!(err, PatternTransformError::BadArg { .. });
    }
}
