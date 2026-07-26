//! Row generation and serial transformation transforms.
//!
//! [`Row`] realizes ordered EDO pitch classes against either the subject's
//! rhythm skeleton or an explicit tick grid. [`SeriesTransform`] derives the
//! subject's ordered pitch-class row, applies one certified serial operation,
//! and writes the result back while preserving every non-pitch field.
//!
//! The generic [`realize_degree_series`] path emits [`DegreeEvent`] values.
//! Those remain tuning-relative and feed directly into the runtime retuning
//! pass, including 22-EDO and 24-EDO tables.

use neume_cat::instances::series::{SerialOp, Series, SeriesError};
use neume_cat::traits::{Group, GroupAction};
use neume_core::{DegreeEvent, MidiEvent, Pattern, Ticks};

use crate::registry::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// Realize an `N`-EDO series against a MIDI rhythm skeleton as tuning-relative
/// degree events.
///
/// Pitch classes cycle when the skeleton is longer than the series. Onsets,
/// durations, velocities, and channels come from the skeleton. `base_degree`
/// selects the register without committing the result to a tuning table.
///
/// # Errors
///
/// Returns [`PatternTransformError::Inapplicable`] when a pitch class plus `base_degree`
/// cannot be represented as an `i32`.
pub fn realize_degree_series<const N: u32>(
    series: &Series<N>,
    skeleton: &Pattern<MidiEvent>,
    base_degree: i32,
) -> Result<Pattern<DegreeEvent>, PatternTransformError> {
    if series.pitches().is_empty() || skeleton.is_empty() {
        return Ok(Pattern::empty(skeleton.name.clone()));
    }
    let events = skeleton
        .events()
        .iter()
        .zip(series.pitches().iter().cycle())
        .map(|(event, pitch_class)| {
            let offset = i32::try_from(pitch_class.value()).map_err(|_| {
                PatternTransformError::Inapplicable {
                    transform: "row".to_owned(),
                    message: format!(
                        "pitch class {} does not fit a signed tuning degree",
                        pitch_class.value()
                    ),
                }
            })?;
            let degree = base_degree.checked_add(offset).ok_or_else(|| {
                PatternTransformError::Inapplicable {
                    transform: "row".to_owned(),
                    message: format!(
                        "base degree {base_degree} plus pitch class {offset} overflows i32"
                    ),
                }
            })?;
            DegreeEvent::new(
                event.start_tick(),
                event.duration_ticks(),
                degree,
                event.velocity(),
                event.channel(),
            )
            .map_err(|error| PatternTransformError::Inapplicable {
                transform: "row".to_owned(),
                message: error.to_string(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Pattern::from_events(events, skeleton.name.clone()))
}

/// Generator transform `row([pitch_classes], [tick_grid], [register_floor], [edo])`.
///
/// When the tick grid is omitted, an existing subject supplies the rhythm
/// skeleton. An empty subject produces one evenly spaced event per row member.
pub struct Row;

impl PatternTransform for Row {
    fn name(&self) -> &'static str {
        "row"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let pitch_args = list_at(args, 0, self.name())?;
        if pitch_args.is_empty() {
            return Err(PatternTransformError::BadArg {
                transform: self.name().to_owned(),
                position: 0,
                message: "a row needs at least one pitch class".to_owned(),
            });
        }
        let modulus = match args.get(3) {
            None => 12_u32,
            Some(argument) => signed_integer(argument)
                .and_then(|value| u32::try_from(value).ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 3,
                    message: "EDO modulus must be a positive integer".to_owned(),
                })?,
        };
        let pitch_classes = pitch_args
            .iter()
            .enumerate()
            .map(|(index, argument)| {
                signed_integer(argument)
                    .map(|value| value.rem_euclid(i64::from(modulus)) as u32)
                    .ok_or_else(|| PatternTransformError::BadArg {
                        transform: self.name().to_owned(),
                        position: 0,
                        message: format!("row member {index} must be an integer"),
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let skeleton = skeleton_from(pattern, args.get(1), pitch_classes.len(), context)?;
        let register_floor = match args.get(2) {
            None => 60_u8,
            Some(argument) => {
                let value =
                    signed_integer(argument).ok_or_else(|| PatternTransformError::BadArg {
                        transform: self.name().to_owned(),
                        position: 2,
                        message: "register floor must be an integer MIDI pitch".to_owned(),
                    })?;
                u8::try_from(value).map_err(|_| PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 2,
                    message: "register floor must lie in 0..=127".to_owned(),
                })?
            }
        };
        let events = skeleton
            .events()
            .iter()
            .zip(pitch_classes.iter().cycle())
            .map(|event| {
                let (event, degree) = event;
                let pitch = i32::from(register_floor)
                    .checked_add(i32::try_from(*degree).unwrap_or(i32::MAX))
                    .and_then(|value| u8::try_from(value).ok())
                    .ok_or_else(|| PatternTransformError::Inapplicable {
                        transform: self.name().to_owned(),
                        message: format!(
                            "register floor {register_floor} places degree {} outside MIDI range",
                            degree
                        ),
                    })?;
                MidiEvent::new(
                    event.start_tick(),
                    event.duration_ticks(),
                    pitch,
                    event.velocity(),
                    event.channel(),
                )
                .map_err(|error| PatternTransformError::Inapplicable {
                    transform: self.name().to_owned(),
                    message: error.to_string(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((
            Pattern::from_events(events, context.voice_name.clone()),
            context.span,
        ))
    }
}

/// Transform transform `series(:operation, [parameter], [edo])`.
///
/// Operations are `:t`, `:i`, `:r`, `:ri`, and `:m`. Translation and
/// inversion default their parameter to zero; multiplication requires a unit.
pub struct SeriesTransform;

impl PatternTransform for SeriesTransform {
    fn name(&self) -> &'static str {
        "series"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        if pattern.is_empty() {
            return Ok((pattern.clone(), context.span));
        }
        let operation_name = match args.first() {
            Some(PatternTransformArg::Symbol(name) | PatternTransformArg::Str(name)) => {
                name.to_ascii_lowercase()
            }
            other => {
                return Err(PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 0,
                    message: format!("expected :t, :i, :r, :ri, or :m, got {other:?}"),
                });
            }
        };
        let modulus = args
            .get(2)
            .map(|argument| {
                signed_integer(argument)
                    .and_then(|value| u32::try_from(value).ok())
                    .filter(|value| *value > 0)
                    .ok_or_else(|| PatternTransformError::BadArg {
                        transform: self.name().to_owned(),
                        position: 2,
                        message: "EDO modulus must be a positive integer".to_owned(),
                    })
            })
            .transpose()?
            .unwrap_or(12);
        let parameter = args
            .get(1)
            .map(|argument| {
                signed_integer(argument)
                    .map(|value| value.rem_euclid(i64::from(modulus)) as u32)
                    .ok_or_else(|| PatternTransformError::BadArg {
                        transform: self.name().to_owned(),
                        position: 1,
                        message: "operation parameter must be an integer".to_owned(),
                    })
            })
            .transpose()?
            .unwrap_or(0);
        let events = match modulus {
            12 => transform_series::<12>(pattern, &operation_name, parameter)?,
            19 => transform_series::<19>(pattern, &operation_name, parameter)?,
            22 => transform_series::<22>(pattern, &operation_name, parameter)?,
            24 => transform_series::<24>(pattern, &operation_name, parameter)?,
            31 => transform_series::<31>(pattern, &operation_name, parameter)?,
            53 => transform_series::<53>(pattern, &operation_name, parameter)?,
            other => {
                return Err(PatternTransformError::Inapplicable {
                    transform: self.name().to_owned(),
                    message: format!(
                        "series transform supports registered EDO moduli 12, 19, 22, 24, 31, and 53; got {other}"
                    ),
                });
            }
        };
        Ok((
            Pattern::from_events(events, pattern.name.clone()),
            context.span,
        ))
    }
}

fn transform_series<const N: u32>(
    pattern: &Pattern<MidiEvent>,
    operation_name: &str,
    parameter: u32,
) -> Result<Vec<MidiEvent>, PatternTransformError> {
    let operation = serial_operation::<N>(operation_name, parameter)?;
    let source = Series::<N>::from_values(
        pattern
            .events()
            .iter()
            .map(|event| u32::from(event.pitch()) % N),
    );
    let transformed = source.act(&operation);
    transformed
        .pitches()
        .iter()
        .zip(pattern.events())
        .map(|(pitch_class, event)| {
            nearest_pitch_class_n(event.pitch(), pitch_class.value(), N)
                .map(|pitch| event.with_pitch(pitch))
        })
        .collect()
}

fn serial_operation<const N: u32>(
    name: &str,
    parameter: u32,
) -> Result<SerialOp<N>, PatternTransformError> {
    match name {
        "t" | "transpose" => Ok(SerialOp::translation(parameter)),
        "i" | "invert" | "inversion" => Ok(SerialOp::inversion(parameter)),
        "r" | "retrograde" => Ok(SerialOp::retrograde()),
        "ri" | "ir" | "retrograde_inversion" => {
            Ok(SerialOp::inversion(parameter).op(&SerialOp::retrograde()))
        }
        "m" | "multiply" | "multiplication" => {
            SerialOp::multiplication(parameter).map_err(|error: SeriesError| {
                PatternTransformError::Inapplicable {
                    transform: "series".to_owned(),
                    message: error.to_string(),
                }
            })
        }
        _ => Err(PatternTransformError::BadArg {
            transform: "series".to_owned(),
            position: 0,
            message: format!("unknown serial operation `:{name}`"),
        }),
    }
}

fn nearest_pitch_class_n(
    reference: u8,
    pitch_class: u32,
    modulus: u32,
) -> Result<u8, PatternTransformError> {
    let reference = i32::from(reference);
    let modulus = i32::try_from(modulus).unwrap_or(i32::MAX);
    let pitch_class = i32::try_from(pitch_class).unwrap_or(i32::MAX);
    let base = reference.div_euclid(modulus) * modulus + pitch_class;
    [base - modulus, base, base + modulus]
        .into_iter()
        .filter_map(|pitch| u8::try_from(pitch).ok())
        .min_by_key(|pitch| (i32::from(*pitch) - reference).abs())
        .ok_or_else(|| PatternTransformError::Inapplicable {
            transform: "series".to_owned(),
            message: format!(
                "pitch class {pitch_class} modulo {modulus} has no MIDI representative"
            ),
        })
}

fn skeleton_from(
    subject: &Pattern<MidiEvent>,
    grid: Option<&PatternTransformArg>,
    row_len: usize,
    context: &PatternTransformContext,
) -> Result<Pattern<MidiEvent>, PatternTransformError> {
    match grid {
        None if !subject.is_empty() => Ok(subject.clone()),
        None => {
            let span = context.span.max(row_len as Ticks);
            let step = (span / row_len as Ticks).max(1);
            let ticks = (0..row_len)
                .map(|index| index as Ticks * step)
                .collect::<Vec<_>>();
            skeleton_at_ticks(&ticks, context)
        }
        Some(PatternTransformArg::List(values)) => {
            let mut ticks = values
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    signed_integer(value)
                        .filter(|tick| *tick >= 0)
                        .map(|tick| tick as Ticks)
                        .ok_or_else(|| PatternTransformError::BadArg {
                            transform: "row".to_owned(),
                            position: 1,
                            message: format!(
                                "rhythm-grid member {index} must be a non-negative integer tick"
                            ),
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            ticks.sort_unstable();
            ticks.dedup();
            if ticks.is_empty() {
                return Err(PatternTransformError::BadArg {
                    transform: "row".to_owned(),
                    position: 1,
                    message: "rhythm grid must contain at least one tick".to_owned(),
                });
            }
            skeleton_at_ticks(&ticks, context)
        }
        Some(value) => {
            let step = signed_integer(value)
                .filter(|step| *step > 0)
                .ok_or_else(|| PatternTransformError::BadArg {
                    transform: "row".to_owned(),
                    position: 1,
                    message: "rhythm grid must be a positive tick step or a tick list".to_owned(),
                })? as Ticks;
            let ticks = (0..row_len)
                .map(|index| index as Ticks * step)
                .collect::<Vec<_>>();
            skeleton_at_ticks(&ticks, context)
        }
    }
}

fn skeleton_at_ticks(
    ticks: &[Ticks],
    context: &PatternTransformContext,
) -> Result<Pattern<MidiEvent>, PatternTransformError> {
    let events = ticks
        .iter()
        .enumerate()
        .map(|(index, tick)| {
            let next = ticks
                .get(index + 1)
                .copied()
                .unwrap_or(context.span.max(tick.saturating_add(1)));
            MidiEvent::new(
                *tick,
                next.saturating_sub(*tick).max(1),
                60,
                100,
                context.channel,
            )
            .map_err(|error| PatternTransformError::Inapplicable {
                transform: "row".to_owned(),
                message: error.to_string(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Pattern::from_events(events, context.voice_name.clone()))
}

fn list_at<'a>(
    args: &'a [PatternTransformArg],
    position: usize,
    transform: &str,
) -> Result<&'a [PatternTransformArg], PatternTransformError> {
    match args.get(position) {
        Some(PatternTransformArg::List(values)) => Ok(values),
        other => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position,
            message: format!("expected a list, got {other:?}"),
        }),
    }
}

fn signed_integer(argument: &PatternTransformArg) -> Option<i64> {
    match argument {
        PatternTransformArg::Int(value) => Some(i64::from(*value)),
        PatternTransformArg::UInt(value) => Some(i64::from(*value)),
        PatternTransformArg::Float(value)
            if value.is_finite()
                && value.fract().abs() <= f64::EPSILON
                && *value >= i64::MIN as f64
                && *value <= i64::MAX as f64 =>
        {
            Some(*value as i64)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use neume_core::{CycleForm, StrokeClass};
    use neume_stoch::SeedPath;

    use super::*;

    fn context(span: Ticks) -> PatternTransformContext {
        PatternTransformContext {
            span,
            cycle: CycleForm::new(1, vec![4], 0, vec![StrokeClass::Anchor]).unwrap(),
            ppq: 480,
            channel: 2,
            voice_name: "row".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        }
    }

    fn skeleton(count: usize) -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..count).map(|index| {
                MidiEvent::new(index as Ticks * 120, 90, 60, 80 + index as u8, 1).unwrap()
            }),
            "skeleton",
        )
    }

    #[test]
    fn row_transform_realizes_a_complete_twelve_tone_aggregate() {
        let args = vec![PatternTransformArg::List(
            [0, 2, 1, 5, 4, 8, 7, 11, 10, 3, 6, 9]
                .into_iter()
                .map(PatternTransformArg::Int)
                .collect(),
        )];
        let (pattern, span) = Row
            .apply(&Pattern::empty("empty"), &args, &context(1440))
            .unwrap();
        assert_eq!(span, 1440);
        assert_eq!(pattern.len(), 12);
        let aggregate = pattern
            .events()
            .iter()
            .map(|event| event.pitch() % 12)
            .collect::<BTreeSet<_>>();
        assert_eq!(aggregate, (0..12).collect());
    }

    #[test]
    fn transform_transform_applies_retrograde_inversion_in_row_order() {
        let pattern = Pattern::from_events(
            [60, 62, 67, 63]
                .into_iter()
                .enumerate()
                .map(|(index, pitch)| {
                    MidiEvent::new(index as Ticks * 120, 100, pitch, 90, 0).unwrap()
                }),
            "subject",
        );
        let (result, _) = SeriesTransform
            .apply(
                &pattern,
                &[
                    PatternTransformArg::Symbol("ri".to_owned()),
                    PatternTransformArg::Int(5),
                ],
                &context(480),
            )
            .unwrap();
        let expected = Series::<12>::from_values([0, 2, 7, 3]).i(5).r();
        assert_eq!(
            result
                .events()
                .iter()
                .map(|event| u32::from(event.pitch() % 12))
                .collect::<Vec<_>>(),
            expected
                .pitches()
                .iter()
                .map(|pitch| pitch.value())
                .collect::<Vec<_>>()
        );
        for (before, after) in pattern.events().iter().zip(result.events()) {
            assert_eq!(before.start_tick(), after.start_tick());
            assert_eq!(before.duration_ticks(), after.duration_ticks());
            assert_eq!(before.velocity(), after.velocity());
            assert_eq!(before.channel(), after.channel());
        }
    }

    #[test]
    fn twenty_four_edo_row_stays_tuning_relative() {
        let row = Series::<24>::from_values(0..24);
        let realized = realize_degree_series(&row, &skeleton(24), -12).unwrap();
        assert_eq!(
            realized
                .events()
                .iter()
                .map(DegreeEvent::degree)
                .collect::<Vec<_>>(),
            (-12..12).collect::<Vec<_>>()
        );
        assert!(realized.events().iter().all(|event| event.channel() == 1));
    }

    #[test]
    fn row_transform_preserves_twenty_four_edo_degree_indices() {
        let row = (0..24).map(PatternTransformArg::Int).collect::<Vec<_>>();
        let (output, _) = Row
            .apply(
                &Pattern::empty(""),
                &[
                    PatternTransformArg::List(row),
                    PatternTransformArg::Int(20),
                    PatternTransformArg::Int(48),
                    PatternTransformArg::Int(24),
                ],
                &context(480),
            )
            .unwrap();
        assert_eq!(output.events().len(), 24);
        assert_eq!(output.events().first().unwrap().pitch(), 48);
        assert_eq!(output.events().last().unwrap().pitch(), 71);
    }

    #[test]
    fn transform_transform_uses_explicit_twenty_four_edo_modulus() {
        let pattern = Pattern::from_events(
            [48, 53, 49, 55]
                .into_iter()
                .enumerate()
                .map(|(index, pitch)| {
                    MidiEvent::new(index as Ticks * 120, 100, pitch, 90, 0).unwrap()
                }),
            "24edo",
        );
        let (result, _) = SeriesTransform
            .apply(
                &pattern,
                &[
                    PatternTransformArg::Symbol("ri".to_owned()),
                    PatternTransformArg::Int(5),
                    PatternTransformArg::Int(24),
                ],
                &context(480),
            )
            .unwrap();
        let expected = Series::<24>::from_values([0, 5, 1, 7]).i(5).r();
        assert_eq!(
            result
                .events()
                .iter()
                .map(|event| u32::from(event.pitch()) % 24)
                .collect::<Vec<_>>(),
            expected
                .pitches()
                .iter()
                .map(|pitch| pitch.value())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn multiplication_requires_a_unit() {
        let error = SeriesTransform
            .apply(
                &skeleton(4),
                &[
                    PatternTransformArg::Symbol("m".to_owned()),
                    PatternTransformArg::Int(6),
                ],
                &context(480),
            )
            .unwrap_err();
        assert!(matches!(error, PatternTransformError::Inapplicable { .. }));
        assert!(error.to_string().contains("not a unit"));
    }

    #[test]
    fn explicit_grid_controls_row_onsets() {
        let args = [
            PatternTransformArg::List(vec![
                PatternTransformArg::Int(0),
                PatternTransformArg::Int(4),
                PatternTransformArg::Int(7),
            ]),
            PatternTransformArg::List(vec![
                PatternTransformArg::Int(0),
                PatternTransformArg::Int(240),
                PatternTransformArg::Int(600),
            ]),
        ];
        let (pattern, _) = Row
            .apply(&Pattern::empty("empty"), &args, &context(960))
            .unwrap();
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            vec![0, 240, 600]
        );
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(MidiEvent::duration_ticks)
                .collect::<Vec<_>>(),
            vec![240, 360, 360]
        );
    }
}
