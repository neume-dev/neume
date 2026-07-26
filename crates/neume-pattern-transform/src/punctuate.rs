//! Cycle-punctuation realization.
//!
//! The mechanism deliberately owns no tradition registry. `neume-genres`
//! supplies named punctuation data, while the scheduler expands the selected
//! entry and its drum bindings into the typed [`PatternTransformArg`] representation
//! consumed by [`Punctuate`]. This keeps the dependency direction
//! `neume-genres -> neume-transform`.

use std::collections::BTreeMap;

use neume_core::ticks::Ticks;
use neume_core::{CycleForm, MidiEvent, Pattern};

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// One named stroke after selecting a punctuation from the genre registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrokeHit {
    /// Pulse phase inside the cycle.
    pub phase: u32,
    /// Optional colotomic/tower level.
    pub level: Option<u8>,
    /// Tradition-specific stroke or bol name.
    pub stroke: String,
    /// Unscaled MIDI velocity.
    pub velocity: u8,
}

/// Resolution of a named stroke to a MIDI note and channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrokeBinding {
    /// Name matched against [`StrokeHit::stroke`].
    pub stroke: String,
    /// General MIDI percussion note.
    pub pitch: u8,
    /// MIDI channel.
    pub channel: u8,
}

/// Realize one punctuation over every complete or partial cycle in `span`.
///
/// Unknown stroke names and phases outside the cycle are rejected instead of
/// being silently dropped. `strength` is a non-negative velocity multiplier;
/// scaled velocities are clamped to MIDI's `1..=127` range.
///
/// # Errors
///
/// Returns [`PatternTransformError::Inapplicable`] if a hit is outside the active cycle,
/// a stroke has no binding, `strength` is non-finite or negative, or event
/// construction fails.
pub fn realize_punctuation(
    strokes: &[StrokeHit],
    bindings: &[StrokeBinding],
    cycle: &CycleForm,
    span: Ticks,
    strength: f64,
) -> Result<Pattern<MidiEvent>, PatternTransformError> {
    if !strength.is_finite() || strength < 0.0 {
        return Err(inapplicable(
            "strength must be a finite non-negative number",
        ));
    }
    let by_name = bindings
        .iter()
        .map(|binding| (binding.stroke.as_str(), binding))
        .collect::<BTreeMap<_, _>>();
    let cycle_ticks = cycle.cycle_ticks();
    let cycle_count = if span <= 0 {
        0
    } else {
        span.saturating_add(cycle_ticks - 1) / cycle_ticks
    };
    let mut events = Vec::new();
    for hit in strokes {
        if hit.phase >= cycle.pulse_count() {
            return Err(inapplicable(format!(
                "stroke `{}` phase {} is outside {}-pulse cycle",
                hit.stroke,
                hit.phase,
                cycle.pulse_count()
            )));
        }
        let binding = by_name
            .get(hit.stroke.as_str())
            .ok_or_else(|| inapplicable(format!("stroke `{}` has no MIDI binding", hit.stroke)))?;
        let scaled = (f64::from(hit.velocity) * strength)
            .round()
            .clamp(1.0, 127.0) as u8;
        for cycle_index in 0..cycle_count {
            let start = cycle_index * cycle_ticks + Ticks::from(hit.phase) * cycle.pulse_ticks();
            if start >= span {
                continue;
            }
            let duration = cycle.pulse_ticks().min(span - start);
            let event = MidiEvent::new(start, duration, binding.pitch, scaled, binding.channel)
                .map_err(|error| inapplicable(format!("invalid stroke event: {error}")))?;
            events.push(event);
        }
    }
    Ok(Pattern::from_events(events, "punctuation"))
}

/// Rotate every stroke by `offset` phases in the cycle ring.
#[must_use]
pub fn rotate_strokes(strokes: &[StrokeHit], offset: u32, pulse_count: u32) -> Vec<StrokeHit> {
    assert!(pulse_count > 0, "a punctuation cycle must be non-empty");
    strokes
        .iter()
        .cloned()
        .map(|mut hit| {
            hit.phase = (hit.phase + offset) % pulse_count;
            hit
        })
        .collect()
}

/// Built-in generic punctuation generator.
///
/// Argument 0 is a list of `(phase, level-or--1, :stroke, velocity)` tuples;
/// argument 1 is a list of `(:stroke, pitch, channel)` tuples; argument 2 is
/// an optional strength multiplier. Named genre data is expanded upstream.
pub struct Punctuate;

impl PatternTransform for Punctuate {
    fn name(&self) -> &'static str {
        "punctuate"
    }

    fn apply(
        &self,
        _pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let strokes = parse_strokes(args.first())?;
        let bindings = parse_bindings(args.get(1))?;
        let strength = match args.get(2) {
            None => 1.0,
            Some(PatternTransformArg::Float(value)) => *value,
            Some(PatternTransformArg::Int(value)) => f64::from(*value),
            Some(PatternTransformArg::UInt(value)) => f64::from(*value),
            other => {
                return Err(bad_arg(
                    2,
                    format!("expected strength number, got {other:?}"),
                ));
            }
        };
        let pattern = realize_punctuation(&strokes, &bindings, &ctx.cycle, ctx.span, strength)?;
        Ok((pattern, ctx.span))
    }
}

fn parse_strokes(
    argument: Option<&PatternTransformArg>,
) -> Result<Vec<StrokeHit>, PatternTransformError> {
    let PatternTransformArg::List(values) =
        argument.ok_or_else(|| bad_arg(0, "missing stroke list"))?
    else {
        return Err(bad_arg(0, "expected a list of stroke tuples"));
    };
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let PatternTransformArg::Tuple(fields) = value else {
                return Err(bad_arg(0, format!("stroke {index} must be a tuple")));
            };
            if fields.len() != 4 {
                return Err(bad_arg(
                    0,
                    format!("stroke {index} must contain phase, level, name, velocity"),
                ));
            }
            let phase = unsigned(&fields[0])
                .ok_or_else(|| bad_arg(0, format!("stroke {index} phase must be unsigned")))?;
            let level = match &fields[1] {
                PatternTransformArg::Int(-1) => None,
                value => Some(
                    unsigned(value)
                        .and_then(|level| u8::try_from(level).ok())
                        .ok_or_else(|| {
                            bad_arg(0, format!("stroke {index} level must fit in u8 or be -1"))
                        })?,
                ),
            };
            let stroke = symbol(&fields[2])
                .ok_or_else(|| bad_arg(0, format!("stroke {index} name must be a symbol")))?;
            let velocity = unsigned(&fields[3])
                .and_then(|velocity| u8::try_from(velocity).ok())
                .filter(|velocity| *velocity > 0)
                .ok_or_else(|| bad_arg(0, format!("stroke {index} velocity must be in 1..=255")))?;
            Ok(StrokeHit {
                phase,
                level,
                stroke: stroke.to_owned(),
                velocity,
            })
        })
        .collect()
}

fn parse_bindings(
    argument: Option<&PatternTransformArg>,
) -> Result<Vec<StrokeBinding>, PatternTransformError> {
    let PatternTransformArg::List(values) =
        argument.ok_or_else(|| bad_arg(1, "missing binding list"))?
    else {
        return Err(bad_arg(1, "expected a list of binding tuples"));
    };
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let PatternTransformArg::Tuple(fields) = value else {
                return Err(bad_arg(1, format!("binding {index} must be a tuple")));
            };
            if fields.len() != 3 {
                return Err(bad_arg(
                    1,
                    format!("binding {index} must contain name, pitch, channel"),
                ));
            }
            let stroke = symbol(&fields[0])
                .ok_or_else(|| bad_arg(1, format!("binding {index} name must be a symbol")))?;
            let pitch = unsigned(&fields[1])
                .and_then(|pitch| u8::try_from(pitch).ok())
                .filter(|pitch| *pitch <= 127)
                .ok_or_else(|| bad_arg(1, format!("binding {index} pitch must be in 0..=127")))?;
            let channel = unsigned(&fields[2])
                .and_then(|channel| u8::try_from(channel).ok())
                .filter(|channel| *channel <= 15)
                .ok_or_else(|| bad_arg(1, format!("binding {index} channel must be in 0..=15")))?;
            Ok(StrokeBinding {
                stroke: stroke.to_owned(),
                pitch,
                channel,
            })
        })
        .collect()
}

fn unsigned(value: &PatternTransformArg) -> Option<u32> {
    match value {
        PatternTransformArg::UInt(value) => Some(*value),
        PatternTransformArg::Int(value) => u32::try_from(*value).ok(),
        _ => None,
    }
}

fn symbol(value: &PatternTransformArg) -> Option<&str> {
    match value {
        PatternTransformArg::Symbol(value) | PatternTransformArg::Str(value) => Some(value),
        _ => None,
    }
}

fn bad_arg(position: usize, message: impl Into<String>) -> PatternTransformError {
    PatternTransformError::BadArg {
        transform: "punctuate".to_owned(),
        position,
        message: message.into(),
    }
}

fn inapplicable(message: impl Into<String>) -> PatternTransformError {
    PatternTransformError::Inapplicable {
        transform: "punctuate".to_owned(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use neume_core::ticks::{Meter, PPQ};
    use neume_stoch::SeedPath;

    use super::*;

    fn cycle() -> CycleForm {
        Meter::new(4, 4).to_cycle()
    }

    fn context() -> PatternTransformContext {
        let cycle = cycle();
        PatternTransformContext {
            span: cycle.cycle_ticks(),
            cycle,
            ppq: PPQ as u32,
            channel: 9,
            voice_name: "drums".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        }
    }

    #[test]
    fn realizes_and_scales_bound_strokes() {
        let hits = vec![
            StrokeHit {
                phase: 0,
                level: None,
                stroke: "bd".to_owned(),
                velocity: 100,
            },
            StrokeHit {
                phase: 2,
                level: None,
                stroke: "sd".to_owned(),
                velocity: 90,
            },
        ];
        let bindings = vec![
            StrokeBinding {
                stroke: "bd".to_owned(),
                pitch: 36,
                channel: 9,
            },
            StrokeBinding {
                stroke: "sd".to_owned(),
                pitch: 38,
                channel: 9,
            },
        ];
        let cycle = cycle();
        let result =
            realize_punctuation(&hits, &bindings, &cycle, cycle.cycle_ticks(), 0.5).unwrap();
        assert_eq!(
            result
                .events()
                .iter()
                .map(|event| (event.start_tick(), event.pitch(), event.velocity()))
                .collect::<Vec<_>>(),
            vec![(0, 36, 50), (2 * cycle.pulse_ticks(), 38, 45)]
        );
    }

    #[test]
    fn registry_argument_encoding_is_executable() {
        let arguments = vec![
            PatternTransformArg::List(vec![PatternTransformArg::Tuple(vec![
                PatternTransformArg::UInt(0),
                PatternTransformArg::Int(-1),
                PatternTransformArg::Symbol("bd".to_owned()),
                PatternTransformArg::UInt(100),
            ])]),
            PatternTransformArg::List(vec![PatternTransformArg::Tuple(vec![
                PatternTransformArg::Symbol("bd".to_owned()),
                PatternTransformArg::UInt(36),
                PatternTransformArg::UInt(9),
            ])]),
            PatternTransformArg::Float(1.0),
        ];
        let registry = crate::default_registry();
        let (result, _) = registry
            .apply(
                "punctuate",
                &Pattern::empty("ignored"),
                &arguments,
                &context(),
            )
            .unwrap();
        assert_eq!(result.events()[0].pitch(), 36);
    }
}
